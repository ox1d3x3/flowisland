//! Where finished pictures go. Normally that is a swap chain which Windows' compositor
//! shows directly, at the refresh rate of whatever monitor the island is on.
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

pub const PIXEL: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

struct Chain {
    swap: IDXGISwapChain1,
    /// The picture is drawn here first, so that it can be kept and faded.
    canvas: ID2D1Bitmap1,
    back: ID2D1Bitmap1,
    px: (u32, u32),
}

pub struct Screen {
    pub ctx: ID2D1DeviceContext,
    chain: Option<Chain>,
    d3d: ID3D11Device,
    comp: IDCompositionDevice,
    visual: IDCompositionVisual,
    /// Ties the visual to the window for as long as it lives.
    target: Option<IDCompositionTarget>,
}

impl Screen {
    /// Fails where there is no compositor to talk to. Nothing touches the window yet.
    pub fn new(f: &ID2D1Factory1) -> Result<Self> {
        unsafe {
            let make = |kind: D3D_DRIVER_TYPE| {
                let mut d = None;
                D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
                d.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
            };
            let d3d: ID3D11Device = make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP))?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            // Never reached: a newer picture takes the place of one that still waits.
            dxgi.SetMaximumFrameLatency(3)?;
            let ctx = f.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let visual = comp.CreateVisual()?;
            Ok(Self { ctx, chain: None, d3d, comp, visual, target: None })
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
            let factory: IDXGIFactory2 = self.d3d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let swap = factory.CreateSwapChainForComposition(
                    &self.d3d,
                    &DXGI_SWAP_CHAIN_DESC1 {
                        Width: w,
                        Height: h,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                        // One on the screen, one waiting and one to draw on.
                        BufferCount: 3,
                        Scaling: DXGI_SCALING_STRETCH,
                        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                        ..Default::default()
                    },
                    None,
                )?;
            let mut p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
            let canvas = self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &p)?;
            p.bitmapOptions = D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
            let back = self.ctx.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&p))?;
            self.visual.SetContent(&swap)?;
            self.comp.Commit()?;
            self.chain = Some(Chain { swap, canvas, back, px: (w, h) });
            Ok(())
        }
    }

    pub fn aim(&self) {
        if let Some(c) = &self.chain {
            unsafe { self.ctx.SetTarget(&c.canvas) }
        }
    }

    /// Copy of the first `rows` pixel rows of the last picture.
    pub fn copy(&self, rows: u32) -> Option<ID2D1Bitmap> {
        let c = self.chain.as_ref()?;
        unsafe {
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let b = self.ctx.CreateBitmap(D2D_SIZE_U { width: c.px.0, height: rows }, None, 0, &p).ok()?;
            b.CopyFromBitmap(None, &c.canvas, Some(&D2D_RECT_U { left: 0, top: 0, right: c.px.0, bottom: rows })).ok()?;
            b.cast().ok()
        }
    }

    /// Shows the picture, of which only the first `rows` pixel rows are used. Never waits: false
    /// if Windows was busy, and then the picture has to be given again.
    pub fn present(&self, rows: u32, alpha: f32) -> Result<bool> {
        let Some(c) = &self.chain else { return Ok(true) };
        unsafe {
            self.ctx.SetTarget(&c.back);
            self.ctx.BeginDraw();
            self.ctx.SetTransform(&windows_numerics::Matrix3x2::identity());
            self.ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let used = D2D_RECT_F { left: 0.0, top: 0.0, right: c.px.0 as f32, bottom: rows.min(c.px.1) as f32 };
            self.ctx.DrawBitmap(&c.canvas, Some(&used), alpha, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&used), None);
            self.ctx.EndDraw(None, None)?;
            // Interval 0 replaces a picture that still waits, so that they can't pile up. The
            // compositor shows whole pictures only, so nothing tears.
            match c.swap.Present(0, DXGI_PRESENT_DO_NOT_WAIT) {
                DXGI_ERROR_WAS_STILL_DRAWING => Ok(false),
                r => r.ok().map(|_| true),
            }
        }
    }
}
