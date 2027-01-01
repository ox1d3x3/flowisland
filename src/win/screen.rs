//! Where finished pictures go: a surface that belongs to Windows' compositor, which shows the
//! newest one at each refresh of whatever monitor the island is on.
//!
//! There is no swap chain on purpose. Its pictures stand in a queue, and on some PCs Windows at
//! times leaves that queue alone for a second. Here the last picture simply counts.
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub const PIXEL: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

struct Canvas {
    surface: IDCompositionSurface,
    /// The picture is drawn here first, so that it can be kept and faded.
    canvas: ID2D1Bitmap1,
    px: (u32, u32),
    /// Pixel rows that hold something of the picture before.
    used: Cell<u32>,
}

thread_local! {
    /// The way to the graphics card, one for all windows of a thread. Making it takes many
    /// milliseconds and megabytes, and the island would stand still for it.
    /// Never given back: at the end of the program Windows' libraries are gone before this would be.
    static CARD: RefCell<ManuallyDrop<Option<(ID3D11Device, IDXGIDevice, ID2D1Device)>>> = const { RefCell::new(ManuallyDrop::new(None)) };
    /// The card did not answer, so the processor does its work.
    static SOFT: Cell<bool> = const { Cell::new(false) };
    static FACTORY: RefCell<ManuallyDrop<Option<ID2D1Factory1>>> = const { RefCell::new(ManuallyDrop::new(None)) };
}

/// Everything drawn by one thread comes from the same factory, as Direct2D wants it.
pub fn factory() -> Result<ID2D1Factory1> {
    FACTORY.with_borrow_mut(|f| match &mut **f {
        Some(f) => Ok(f.clone()),
        f => Ok(f.insert(unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? }).clone()),
    })
}

unsafe fn make(kind: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut d = None;
    D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
    d.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

/// Whether the processor draws in place of the graphics card.
pub fn soft() -> bool {
    SOFT.get()
}

/// Whether the graphics card answers. Takes its time, so not for the thread that draws.
pub fn card_answers() -> bool {
    unsafe { make(D3D_DRIVER_TYPE_HARDWARE).is_ok() }
}

/// `fresh` after something went wrong with the one before.
fn card(fresh: bool) -> Result<(IDXGIDevice, ID2D1Device)> {
    CARD.with_borrow_mut(|c| unsafe {
        if let Some((d3d, dxgi, d2d)) = c.as_ref().filter(|_| !fresh) {
            if d3d.GetDeviceRemovedReason().is_ok() {
                return Ok((dxgi.clone(), d2d.clone()));
            }
        }
        let hard = make(D3D_DRIVER_TYPE_HARDWARE);
        SOFT.set(hard.is_err());
        let d3d = hard.or_else(|e| {
            super::log(&format!("the graphics card does not answer, drawing without it for now: {e}"));
            make(D3D_DRIVER_TYPE_WARP)
        })?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        let d2d = factory()?.CreateDevice(&dxgi)?;
        **c = Some((d3d, dxgi.clone(), d2d.clone()));
        Ok((dxgi, d2d))
    })
}

pub struct Screen {
    pub ctx: ID2D1DeviceContext,
    canvas: Option<Canvas>,
    comp: IDCompositionDevice,
    visual: IDCompositionVisual,
    /// Ties the visual to the window for as long as it lives.
    target: Option<IDCompositionTarget>,
}

impl Screen {
    /// Fails where there is no compositor to talk to. Nothing touches the window yet.
    pub fn new(fresh: bool) -> Result<Self> {
        unsafe {
            let (dxgi, d2d) = card(fresh)?;
            let ctx = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let visual = comp.CreateVisual()?;
            Ok(Self { ctx, canvas: None, comp, visual, target: None })
        }
    }

    pub fn attach(&mut self, hwnd: HWND) -> Result<()> {
        unsafe {
            let t = self.comp.CreateTargetForHwnd(hwnd, true)?;
            t.SetRoot(&self.visual)?;
            self.target = Some(t);
            self.comp.Commit()
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        unsafe {
            self.ctx.SetTarget(None);
            let surface = self.comp.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
            let canvas = self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &p)?;
            self.visual.SetContent(&surface)?;
            self.canvas = Some(Canvas { surface, canvas, px: (w, h), used: Cell::new(h) });
            Ok(())
        }
    }

    pub fn aim(&self) {
        if let Some(c) = &self.canvas {
            unsafe { self.ctx.SetTarget(&c.canvas) }
        }
    }

    /// Copy of the first `rows` pixel rows of the last picture.
    pub fn copy(&self, rows: u32) -> Option<ID2D1Bitmap> {
        let c = self.canvas.as_ref()?;
        unsafe {
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let b = self.ctx.CreateBitmap(D2D_SIZE_U { width: c.px.0, height: rows }, None, 0, &p).ok()?;
            b.CopyFromBitmap(None, &c.canvas, Some(&D2D_RECT_U { left: 0, top: 0, right: c.px.0, bottom: rows })).ok()?;
            b.cast().ok()
        }
    }

    /// Shows the picture, of which only the first `rows` pixel rows are used, at the next refresh.
    pub fn present(&self, rows: u32, alpha: f32) -> Result<()> {
        let Some(c) = &self.canvas else { return Ok(()) };
        let rows = rows.min(c.px.1);
        let changed = rows.max(c.used.replace(rows));
        unsafe {
            // Windows says where in one of its own textures to draw.
            let mut at = POINT::default();
            let to: IDXGISurface = c.surface.BeginDraw(Some(&RECT { left: 0, top: 0, right: c.px.0 as i32, bottom: changed as i32 }), &mut at)?;
            let r = self.place(c, &to, (at.x as f32, at.y as f32), rows as f32, changed as f32, alpha);
            self.ctx.SetTarget(None);
            c.surface.EndDraw()?;
            r?;
            self.comp.Commit()
        }
    }

    unsafe fn place(&self, c: &Canvas, to: &IDXGISurface, (x, y): (f32, f32), rows: f32, changed: f32, alpha: f32) -> Result<()> {
        let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
        let w = c.px.0 as f32;
        self.ctx.SetTarget(&self.ctx.CreateBitmapFromDxgiSurface(to, Some(&p))?);
        self.ctx.BeginDraw();
        self.ctx.SetTransform(&windows_numerics::Matrix3x2::identity());
        // The rest of the texture may belong to something else.
        self.ctx.PushAxisAlignedClip(&D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + changed }, D2D1_ANTIALIAS_MODE_ALIASED);
        self.ctx.Clear(Some(&D2D1_COLOR_F::default()));
        self.ctx.DrawBitmap(&c.canvas, Some(&D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + rows }), alpha, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: rows }), None);
        self.ctx.PopAxisAlignedClip();
        self.ctx.EndDraw(None, None)
    }
}
