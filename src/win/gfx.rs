//! Thin Direct2D layer that draws into a bitmap for the layered window.
use crate::core::state::Image;
use crate::core::theme::Rgb;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::mem::ManuallyDrop;
use std::sync::Arc;
use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Clock,
    Title,
    Body,
    Small,
    Pill,
    Button,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

const FONTS: [(Font, PCWSTR, DWRITE_FONT_WEIGHT, f32); 6] = [
    (Font::Clock, w!("Segoe UI Variable Display"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 21.0),
    (Font::Title, w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.5),
    (Font::Body, w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_NORMAL, 12.5),
    (Font::Small, w!("Segoe UI Variable Small"), DWRITE_FONT_WEIGHT_NORMAL, 11.0),
    (Font::Pill, w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.5),
    (Font::Button, w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_SEMI_BOLD, 12.0),
];

const PIXELS: D2D1_BITMAP_PROPERTIES = D2D1_BITMAP_PROPERTIES {
    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
    dpiX: 96.0,
    dpiY: 96.0,
};
const WHITE: Rgb = Rgb(1.0, 1.0, 1.0);

fn colour(c: Rgb, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.0, g: c.1, b: c.2, a }
}
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

/// Things worth keeping while they are drawn frame after frame. The flag says
/// whether the current frame used them; the rest are dropped when it ends.
type Kept<T> = RefCell<HashMap<u64, (T, bool)>>;

fn keep_used<T>(k: &Kept<T>) {
    k.borrow_mut().retain(|_, e| std::mem::replace(&mut e.1, false));
}

fn key(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn bits(c: Rgb) -> [u32; 3] {
    [c.0.to_bits(), c.1.to_bits(), c.2.to_bits()]
}

pub struct Gfx {
    factory: ID2D1Factory,
    dw: IDWriteFactory,
    fonts: Vec<(IDWriteTextFormat, IDWriteInlineObject)>,
    round: ID2D1StrokeStyle,
    rt: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    images: HashMap<usize, (Arc<Image>, ID2D1Bitmap, bool)>,
    textures: Kept<ID2D1Bitmap>,
    layouts: Kept<IDWriteTextLayout>,
    widths: RefCell<HashMap<u64, f32>>,
    /// The picture before the last change of state, to fade out of.
    before: Option<ID2D1Bitmap>,
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub px: (i32, i32),
    pub scale: f32,
    /// Multiplies every alpha; used to fade content in.
    pub fade: f32,
}

impl Gfx {
    pub fn new(w: f32, h: f32, scale: f32) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = Vec::new();
            for (_, name, weight, size) in FONTS {
                let f = dw.CreateTextFormat(name, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
                let dots = dw.CreateEllipsisTrimmingSign(&f)?;
                fonts.push((f, dots));
            }
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;
            let (rt, brush) = Self::target(&factory)?;
            let px = ((w * scale).ceil() as i32, (h * scale).ceil() as i32);
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: px.0,
                    biHeight: -px.1,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(dc, dib.into());
            Ok(Self { factory, dw, fonts, round, rt, brush, images: HashMap::new(), textures: Default::default(), layouts: Default::default(), widths: Default::default(), before: None, dc, dib, old, bits: bits as _, px, scale, fade: 1.0 })
        }
    }

    unsafe fn target(f: &ID2D1Factory) -> Result<(ID2D1DCRenderTarget, ID2D1SolidColorBrush)> {
        let rt = f.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        })?;
        // ClearType needs an opaque background, which this window does not have.
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = rt.CreateSolidColorBrush(&colour(WHITE, 1.0), None)?;
        Ok((rt, brush))
    }

    /// Runs `f` between BeginDraw and EndDraw. Rebuilds the device if the GPU was reset.
    pub fn frame<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Result<R> {
        unsafe {
            let all = RECT { left: 0, top: 0, right: self.px.0, bottom: self.px.1 };
            self.rt.BindDC(self.dc, &all)?;
            self.rt.BeginDraw();
            self.shift(0.0, 0.0);
            self.rt.Clear(Some(&D2D1_COLOR_F::default()));
            self.fade = 1.0;
            for i in self.images.values_mut() {
                i.2 = false;
            }
            let r = f(self);
            self.images.retain(|_, i| i.2);
            keep_used(&self.textures);
            keep_used(&self.layouts);
            if let Err(e) = self.rt.EndDraw(None, None) {
                self.images.clear();
                self.textures.borrow_mut().clear();
                self.before = None;
                (self.rt, self.brush) = Self::target(&self.factory)?;
                return Err(e);
            }
            Ok(r)
        }
    }

    /// Remembers the first `rows` pixel rows of the last frame for `ghost`.
    pub fn remember(&mut self, rows: i32) {
        let rows = rows.clamp(1, self.px.1) as u32;
        self.before = unsafe {
            let _ = GdiFlush();
            self.rt.CreateBitmap(D2D_SIZE_U { width: self.px.0 as u32, height: rows }, Some(self.bits as _), self.px.0 as u32 * 4, &PIXELS).ok()
        };
    }

    /// Draws the remembered picture where it was.
    pub fn ghost(&self, a: f32) {
        let Some(b) = &self.before else { return };
        unsafe {
            let n = b.GetPixelSize();
            let to = Rect::new(0.0, 0.0, n.width as f32 / self.scale, n.height as f32 / self.scale).d2d();
            self.rt.DrawBitmap(b, Some(&to), a, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
        }
    }

    pub fn forget(&mut self) {
        self.before = None;
    }

    /// Copies the first `rows` pixel rows to the screen.
    pub fn present(&self, hwnd: HWND, x: i32, y: i32, rows: i32, alpha: u8) -> Result<()> {
        unsafe {
            let _ = GdiFlush();
            let size = SIZE { cx: self.px.0, cy: rows.clamp(1, self.px.1) };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, None, Some(&POINT { x, y }), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA)
        }
    }

    pub fn pixels(&self) -> Vec<u8> {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.bits, (self.px.0 * self.px.1 * 4) as usize).to_vec()
        }
    }

    /// Moves the origin, in unscaled units.
    pub fn shift(&self, x: f32, y: f32) {
        let s = self.scale;
        unsafe { self.rt.SetTransform(&Matrix3x2 { m11: s, m12: 0.0, m21: 0.0, m22: s, m31: x * s, m32: y * s }) }
    }

    fn ink(&self, c: Rgb, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&colour(c, a * self.fade)) }
        &self.brush
    }

    pub fn text(&self, s: &str, font: Font, r: Rect, c: Rgb, a: f32, align: Align) {
        self.text_lines(s, font, r, c, a, align, false)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_lines(&self, s: &str, font: Font, r: Rect, c: Rgb, a: f32, align: Align, wrap: bool) {
        if r.w <= 1.0 || s.is_empty() || a * self.fade <= 0.01 {
            return;
        }
        let k = key((s, font as u8, r.w.to_bits(), r.h.to_bits(), align as u8, wrap));
        let mut kept = self.layouts.borrow_mut();
        if let Some(e) = kept.get_mut(&k) {
            e.1 = true;
            unsafe { self.rt.DrawTextLayout(v(r.x, r.y), &e.0, self.ink(c, a), D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) };
            return;
        }
        let Ok(l) = self.layout(s, font, r.w, r.h) else { return };
        unsafe {
            let _ = l.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            let _ = l.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = l.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER });
            self.rt.DrawTextLayout(v(r.x, r.y), &l, self.ink(c, a), D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        kept.insert(k, (l, true));
    }

    fn layout(&self, s: &str, font: Font, w: f32, h: f32) -> Result<IDWriteTextLayout> {
        // A pasted-in novel must not slow drawing down.
        let u: Vec<u16> = s.chars().take(400).map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().encode_utf16().collect();
        let (f, dots) = &self.fonts[FONTS.iter().position(|x| x.0 == font).unwrap_or(0)];
        unsafe {
            let l = self.dw.CreateTextLayout(&u, f, w.max(0.0), h)?;
            l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, dots)?;
            Ok(l)
        }
    }

    pub fn text_width(&self, s: &str, font: Font) -> f32 {
        let k = key((s, font as u8));
        if let Some(w) = self.widths.borrow().get(&k) {
            return *w;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Ok(l) = self.layout(s, font, 2000.0, 50.0) {
            unsafe {
                let _ = l.GetMetrics(&mut m);
            }
        }
        let mut kept = self.widths.borrow_mut();
        if kept.len() > 400 {
            kept.clear();
        }
        kept.insert(k, m.width.ceil());
        m.width.ceil()
    }

    pub fn fill(&self, r: Rect, radius: f32, c: Rgb, a: f32) {
        let q = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: q, radiusY: q }, self.ink(c, a)) }
    }

    /// Outline of a rounded rectangle.
    pub fn frame_line(&self, r: Rect, radius: f32, width: f32, c: Rgb, a: f32) {
        unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, self.ink(c, a), width, None) }
    }

    /// The played part of a media bar: tinted at the start, white at the head, with light
    /// that opens towards the head like a comet. `power` is 0 to 1.
    pub fn comet(&self, bar: Rect, c: Rgb, head: Rgb, power: f32) {
        let r = bar.h / 2.0;
        let paint = |to: Rect, radius: f32, b: Result<ID2D1BitmapBrush>| {
            if let Ok(b) = b {
                unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: to.d2d(), radiusX: radius, radiusY: radius }, &b) }
            }
        };
        if power > 0.01 && bar.w > 1.0 {
            // Short bars get a smaller light, so it never leads the music.
            let reach = (15.0 + bar.h).min(4.0 + bar.w * 0.4);
            let ahead = reach * 0.6;
            let to = Rect::new(bar.x, bar.y + r - reach, bar.w + ahead, 2.0 * reach);
            // Rounded, so that a slowly growing bar can reuse the same light.
            let at = (bar.w / to.w * 400.0).round() / 400.0;
            let k = key(("comet", at.to_bits(), bits(c)));
            paint(to, 0.0, self.soft(k, (128, 48), to, power * self.fade, |u, v| {
                let s = (u / at).min(1.0);
                let past = ((u - at) / (1.0 - at)).max(0.0);
                // Opens along the bar, is widest past the middle and closes at the head.
                let open = 0.34 + 0.5 * (std::f32::consts::PI * s.powf(1.5)).sin();
                let d = (2.0 * v - 1.0) / open;
                let edge = 1.0 - (2.0 * v - 1.0).powi(4);
                (c, edge * (s * 6.0).min(1.0) * (0.3 + 0.7 * s) * (-3.0 * d * d - 5.0 * past * past).exp() * (1.0 - past))
            }));
        }
        let tint = c.mix(head, 0.25);
        paint(bar, r, self.soft(key(("bar", bits(tint), bits(head))), (64, 1), bar, self.fade, |u, _| (tint.mix(head, u.powf(1.6)), 1.0)));
    }

    pub fn dot(&self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        unsafe { self.rt.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r }, self.ink(c, a)) }
    }

    pub fn line(&self, p: &[(f32, f32)], width: f32, c: Rgb, a: f32) {
        for q in p.windows(2) {
            unsafe { let _ = self.rt.DrawLine(v(q[0].0, q[0].1), v(q[1].0, q[1].1), self.ink(c, a), width, &self.round); }
        }
    }

    /// Connected line, drawn once so that joints do not darken.
    pub fn path(&self, p: &[(f32, f32)], width: f32, c: Rgb, a: f32) {
        let make = || unsafe {
            let g = self.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(v(p[0].0, p[0].1), D2D1_FIGURE_BEGIN_HOLLOW);
            for q in &p[1..] {
                s.AddLine(v(q.0, q.1));
            }
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            Result::Ok(g)
        };
        if let Ok(g) = make() {
            unsafe { let _ = self.rt.DrawGeometry(&g, self.ink(c, a), width, &self.round); }
        }
    }

    /// Filled polygon with softly rounded corners.
    pub fn poly(&self, p: &[(f32, f32)], c: Rgb, a: f32) {
        let make = || unsafe {
            let g = self.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(v(p[0].0, p[0].1), D2D1_FIGURE_BEGIN_FILLED);
            for q in &p[1..] {
                s.AddLine(v(q.0, q.1));
            }
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            Result::Ok(g)
        };
        if let Ok(g) = make() {
            unsafe {
                let _ = self.rt.FillGeometry(&g, self.ink(c, a), None);
                let _ = self.rt.DrawGeometry(&g, self.ink(c, a), 1.6, &self.round);
            }
        }
    }

    /// Clockwise arc from twelve o'clock. `t` is 0 to 1.
    pub fn ring(&self, x: f32, y: f32, r: f32, t: f32, width: f32, c: Rgb, a: f32) {
        if t >= 0.999 {
            unsafe { let _ = self.rt.DrawEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r }, self.ink(c, a), width, None); }
            return;
        }
        if t <= 0.001 {
            return;
        }
        let n = (48.0 * t).ceil() as usize;
        let pts: Vec<_> = (0..=n)
            .map(|i| {
                let q = std::f32::consts::TAU * t * i as f32 / n as f32;
                (x + r * q.sin(), y - r * q.cos())
            })
            .collect();
        let make = || unsafe {
            let g = self.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(v(pts[0].0, pts[0].1), D2D1_FIGURE_BEGIN_HOLLOW);
            for q in &pts[1..] {
                s.AddLine(v(q.0, q.1));
            }
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            Result::Ok(g)
        };
        if let Ok(g) = make() {
            unsafe { let _ = self.rt.DrawGeometry(&g, self.ink(c, a), width, &self.round); }
        }
    }

    pub fn image(&mut self, img: &Arc<Image>, r: Rect, radius: f32) {
        let key = Arc::as_ptr(img) as usize;
        if !self.images.contains_key(&key) {
            let made = unsafe {
                self.rt.CreateBitmap(
                    D2D_SIZE_U { width: img.w, height: img.h },
                    Some(img.bgra.as_ptr() as _),
                    img.w * 4,
                    &PIXELS,
                )
            };
            let Ok(b) = made else { return };
            self.images.insert(key, (img.clone(), b, true));
        }
        let Some(e) = self.images.get_mut(&key) else { return };
        e.2 = true;
        // Cover the square, cropping the long side.
        let k = (r.w / img.w as f32).max(r.h / img.h as f32);
        let (ox, oy) = (r.x + (r.w - img.w as f32 * k) / 2.0, r.y + (r.h - img.h as f32 * k) / 2.0);
        let bp = D2D1_BRUSH_PROPERTIES { opacity: self.fade, transform: Matrix3x2 { m11: k, m12: 0.0, m21: 0.0, m22: k, m31: ox, m32: oy } };
        unsafe {
            let mode = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
            if let Ok(b) = self.rt.CreateBitmapBrush(&e.1, Some(&mode), Some(&bp)) {
                self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius }, &b);
            }
        }
    }

    /// The island outline: a rounded bar, or a notch hanging from the top edge.
    pub fn shape(&self, r: Rect, radius: f32, notch: bool) -> Result<ID2D1Geometry> {
        unsafe {
            if !notch {
                return self.factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius })?.cast();
            }
            let g = self.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            let e = 9.0f32.min(r.h / 2.0); // Shoulder flare.
            let q = radius.min(r.h - e).max(1.0);
            let (x0, x1, y0, y1) = (r.x, r.x + r.w, r.y, r.y + r.h);
            // Quarter circle from a to b, bending towards the corner c.
            let corner = |a: (f32, f32), c: (f32, f32), b: (f32, f32)| {
                let k = 0.5523;
                s.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: v(a.0 + (c.0 - a.0) * k, a.1 + (c.1 - a.1) * k),
                    point2: v(b.0 + (c.0 - b.0) * k, b.1 + (c.1 - b.1) * k),
                    point3: v(b.0, b.1),
                })
            };
            s.BeginFigure(v(x0 - e, y0), D2D1_FIGURE_BEGIN_FILLED);
            corner((x0 - e, y0), (x0, y0), (x0, y0 + e));
            s.AddLine(v(x0, y1 - q));
            corner((x0, y1 - q), (x0, y1), (x0 + q, y1));
            s.AddLine(v(x1 - q, y1));
            corner((x1 - q, y1), (x1, y1), (x1, y1 - q));
            s.AddLine(v(x1, y0 + e));
            corner((x1, y0 + e), (x1, y0), (x1 + e, y0));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            g.cast()
        }
    }

    pub fn fill_shape(&self, g: &ID2D1Geometry, c: Rgb, a: f32) {
        unsafe { let _ = self.rt.FillGeometry(g, self.ink(c, a), None); }
    }

    /// Small texture whose colour and opacity follow `f(u, v)`, stretched over an area.
    /// `k` names the picture, so that it is only worked out once.
    fn soft(&self, k: u64, n: (u32, u32), to: Rect, a: f32, f: impl Fn(f32, f32) -> (Rgb, f32)) -> Result<ID2D1BitmapBrush> {
        let mut kept = self.textures.borrow_mut();
        if !kept.contains_key(&k) {
            let mut px = Vec::with_capacity((n.0 * n.1 * 4) as usize);
            for y in 0..n.1 {
                for x in 0..n.0 {
                    let (c, a) = f((x as f32 + 0.5) / n.0 as f32, (y as f32 + 0.5) / n.1 as f32);
                    let a = a.clamp(0.0, 1.0) * 255.0;
                    px.extend([c.2 * a, c.1 * a, c.0 * a, a].map(|v| v.round() as u8));
                }
            }
            let b = unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: n.0, height: n.1 }, Some(px.as_ptr() as _), n.0 * 4, &PIXELS)? };
            kept.insert(k, (b, true));
        }
        let e = kept.get_mut(&k).expect("just added");
        e.1 = true;
        let (kx, ky) = (to.w / n.0 as f32, to.h / n.1 as f32);
        let bp = D2D1_BRUSH_PROPERTIES { opacity: a.clamp(0.0, 1.0), transform: Matrix3x2 { m11: kx, m12: 0.0, m21: 0.0, m22: ky, m31: to.x, m32: to.y } };
        let mode = D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
        unsafe { self.rt.CreateBitmapBrush(&e.0, Some(&mode), Some(&bp)) }
    }

    /// Vertical fade over the shape. `stops` are (position, opacity). `stroke` outlines instead of filling.
    pub fn fade_down(&self, g: &ID2D1Geometry, r: Rect, c: Rgb, stops: &[(f32, f32)], stroke: Option<f32>) -> Result<()> {
        let at = |v: f32| {
            let i = stops.iter().position(|s| s.0 > v).unwrap_or(stops.len());
            match (i.checked_sub(1).and_then(|i| stops.get(i)), stops.get(i)) {
                (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (v - a.0) / (b.0 - a.0),
                (Some(a), None) | (None, Some(a)) => a.1,
                _ => 0.0,
            }
        };
        let k: Vec<[u32; 2]> = stops.iter().map(|s| [s.0.to_bits(), s.1.to_bits()]).collect();
        let b = self.soft(key(("down", bits(c), k)), (1, 96), r, 1.0, |_, v| (c, at(v)))?;
        unsafe {
            let _ = match stroke {
                Some(w) => self.rt.DrawGeometry(g, &b, w, None),
                None => self.rt.FillGeometry(g, &b, None),
            };
        }
        Ok(())
    }

    /// Soft light inside the shape.
    pub fn glow(&self, g: &ID2D1Geometry, at: (f32, f32), rx: f32, ry: f32, c: Rgb, a: f32) -> Result<()> {
        if a < 0.004 {
            return Ok(());
        }
        let area = Rect::new(at.0 - rx, at.1 - ry, 2.0 * rx, 2.0 * ry);
        let b = self.soft(key(("glow", bits(c))), (48, 48), area, a, |u, v| {
            let d = ((2.0 * u - 1.0).powi(2) + (2.0 * v - 1.0).powi(2)).sqrt().min(1.0);
            (c, 1.0 - d * d * (3.0 - 2.0 * d))
        })?;
        unsafe { let _ = self.rt.FillGeometry(g, &b, None); }
        Ok(())
    }

    pub fn clipped(&mut self, g: &ID2D1Geometry, f: impl FnOnce(&mut Self)) {
        unsafe {
            let area = g.GetBounds(None).unwrap_or(D2D_RECT_F { left: -1e5, top: -1e5, right: 1e5, bottom: 1e5 });
            let mut p = D2D1_LAYER_PARAMETERS {
                contentBounds: area,
                geometricMask: ManuallyDrop::new(Some(g.clone())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.rt.PushLayer(&p, None);
            f(self);
            self.rt.PopLayer();
            ManuallyDrop::drop(&mut p.geometricMask);
        }
    }

    pub fn clip_rect(&mut self, r: Rect, f: impl FnOnce(&mut Self)) {
        unsafe {
            self.rt.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            f(self);
            self.rt.PopAxisAlignedClip();
        }
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.dib.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

