//! Where finished pictures go. Normally that is a swap chain which Windows' compositor
//! shows directly, at the refresh rate of whatever monitor the island is on.
use std::cell::Cell;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, WAIT_OBJECT_0};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::WaitForSingleObject;

pub const PIXEL: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

fn two() -> bool { std::env::var("FI_LAT").as_deref() == Ok("2") }

struct Chain {
    out: Cell<u32>,
    swap: IDXGISwapChain2,
    /// Signalled when Windows is ready for the next picture.
    ready: HANDLE,
    /// When a picture was handed over that Windows has not taken yet.
    owed: Cell<Option<f64>>,
    /// The picture is drawn here first, so that it can be kept and faded.
    canvas: ID2D1Bitmap1,
    back: ID2D1Bitmap1,
    px: (u32, u32),
}

impl Drop for Chain {
    fn drop(&mut self) {
        unsafe { let _ = CloseHandle(self.ready); }
    }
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
            dxgi.SetMaximumFrameLatency(if two() { 2 } else { 1 })?;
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
            let swap: IDXGISwapChain2 = factory
                .CreateSwapChainForComposition(
                    &self.d3d,
                    &DXGI_SWAP_CHAIN_DESC1 {
                        Width: w,
                        Height: h,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                        BufferCount: if two() { 3 } else { 2 },
                        Scaling: DXGI_SCALING_STRETCH,
                        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                        Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
                        ..Default::default()
                    },
                    None,
                )?
                .cast()?;
            swap.SetMaximumFrameLatency(if two() { 2 } else { 1 })?;
            let mut p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
            let canvas = self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &p)?;
            p.bitmapOptions = D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
            let back = self.ctx.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&p))?;
            self.visual.SetContent(&swap)?;
            self.comp.Commit()?;
            self.chain = Some(Chain { out: Cell::new(0), ready: swap.GetFrameLatencyWaitableObject(), owed: Cell::new(None), swap, canvas, back, px: (w, h) });
            Ok(())
        }
    }

    pub fn aim(&self) {
        if let Some(c) = &self.chain {
            unsafe { self.ctx.SetTarget(&c.canvas) }
        }
    }

    /// Waits until Windows has taken the last picture, which is once per refresh. Drawing sooner
    /// only fills its queue, and then the drawing itself gets stuck, at times for seconds.
    /// False if it is still not taken after a moment: come back later.
    pub fn ready(&self) -> bool {
        let Some(c) = &self.chain else { return true };
        if two() {
            while unsafe { WaitForSingleObject(c.ready, 0) } == WAIT_OBJECT_0 { c.out.set(c.out.get().saturating_sub(1)); }
            if c.out.get() >= 2 {
                if unsafe { WaitForSingleObject(c.ready, 40) } == WAIT_OBJECT_0 { c.out.set(c.out.get() - 1); return true }
                if super::now() - c.owed.get().unwrap_or(0.0) > 1.0 { c.out.set(0); return true }
                return false;
            }
            if c.out.get() == 1 { unsafe { let _ = windows::Win32::Graphics::Dwm::DwmFlush(); } }
            return true;
        }
        let Some(since) = c.owed.get() else { return true };
        let taken = unsafe { WaitForSingleObject(c.ready, 40) } == WAIT_OBJECT_0;
        // Windows takes nothing while the display is off, and may not say when it is back.
        if taken || super::now() - since > 1.0 {
            c.owed.set(None);
            return true;
        }
        false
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

    /// Shows the picture, of which only the first `rows` pixel rows are used.
    pub fn present(&self, rows: u32, alpha: f32) -> Result<()> {
        let Some(c) = &self.chain else { return Ok(()) };
        unsafe {
            self.ctx.SetTarget(&c.back);
            self.ctx.BeginDraw();
            self.ctx.SetTransform(&windows_numerics::Matrix3x2::identity());
            self.ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let used = D2D_RECT_F { left: 0.0, top: 0.0, right: c.px.0 as f32, bottom: rows.min(c.px.1) as f32 };
            self.ctx.DrawBitmap(&c.canvas, Some(&used), alpha, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&used), None);
            self.ctx.EndDraw(None, None)?;
            // Windows signals more often than it takes pictures. A leftover signal would let the
            // next picture through early, and then they pile up.
            if two() { c.out.set(c.out.get() + 1); } else { while WaitForSingleObject(c.ready, 0) == WAIT_OBJECT_0 {} }
            c.owed.set(Some(super::now()));
            c.swap.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}
