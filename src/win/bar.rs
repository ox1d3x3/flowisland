//! The search as a bar of its own in the middle of the screen. It grows out of a drop, and unfolds
//! its results below what is typed.
use super::gfx::{Gfx, Rect};
use super::view::{self, Act, Hit, View};
use super::{app, pages};
use crate::core::config::Config;
use crate::core::spring::Spring;
use crate::core::state::{Island, Mode};
use crate::core::theme::{Palette, Rgb};
use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Room around the bar for its shadow, and for overshooting.
const ROOM: f32 = 40.0;
const W: f32 = pages::BAR_W + 2.0 * ROOM;
/// Where it comes from and goes to, above its place.
const RISE: f32 = 34.0;
const TOP: f32 = ROOM + RISE;

pub enum Ev {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    Wheel(f32),
    /// Another window has the keyboard now.
    Gone,
    Paint,
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if app::keyboard(m, wp, lp) {
        return LRESULT(0);
    }
    let xy = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    let e = match m {
        WM_MOUSEMOVE => Ev::Move(xy().0, xy().1),
        WM_MOUSELEAVE => Ev::Leave,
        WM_LBUTTONDOWN => Ev::Down(xy().0, xy().1),
        WM_LBUTTONUP => Ev::Up(xy().0, xy().1),
        WM_MOUSEWHEEL => Ev::Wheel((wp.0 >> 16 & 0xffff) as i16 as f32 / 120.0),
        WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => Ev::Gone,
        WM_CLOSE => Ev::Gone,
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            Ev::Paint
        }
        WM_ERASEBKGND => return LRESULT(1),
        _ => return DefWindowProcW(h, m, wp, lp),
    };
    app::push(app::Ev::Bar(h.0 as isize, e));
    LRESULT(0)
}

/// The colours of the island, and how lively it moves.
pub struct Style {
    pub pal: Palette,
    pub feel: (f32, f32),
    pub animate: bool,
}

pub struct Bar {
    pub hwnd: HWND,
    g: Gfx,
    at: (i32, i32),
    /// The results were asked for before anything was typed.
    pub unfolded: bool,
    pub scroll: Spring,
    /// Where the mark on the chosen result is, in rows.
    pub pick: Spring,
    open: bool,
    since: f64,
    wide: Spring,
    high: Spring,
    /// How far it is from its place, upwards.
    off: Spring,
    alpha: Spring,
    content: Spring,
    light: Spring,
    hits: Vec<Hit>,
    pointer: Option<(f32, f32)>,
    press: Option<Act>,
    region: (i32, i32, i32, i32),
    dirty: bool,
    moving: bool,
}

impl Bar {
    /// Opens it on the display the pointer is on. `size` is the scale the user chose.
    pub fn open(direct: bool, size: f32, now: f64) -> Result<Self> {
        unsafe {
            let (mut p, mut mi) = (POINT::default(), MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() });
            let _ = GetCursorPos(&mut p);
            let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(m, &mut mi);
            let (mut dpi, mut same) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let work = mi.rcWork;
            let (ww, wh) = ((work.right - work.left) as f32, (work.bottom - work.top) as f32);
            let h = TOP + pages::bar_most() + ROOM;
            let scale = (dpi as f32 / 96.0 * size).min(ww / W).min(wh / h);
            let mut g = Gfx::new(W, h, scale, direct)?;
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("FlowIslandSearch");
            RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: name, ..Default::default() });
            // In the middle once all of it is open, so the field never moves.
            let x = work.left + (work.right - work.left - g.px.0) / 2;
            let y = work.top + ((wh - pages::bar_most() * scale) / 2.0 - TOP * scale).max(-TOP * scale) as i32;
            let make = |g: &Gfx| CreateWindowExW(if g.direct() { WS_EX_NOREDIRECTIONBITMAP } else { WS_EX_LAYERED } | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, name, w!("FlowIsland search"), WS_POPUP, x, y, g.px.0, g.px.1, None, None, Some(inst), None);
            let mut hwnd = make(&g)?;
            if g.attach(hwnd).is_err() {
                let _ = DestroyWindow(hwnd);
                g = Gfx::new(W, h, scale, false)?;
                hwnd = make(&g)?;
            }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); // Empty yet, but only what shows can have the keyboard.
            Ok(Self::with(hwnd, g, (x, y), now))
        }
    }

    fn with(hwnd: HWND, g: Gfx, at: (i32, i32), now: f64) -> Self {
        let s = |pos| Spring::new(pos, 0.3, 0.0);
        Self {
            hwnd, g, at, unfolded: false, scroll: Spring::new(0.0, 0.25, 0.0), pick: Spring::new(0.0, 0.2, 0.12), open: true, since: now,
            wide: s(120.0), high: s(26.0), off: s(RISE), alpha: s(0.0), content: s(0.0), light: s(0.0),
            hits: vec![], pointer: None, press: None, region: Default::default(), dirty: true, moving: true,
        }
    }

    /// For pictures only: no window behind it, and all in place, or as it is `t` seconds after it opened.
    pub fn picture(st: &Island, cfg: &Config, look: &Style, unfolded: bool, t: Option<f32>, now: f64) -> Result<Self> {
        let mut b = Self::with(HWND::default(), Gfx::new(W, TOP + pages::bar_most() + ROOM, 2.0, false)?, (0, 0), now - t.unwrap_or(9.0) as f64);
        b.unfolded = unfolded;
        for _ in 0..(t.unwrap_or(3.0) * 120.0) as u32 {
            b.step(st, look, 1.0 / 120.0);
        }
        b.paint(st, cfg, look, now);
        Ok(b)
    }

    pub fn pixels(&self) -> ((i32, i32), Vec<u8>) {
        (self.g.px, self.g.pixels())
    }

    pub fn is(&self, h: isize) -> bool {
        self.hwnd.0 as isize == h
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Asked for again while it was on its way out.
    pub fn again(&mut self, now: f64) {
        (self.open, self.unfolded, self.since, self.dirty) = (true, false, now, true);
        self.scroll.snap(0.0);
        self.pick.snap(0.0);
    }

    pub fn close(&mut self) {
        (self.open, self.dirty, self.press) = (false, true, None);
    }

    /// Nothing is left of it on the screen.
    pub fn gone(&self) -> bool {
        !self.open && self.alpha.pos < 0.01
    }

    /// Another window has had the keyboard since a moment after this opened, and the pointer is elsewhere.
    pub fn left(&self, now: f64) -> bool {
        now - self.since > 1.5 && self.pointer.is_none() && unsafe { GetForegroundWindow() } != self.hwnd
    }

    pub fn touch(&mut self) {
        self.dirty = true;
    }

    pub fn busy(&self) -> bool {
        self.dirty || self.moving
    }

    /// Only the field shows, as nothing is typed.
    pub fn folded(&self, st: &Island) -> bool {
        !self.unfolded && st.search.idle()
    }

    pub fn on(&mut self, e: Ev, st: &Island) -> Option<Act> {
        let k = self.g.scale;
        let hit = |s: &Self, x: f32, y: f32| s.hits.iter().rev().find(|h| h.r.has((x / k, y / k))).map(|h| h.act.clone());
        self.dirty = true;
        if !self.open {
            return None;
        }
        match e {
            Ev::Paint | Ev::Gone => {}
            Ev::Move(x, y) => {
                if self.pointer.is_none() {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    unsafe { let _ = TrackMouseEvent(&mut t); }
                }
                self.pointer = Some((x / k, y / k));
            }
            Ev::Leave => self.pointer = None,
            Ev::Down(x, y) => match hit(self, x, y) {
                None => self.close(), // Its shadow is no part of it.
                h => self.press = h,
            },
            Ev::Up(x, y) => return self.press.take().filter(|p| hit(self, x, y).as_ref() == Some(p)),
            Ev::Wheel(d) => {
                self.scroll.target -= d * 92.0;
                self.clamp(st);
            }
        }
        None
    }

    fn clamp(&mut self, st: &Island) {
        let (all, seen) = pages::found_height(st);
        self.scroll.target = self.scroll.target.clamp(0.0, (all - seen).max(0.0));
    }

    fn step(&mut self, st: &Island, look: &Style, dt: f32) {
        let (k, b) = look.feel;
        self.clamp(st);
        if self.open {
            self.wide.tune(0.40 * k, 0.24 * b);
            self.high.tune(0.36 * k, 0.16 * b);
            self.off.tune(0.42 * k, 0.26 * b);
            self.alpha.tune(0.14, 0.0);
            self.content.tune(0.34 * k, 0.0);
            (self.wide.target, self.off.target, self.alpha.target, self.content.target) = (pages::BAR_W, 0.0, 1.0, 1.0);
            self.high.target = pages::bar_height(st, self.folded(st));
        } else {
            // Draws itself together again, quicker than it came.
            self.wide.tune(0.30 * k, 0.0);
            self.high.tune(0.24 * k, 0.0);
            self.off.tune(0.30 * k, 0.0);
            self.alpha.tune(0.22 * k, 0.0);
            self.content.tune(0.12, 0.0);
            (self.wide.target, self.high.target, self.off.target, self.alpha.target, self.content.target) = (160.0, 30.0, RISE, 0.0, 0.0);
        }
        self.light.target = self.pointer.is_some() as u8 as f32;
        let mut moving = false;
        for s in [&mut self.wide, &mut self.high, &mut self.off, &mut self.alpha, &mut self.content, &mut self.light, &mut self.scroll, &mut self.pick] {
            if !look.animate {
                s.snap(s.target);
            }
            moving |= s.step(dt);
        }
        self.moving = moving;
    }

    fn card(&self) -> Rect {
        let (w, h) = (self.wide.pos.clamp(20.0, W - 8.0), self.high.pos.clamp(20.0, pages::bar_most() + 20.0));
        Rect::new((W - w) / 2.0, TOP - self.off.pos, w, h)
    }

    pub fn draw(&mut self, st: &Island, cfg: &Config, look: &Style, dt: f32, now: f64) {
        self.step(st, look, dt);
        self.moving |= look.animate && self.open && (st.search.moving(now) || st.search.slow(now) || now - self.since < RUN);
        self.g.still = !self.moving;
        if self.gone() {
            return self.moving = false;
        }
        self.dirty = !self.paint(st, cfg, look, now);
        if self.dirty {
            return;
        }
        let c = self.card();
        let s = self.g.scale;
        unsafe {
            // No part outside may take the mouse. Only when that changes, as it is slow.
            let (w, h) = (c.w.max(self.wide.target), c.h.max(self.high.target));
            let (x, e) = ((W - w) / 2.0, ROOM - 4.0);
            let px = |v: f32| (v * s).round() as i32;
            let region = (px(x - e), 0, px(x + w + e), px(TOP + h + e));
            let has = self.region;
            if if self.moving { region.0 < has.0 || region.2 > has.2 || region.3 > has.3 } else { region != has } {
                self.region = region;
                SetWindowRgn(self.hwnd, Some(CreateRectRgn(region.0, region.1, region.2, region.3)), false);
            }
        }
        let rows = ((c.y + c.h + ROOM) * s).ceil() as i32;
        if self.g.present(self.hwnd, self.at.0, self.at.1, rows, self.alpha.pos.clamp(0.004, 1.0)).is_err() {
            self.dirty = true;
        }
    }

    /// Returns whether it worked.
    fn paint(&mut self, st: &Island, cfg: &Config, look: &Style, now: f64) -> bool {
        let (c, pal) = (self.card(), look.pal);
        // What is on it stays in place while the card opens around it.
        let v = View {
            st, cfg, mode: Mode::Expanded, rows: &[], r: Rect::new((W - pages::BAR_W) / 2.0, c.y, pages::BAR_W, c.h), bubble: 0.0, pod: (0.0, 34.0, false), pal, content: 1.0, age: None, ghost: (0.0, Rect::default()), side: 0.0,
            vol: 0.0, beat: f32::NAN, bars: None, pointer: self.pointer, light: self.light.pos, swipe: None, scroll: self.scroll.pos, pick: self.pick.pos, still: !look.animate, now, unix: 0, clock: "", date: "", fahrenheit: false, battery: None,
        };
        let content = self.content.pos.clamp(0.0, 1.0);
        let run = ((now - self.since) / RUN) as f32;
        let r = self.g.frame(|g| -> Result<Vec<Hit>> {
            let q = view::radius(&c, cfg);
            // A soft shadow, which lifts it off the windows below.
            for i in 0..9 {
                let d = 2.0 + 3.6 * i as f32;
                g.fill(Rect::new(c.x - d, c.y - d + 7.0, c.w + 2.0 * d, c.h + 2.0 * d - 5.0), q + d, Rgb(0.0, 0.0, 0.0), 0.040 - 0.004 * i as f32);
            }
            let shape = g.shape(c, q, false)?;
            g.fill_shape(&shape, pal.bg, 1.0);
            let soft = cfg.light as f32 / 100.0;
            g.glow(&shape, (c.x + c.w / 2.0, c.y + c.h), c.w * 0.6, 46.0, pal.second, 0.16 * soft)?;
            if let Some(p) = v.pointer {
                g.glow(&shape, p, 120.0, 90.0, pal.accent, 0.16 * v.light * soft)?;
            }
            if look.animate && run < 1.0 {
                // A light runs along it as it opens.
                let x = c.x + c.w * (1.3 * run * run * (3.0 - 2.0 * run) - 0.15);
                g.glow(&shape, (x, c.y + c.h), 130.0, 60.0, pal.accent, 0.6 * soft * (run.max(0.0) * std::f32::consts::PI).sin())?;
            }
            g.fade_down(&shape, c, pal.fg, &[(0.0, 0.15), (1.0, 0.15)], Some(1.0))?;
            g.fade_down(&shape, c, pal.second, &[(0.35, 0.0), (1.0, 0.45 * soft)], Some(1.4))?;
            let mut hits = vec![];
            g.clip_rect(c, |g| g.clipped(&shape, |g| {
                g.fade = content;
                pages::search(g, &v, &mut hits, true);
                g.fade = 1.0;
            }));
            Ok(hits)
        });
        match r {
            Ok(Ok(h)) => self.hits = h,
            _ => return false,
        }
        true
    }
}

/// How long the light runs along it.
const RUN: f64 = 0.75;

impl Drop for Bar {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() {
            unsafe { let _ = DestroyWindow(self.hwnd); }
        }
    }
}
