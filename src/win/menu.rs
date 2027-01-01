//! The menu of the taskbar icon and of a notification: a small window in the island's own look.
use super::gfx::{Align, Font, Gfx, Rect};
use super::settings::{self, Tab};
use super::{pages, screens, view};
use crate::core::device::Class;
use crate::core::spring::Spring;
use crate::core::theme::{Palette, Rgb};
use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 284.0;
const H: f32 = 720.0;
const EDGE: f32 = 8.0;
const LINE: f32 = 33.0;
const TILE: f32 = 46.0;
const GAP: f32 = 6.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Sign {
    Settings,
    Sound,
    Pc,
    Weather,
    Devices,
    Shelf,
    Clips,
    Screens,
    Lyrics,
    Search,
    Device(Class),
    Island,
    Quiet,
    Hover,
    Full,
    Hello,
    Update,
    Quit,
}

/// A part of the menu.
#[derive(Clone)]
pub enum Entry {
    /// Switches with a picture, two beside each other: what each answers, its name and how it is.
    Tiles(Vec<(usize, Sign, &'static str, &'static str, bool)>),
    Item { id: usize, sign: Option<Sign>, text: String, kind: Kind },
    /// Turns to a page with these on it.
    More(Sign, String, Vec<Entry>),
    Head(String),
    Line,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    /// The one thing to do now.
    Main,
    /// One of several, or not.
    Tick(bool),
    /// The menu stays open for the next one.
    Switch(bool),
}

pub fn item(id: usize, sign: Sign, text: impl Into<String>) -> Entry {
    Entry::Item { id, sign: Some(sign), text: text.into(), kind: Kind::Plain }
}

pub enum Ev {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    Key(VIRTUAL_KEY),
    /// A click or a key somewhere else, or another window came to the front.
    Gone,
    Paint,
}

pub enum Answer {
    Nothing,
    Close,
    /// Chosen, and whether the menu stays.
    Chosen(usize, bool),
}

#[derive(Clone, Copy, PartialEq)]
enum To {
    Pick(usize, bool),
    More(usize),
    Back,
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    let e = match m {
        WM_MOUSEMOVE => Ev::Move(xy().0, xy().1),
        WM_MOUSELEAVE => Ev::Leave,
        WM_LBUTTONDOWN => Ev::Down(xy().0, xy().1),
        WM_LBUTTONUP => Ev::Up(xy().0, xy().1),
        WM_KEYDOWN => Ev::Key(VIRTUAL_KEY(wp.0 as u16)),
        WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => Ev::Gone,
        WM_CLOSE => Ev::Gone,
        // Windows doesn't always let the menu have the keyboard, and then says nothing of a click elsewhere.
        WM_TIMER => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let (click, escape) = pressed();
            if !(click && WindowFromPoint(p) != h || escape && GetForegroundWindow() != h) {
                return LRESULT(0);
            }
            Ev::Gone
        }
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            Ev::Paint
        }
        WM_ERASEBKGND => return LRESULT(1),
        _ => return DefWindowProcW(h, m, wp, lp),
    };
    super::app::push(super::app::Ev::Offer(h.0 as isize, e));
    LRESULT(0)
}

/// Whether a button of the mouse, and Escape, was pressed since the last look, also if it is up again.
fn pressed() -> (bool, bool) {
    let now = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } != 0;
    let click = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(now).contains(&true);
    (click, now(VK_ESCAPE))
}

pub struct Menu {
    hwnd: HWND,
    g: Gfx,
    /// Top left corner on the desktop, and whether the card hangs down from there or stands on the lower edge.
    at: (i32, i32),
    down: bool,
    all: Vec<Entry>,
    page: Option<usize>,
    hits: Vec<(Rect, To)>,
    pointer: Option<(f32, f32)>,
    press: Option<To>,
    /// Chosen with the keyboard, by its place in `hits`.
    focus: Option<usize>,
    enter: Spring,
    turn: Spring,
    high: Spring,
    region: (i32, i32),
    /// Who had the keyboard before.
    before: HWND,
    dirty: bool,
    moving: bool,
}

impl Menu {
    /// Opens it where the pointer is.
    pub fn open(direct: bool, all: Vec<Entry>) -> Result<Self> {
        unsafe {
            let (mut p, mut mi) = (POINT::default(), MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() });
            let _ = GetCursorPos(&mut p);
            let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(m, &mut mi);
            let (mut dpi, mut same) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let work = mi.rcWork;
            let scale = (dpi as f32 / 96.0).min((work.bottom - work.top) as f32 / H);
            let mut g = Gfx::new(W, H, scale, direct)?;
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("FlowIslandMenu");
            RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: name, ..Default::default() });
            let down = p.y < (work.top + work.bottom) / 2;
            let x = (p.x - g.px.0 / 2).min(work.right - g.px.0 - 8).max(work.left + 8);
            let y = if down { p.y.max(work.top) + 6 } else { p.y.min(work.bottom) - 8 - g.px.1 };
            let make = |g: &Gfx| CreateWindowExW(if g.direct() { WS_EX_NOREDIRECTIONBITMAP } else { WS_EX_LAYERED } | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, name, w!("FlowIsland menu"), WS_POPUP, x, y, g.px.0, g.px.1, None, None, Some(inst), None);
            let mut hwnd = make(&g)?;
            if g.attach(hwnd).is_err() {
                let _ = DestroyWindow(hwnd);
                g = Gfx::new(W, H, scale, false)?;
                hwnd = make(&g)?;
            }
            let high = height(&all, None);
            Ok(Self {
                hwnd, g, at: (x, y), down, all, page: None, hits: vec![], pointer: None, press: None, focus: None, enter: Spring::new(0.0, 0.26, 0.12), turn: Spring::new(1.0, 0.26, 0.0),
                high: Spring::new(high, 0.26, 0.0), region: (0, 0), before: GetForegroundWindow(), dirty: true, moving: true,
            })
        }
    }

    /// For pictures only: no window behind it.
    pub fn picture(all: Vec<Entry>, page: Option<usize>, pointer: Option<(f32, f32)>) -> Result<Self> {
        let high = height(&all, page);
        Ok(Self {
            hwnd: HWND::default(), g: Gfx::new(W, H, 2.0, false)?, at: (0, 0), down: true, all, page, hits: vec![], pointer, press: None, focus: None, enter: Spring::new(1.0, 0.26, 0.0), turn: Spring::new(1.0, 0.26, 0.0),
            high: Spring::new(high, 0.26, 0.0), region: (0, 0), before: HWND::default(), dirty: true, moving: false,
        })
    }

    pub fn pixels(&self) -> ((i32, i32), Vec<u8>) {
        (self.g.px, self.g.pixels())
    }

    pub fn is(&self, h: isize) -> bool {
        self.hwnd.0 as isize == h
    }

    /// The same menu with what is different now.
    pub fn set(&mut self, all: Vec<Entry>) {
        self.all = all;
        self.dirty = true;
    }

    pub fn busy(&self) -> bool {
        self.dirty || self.moving
    }

    pub fn on(&mut self, e: Ev) -> Answer {
        let k = self.g.scale;
        let hit = |s: &Self, x: f32, y: f32| s.hits.iter().find(|h| h.0.has((x / k, y / k))).map(|h| h.1);
        self.dirty = true;
        match e {
            Ev::Paint => {}
            Ev::Gone => return Answer::Close,
            Ev::Move(x, y) => {
                if self.pointer.is_none() {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    unsafe { let _ = TrackMouseEvent(&mut t); }
                }
                (self.pointer, self.focus) = (Some((x / k, y / k)), None);
            }
            Ev::Leave => self.pointer = None,
            Ev::Down(x, y) => self.press = hit(self, x, y),
            Ev::Up(x, y) => {
                if let Some(to) = self.press.take().filter(|p| hit(self, x, y) == Some(*p)) {
                    return self.go(to);
                }
            }
            Ev::Key(key) => {
                let n = self.hits.len().max(1);
                match key {
                    VK_DOWN => self.focus = Some(self.focus.map_or(0, |f| (f + 1) % n)),
                    VK_UP => self.focus = Some(self.focus.map_or(n - 1, |f| (f + n - 1) % n)),
                    VK_LEFT if self.page.is_some() => return self.go(To::Back),
                    VK_ESCAPE if self.page.is_some() => return self.go(To::Back),
                    VK_ESCAPE => return Answer::Close,
                    VK_RETURN | VK_SPACE | VK_RIGHT => {
                        let to = self.focus.and_then(|f| self.hits.get(f)).map(|h| h.1);
                        if let Some(to) = to.filter(|t| key != VK_RIGHT || matches!(t, To::More(_))) {
                            return self.go(to);
                        }
                    }
                    _ => {}
                }
            }
        }
        Answer::Nothing
    }

    fn go(&mut self, to: To) -> Answer {
        let by_key = self.focus.is_some();
        match to {
            To::Pick(id, stays) => return Answer::Chosen(id, stays),
            To::More(i) => self.page = Some(i),
            To::Back => self.page = None,
        }
        self.focus = by_key.then_some(0);
        self.turn.snap(0.0);
        Answer::Nothing
    }

    pub fn draw(&mut self, (back, accent, second, tone): (Rgb, Rgb, Rgb, f32), animate: bool, dt: f32) {
        (self.enter.target, self.turn.target, self.high.target) = (1.0, 1.0, height(&self.all, self.page));
        let mut moving = false;
        for s in [&mut self.enter, &mut self.turn, &mut self.high] {
            if !animate {
                s.snap(s.target);
            }
            moving |= s.step(dt);
        }
        let base = settings::base(back, tone);
        let pal = Palette::over(base, accent, second, tone);
        let (h, e, t) = (self.high.pos.clamp(20.0, H), self.enter.pos, self.turn.pos.clamp(0.0, 1.0));
        let top = if self.down { 0.0 } else { H - h };
        let card = Rect::new(0.5, top + 0.5, W - 1.0, h - 1.0);
        let side = if self.page.is_some() { 1.0 } else { -1.0 };
        let all = match self.page.and_then(|i| self.all.get(i)) {
            Some(Entry::More(_, _, v)) => v.clone(),
            _ => self.all.clone(),
        };
        let title = match self.page.and_then(|i| self.all.get(i)) {
            Some(Entry::More(_, s, _)) => Some(s.clone()),
            _ => None,
        };
        let (pointer, focus) = (self.pointer, self.focus);
        self.g.still = !moving;
        let hits = self.g.frame(|g| {
            let mut p = Pen { g, pal, pointer, focus, hits: vec![] };
            let Ok(shape) = p.g.shape(card, 15.0, false) else { return p.hits };
            p.g.fill_shape(&shape, pal.bg, 1.0);
            let _ = p.g.glow(&shape, (40.0, if self.down { top } else { top + h }), 220.0, 130.0, pal.accent, 0.13);
            let _ = p.g.fade_down(&shape, card, pal.fg, &[(0.0, 0.16), (1.0, 0.16)], Some(1.0));
            p.g.clipped(&shape, |g| {
                g.fade = t;
                g.shift((1.0 - t) * 22.0 * side, 0.0);
                let mut q = Pen { g, pal, pointer, focus, hits: vec![] };
                let mut y = top + EDGE;
                if let Some(s) = &title {
                    q.back(s, &mut y);
                }
                for (i, e) in all.iter().enumerate() {
                    q.entry(i, e, &mut y);
                }
                p.hits = q.hits;
                g.fade = 1.0;
                g.shift(0.0, 0.0);
            });
            p.hits
        });
        self.moving = moving;
        self.dirty = hits.is_err();
        if let Ok(h) = hits {
            self.hits = h;
        }
        if self.hwnd.is_invalid() || self.dirty {
            return;
        }
        // It comes out of the place it belongs to.
        let slide = ((1.0 - e) * if self.down { -10.0 } else { 10.0 } * self.g.scale) as i32;
        let (x, y) = (self.at.0, self.at.1 + slide);
        unsafe {
            // No part outside the card may take the mouse. Only when that changes, as it is slow.
            let most = self.high.pos.max(self.high.target);
            let px = |v: f32| (v * self.g.scale).round() as i32;
            let region = if self.down { (0, px(most)) } else { (px(H - most), px(H)) };
            if std::mem::replace(&mut self.region, region) != region {
                SetWindowRgn(self.hwnd, Some(CreateRectRgn(0, region.0, self.g.px.0, region.1)), false);
            }
            if self.g.direct() {
                let _ = SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            self.dirty = self.g.present(self.hwnd, x, y, self.g.px.1, e.clamp(0.0, 1.0)).is_err();
            if !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOW);
                let ours = SetForegroundWindow(self.hwnd).as_bool();
                super::trace::note(|| format!("menu: {}", if ours { "has the keyboard" } else { "without the keyboard" }));
                pressed(); // The press that opened it is over.
                SetTimer(Some(self.hwnd), 1, 40, None);
            }
        }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        if self.hwnd.is_invalid() {
            return;
        }
        unsafe {
            // Hands the keyboard back to whatever the user was working in.
            if !self.before.is_invalid() && GetForegroundWindow() == self.hwnd {
                let _ = SetForegroundWindow(self.before);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn height(all: &[Entry], page: Option<usize>) -> f32 {
    let (v, head) = match page.and_then(|i| all.get(i)) {
        Some(Entry::More(_, _, v)) => (v.as_slice(), 40.0),
        _ => (all, 0.0),
    };
    2.0 * EDGE + head + v.iter().map(high).sum::<f32>()
}

fn high(e: &Entry) -> f32 {
    match e {
        Entry::Tiles(t) => t.len().div_ceil(2) as f32 * (TILE + GAP),
        Entry::Item { kind: Kind::Main, .. } => 40.0 + GAP,
        Entry::Item { .. } | Entry::More(..) => LINE,
        Entry::Head(_) => 25.0,
        Entry::Line => 11.0,
    }
}

struct Pen<'a> {
    g: &'a mut Gfx,
    pal: Palette,
    pointer: Option<(f32, f32)>,
    focus: Option<usize>,
    hits: Vec<(Rect, To)>,
}

impl Pen<'_> {
    /// Takes clicks here from now on, and says whether the pointer or the keyboard is on it.
    fn hit(&mut self, r: Rect, to: To) -> bool {
        self.hits.push((r, to));
        self.focus == Some(self.hits.len() - 1) || self.pointer.is_some_and(|p| r.has(p))
    }

    fn back(&mut self, s: &str, y: &mut f32) {
        let r = Rect::new(EDGE, *y, W - 2.0 * EDGE, 34.0);
        let hot = self.hit(r, To::Back);
        self.g.fill(r, 9.0, self.pal.fg, if hot { 0.10 } else { 0.0 });
        let (x, cy) = (r.x + 17.0, r.centre().1);
        self.g.path(&[(x + 3.0, cy - 5.0), (x - 2.0, cy), (x + 3.0, cy + 5.0)], 1.9, self.pal.fg, 0.9);
        self.g.text(s, Font::Title, Rect { x: r.x + 36.0, w: r.w - 44.0, ..r }, self.pal.fg, 1.0, Align::Left);
        *y += 40.0;
    }

    fn entry(&mut self, i: usize, e: &Entry, y: &mut f32) {
        let pal = self.pal;
        let r = Rect::new(EDGE, *y, W - 2.0 * EDGE, LINE);
        *y += high(e);
        let (to, sign, text, kind) = match e {
            Entry::Line => return self.g.fill(Rect::new(EDGE + 8.0, r.y + 5.0, r.w - 16.0, 1.0), 0.0, pal.fg, 0.10),
            Entry::Head(s) => return self.g.text(s, Font::Small, Rect::new(EDGE + 10.0, r.y + 4.0, r.w - 20.0, 18.0), pal.fg, 0.55, Align::Left),
            Entry::Tiles(v) => {
                let w = (r.w - GAP) / 2.0;
                for (n, (id, s, name, how, on)) in v.iter().enumerate() {
                    let t = Rect::new(r.x + (n % 2) as f32 * (w + GAP), r.y + (n / 2) as f32 * (TILE + GAP), w, TILE);
                    let hot = self.hit(t, To::Pick(*id, true));
                    let (c, a) = if *on { (pal.accent, if hot { 0.34 } else { 0.26 }) } else { (pal.fg, if hot { 0.12 } else { 0.065 }) };
                    self.g.fill(t, 11.0, c, a);
                    draw(self.g, *s, t.x + 20.0, t.centre().1, if *on { pal.accent } else { pal.fg }, if *on { 1.0 } else { 0.8 });
                    let x = Rect { x: t.x + 39.0, w: t.w - 44.0, ..t };
                    self.g.text(name, Font::Button, Rect { y: t.y + 7.0, h: 17.0, ..x }, pal.fg, 0.96, Align::Left);
                    self.g.text(how, Font::Small, Rect { y: t.y + 23.0, h: 15.0, ..x }, pal.fg, 0.62, Align::Left);
                }
                return;
            }
            Entry::More(s, t, _) => (To::More(i), Some(*s), t, Kind::Plain),
            Entry::Item { id, sign, text, kind } => (To::Pick(*id, matches!(kind, Kind::Switch(_))), *sign, text, *kind),
        };
        if kind == Kind::Main {
            let r = Rect { h: 40.0, ..r };
            let hot = self.hit(r, to);
            self.g.sweep(r, 11.0, pal.accent, pal.accent.mix(pal.second, 0.55), if hot { 1.0 } else { 0.9 });
            if let Some(s) = sign {
                draw(self.g, s, r.x + 20.0, r.centre().1, pal.on_accent(), 1.0);
            }
            return self.g.text(text, Font::Title, Rect { x: r.x + 40.0, w: r.w - 48.0, ..r }, pal.on_accent(), 1.0, Align::Left);
        }
        if self.hit(r, to) {
            self.g.fill(r, 9.0, pal.fg, 0.10);
        }
        let cy = r.centre().1;
        let left = if let Some(s) = sign {
            draw(self.g, s, r.x + 20.0, cy, pal.fg, 0.85);
            40.0
        } else {
            12.0
        };
        self.g.text(text, Font::Body, Rect { x: r.x + left, w: r.w - left - 40.0, ..r }, pal.fg, 0.96, Align::Left);
        let x = r.x + r.w;
        match (kind, e) {
            (_, Entry::More(..)) => self.g.path(&[(x - 17.0, cy - 4.5), (x - 12.5, cy), (x - 17.0, cy + 4.5)], 1.7, pal.fg, 0.5),
            (Kind::Tick(true), _) => self.g.path(&[(x - 23.0, cy), (x - 19.0, cy + 4.0), (x - 12.0, cy - 4.5)], 2.0, pal.accent, 1.0),
            (Kind::Switch(on), _) => {
                let s = Rect::new(x - 40.0, cy - 8.5, 31.0, 17.0);
                self.g.fill(s, 8.5, if on { pal.accent } else { pal.fg }, if on { 1.0 } else { 0.18 });
                self.g.dot(if on { s.x + 22.5 } else { s.x + 8.5 }, cy, 6.0, if on { pal.on_accent() } else { pal.fg }, 0.9);
            }
            _ => {}
        }
    }
}

fn draw(g: &mut Gfx, s: Sign, x: f32, y: f32, c: Rgb, a: f32) {
    let w = 1.6;
    match s {
        Sign::Settings => settings::sign(g, Tab::Advanced, x, y, c, a),
        Sign::Sound => settings::sign(g, Tab::Sound, x, y, c, a),
        Sign::Devices => settings::sign(g, Tab::Devices, x, y, c, a),
        Sign::Island => settings::sign(g, Tab::Island, x, y, c, a),
        Sign::Hover => settings::sign(g, Tab::Behaviour, x, y, c, a),
        Sign::Update => settings::sign(g, Tab::About, x, y, c, a),
        Sign::Pc => view::chip(g, x, y, 1.0, c, a),
        Sign::Shelf => view::tray(g, x, y, 1.0, c, a),
        Sign::Search => view::glass(g, x, y, 1.0, c, a),
        Sign::Lyrics => view::lyrics_sign(g, x, y, 1.0, c, a),
        Sign::Clips => view::clip_sign(g, x, y, 1.0, c, a),
        Sign::Screens => screens::sign(g, x, y, 1.0, c, a),
        Sign::Device(k) => view::device_icon(g, k, x, y, 0.78, c, a),
        Sign::Quiet => view::moon(g, x, y, 7.0, c, a),
        Sign::Weather => pages::puff(g, x, y + 0.5, 0.95, c, a),
        Sign::Hello => pages::shining(g, x, y, 0.95, c, a, 0.0),
        Sign::Full => {
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                g.path(&[(x + i * 7.0, y + j * 2.2), (x + i * 7.0, y + j * 5.8), (x + i * 3.2, y + j * 5.8)], w, c, a);
            }
        }
        Sign::Quit => {
            let p: Vec<_> = (0..=20).map(|i| (0.24 + 1.52 * i as f32 / 20.0) * std::f32::consts::PI - std::f32::consts::FRAC_PI_2).map(|t| (x + 6.6 * t.cos(), y + 0.8 + 6.6 * t.sin())).collect();
            g.path(&p, w, c, a);
            g.line(&[(x, y - 7.2), (x, y - 0.6)], w, c, a);
        }
    }
}
