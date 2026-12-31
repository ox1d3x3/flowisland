//! The window, input, timing and settings menu. Runs on one thread.
use super::gfx::{Gfx, Rect};
use super::view::{self, Act, Hit, Row, View, CANVAS_H, CANVAS_W};
use super::{ask, audio, devices, headset, media, notify, now, pages, shell, system, unix, update, weather, Msg, Ui, WM_WAKE};
use crate::core::audio::{Audio, Channel, Level};
use crate::core::calendar::Date;
use crate::core::config::{Config, IdleMode, Look};
use crate::core::device::{Class, Device, Event, Link};
use crate::core::headset::{Brand, Choice, Power, Powers, State, Status, Switch, Topic};
use crate::core::pace::Pace;
use crate::core::rank::Kind;
use crate::core::spring::Spring;
use crate::core::state::{DeviceNews, Hud, Island, Media, Mode, Page, Raw};
use crate::core::theme::{dominant, Palette, Rgb, DEFAULT_ACCENT};
use crate::core::update::{UpdateNews, RELEASES};
use crate::core::weather::{Day, Hour, Weather};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT, SND_SYSTEM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::ViewManagement::{UIColorType, UISettings};

const WM_TRAY: u32 = WM_APP + 2;
const TICK: usize = 1;
const DEADLINE: usize = 3;
/// Seconds without activity before the idle pill dims or hides.
const IDLE_AFTER: f64 = 20.0;
/// Seconds after the pointer leaves before the panel closes.
const CLOSE_AFTER: f64 = 0.7;
/// Seconds the pointer rests on the island before that opens it.
const REST: f64 = 0.22;
/// How long the previous picture takes to fade once the island changes.
const GHOST: f32 = 0.16;
/// Seconds of quiet before a ready update may restart the app.
const UPDATE_AFTER: f64 = 30.0;
const SIZES: [u32; 4] = [85, 100, 115, 130];
const SWIPE: f32 = 90.0;

enum Ev {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    LostCapture,
    /// Notches, and whether Shift is held.
    Wheel(f32, bool),
    Middle,
    Menu,
    Tick,
    Deadline,
    Display,
    Wake,
    Taskbar,
    Colour,
    Hardware,
    Woke,
}

thread_local! {
    // The window procedure only queues. Windows may call it again while a menu
    // is open or a frame is being drawn, so it must never touch the app itself.
    static EVENTS: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static TASKBAR: RefCell<u32> = const { RefCell::new(0) };
}

fn push(e: Ev) {
    EVENTS.with(|q| q.borrow_mut().push_back(e));
}

extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    match m {
        WM_MOUSEMOVE => push(Ev::Move(xy().0, xy().1)),
        WM_MOUSELEAVE => push(Ev::Leave),
        WM_LBUTTONDOWN => push(Ev::Down(xy().0, xy().1)),
        WM_LBUTTONUP => push(Ev::Up(xy().0, xy().1)),
        WM_CAPTURECHANGED => push(Ev::LostCapture),
        WM_RBUTTONUP => push(Ev::Menu),
        WM_MOUSEWHEEL => push(Ev::Wheel((wp.0 >> 16 & 0xffff) as i16 as f32 / 120.0, wp.0 & 4 != 0)),
        WM_MBUTTONUP => push(Ev::Middle),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => push(if wp.0 == TICK { Ev::Tick } else { Ev::Deadline }),
        WM_TRAY if matches!(lp.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP | WM_CONTEXTMENU) => push(Ev::Menu),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => push(Ev::Display),
        WM_DWMCOLORIZATIONCOLORCHANGED => push(Ev::Colour),
        WM_POWERBROADCAST => { push(Ev::Tick); push(Ev::Woke) }
        WM_DEVICECHANGE => { push(Ev::Hardware); return LRESULT(1) }
        WM_WAKE => push(Ev::Wake),
        WM_CLOSE | WM_ENDSESSION => unsafe { PostQuitMessage(0) },
        _ => {
            if TASKBAR.with(|t| m != 0 && *t.borrow() == m) {
                push(Ev::Taskbar);
            }
            return unsafe { DefWindowProcW(h, m, wp, lp) };
        }
    }
    LRESULT(0)
}

/// What to do about a ready update once the window has closed.
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Nothing,
    /// The user quit: change the program but don't start it.
    Install,
    Restart,
}

struct Press {
    at: (f32, f32),
    act: Option<Act>,
    swipe: Option<Vec<u32>>,
    moved: bool,
}

struct App {
    hwnd: HWND,
    g: Gfx,
    st: Island,
    cfg: Config,
    path: PathBuf,
    save: bool,
    rx: Receiver<Msg>,
    notify: Option<Sender<notify::Cmd>>,
    media: Option<Sender<media::Cmd>>,
    audio: Option<Sender<audio::Cmd>>,
    devices: Option<Sender<devices::Cmd>>,
    headset: Option<Sender<headset::Cmd>>,
    updates: Option<Sender<update::Cmd>>,
    weather: Option<Sender<weather::Cmd>>,
    /// The newest version, once found, and what can be done about it.
    update: Option<UpdateNews>,
    leave: Leave,
    monitor: HMONITOR,
    screen: RECT,
    rows: Vec<Row>,
    hits: Vec<Hit>,
    w: Spring,
    h: Spring,
    top: Spring,
    bubble: Spring,
    content: Spring,
    light: Spring,
    alpha: Spring,
    scroll: Spring,
    slide: Spring,
    tone: Spring,
    /// Output volume as drawn.
    vol: Spring,
    /// Loudness as drawn, or NaN.
    beat: f32,
    peak: audio::Peak,
    metering: bool,
    /// What is left of the previous picture, 1 to 0, and where it was.
    ghost: (f32, Rect),
    side: f32,
    /// Shift and the wheel, until it adds up to a step.
    turned: f32,
    /// Off when Windows is set to show no animations.
    animate: bool,
    windows_light: bool,
    sliding: Option<Vec<u32>>,
    mode: Mode,
    page: Page,
    accent: Rgb,
    accent_to: Rgb,
    system_accent: Rgb,
    pointer: Option<(f32, f32)>,
    left_at: f64,
    /// Since when the pointer rests on the closed island. None once that has had its effect.
    rests: Option<f64>,
    /// Windows is set to a region that uses °F.
    fahrenheit: bool,
    active_at: f64,
    press: Option<Press>,
    clock: String,
    date: String,
    battery: Option<(u8, bool)>,
    /// Id of the sound output last seen, to notice when it changes.
    output: Option<String>,
    /// Last volume announced. Kept apart from the sliders, which run ahead of Windows.
    volume: Option<Level>,
    full: bool,
    foreground: isize,
    shift: (i32, i32),
    shift_at: f64,
    shown: bool,
    dirty: bool,
    tick_ms: u32,
    /// Bars that dance to the music are on show.
    bars_on: bool,
    /// Where the window is, and the part of it that takes the mouse.
    place: (i32, i32, i32, i32),
    region: (i32, i32, i32, i32),
    pace: Pace,
    hz: f64,
    demo: bool,
}

fn system_accent() -> Rgb {
    UISettings::new()
        .and_then(|u| u.GetColorValue(UIColorType::Accent))
        .map_or(DEFAULT_ACCENT, |c| Rgb(c.R as f32 / 255.0, c.G as f32 / 255.0, c.B as f32 / 255.0).readable())
}

fn time_strings() -> (String, String) {
    let mut b = [0u16; 80];
    unsafe {
        let n = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut b)).max(1) as usize;
        let t = String::from_utf16_lossy(&b[..n - 1]);
        let n = GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), None, w!("ddd d MMM"), Some(&mut b), PCWSTR::null()).max(1) as usize;
        (t, String::from_utf16_lossy(&b[..n - 1]))
    }
}

/// Date words in the user's language.
fn date_words(d: Date, format: PCWSTR) -> String {
    let mut b = [0u16; 120];
    let t = SYSTEMTIME { wYear: d.year.clamp(1601, 9999) as u16, wMonth: d.month as u16, wDay: d.day as u16, ..Default::default() };
    let n = unsafe { GetDateFormatEx(PCWSTR::null(), if format.is_null() { DATE_LONGDATE } else { ENUM_DATE_FORMATS_FLAGS(0) }, Some(&t), format, Some(&mut b), PCWSTR::null()) }.max(1) as usize;
    String::from_utf16_lossy(&b[..n - 1])
}

fn locale_number(what: u32) -> u32 {
    let mut n = 0u32;
    // Windows writes a number instead of text when asked to; the size counts in letters.
    let b = unsafe { std::slice::from_raw_parts_mut(&mut n as *mut u32 as *mut u16, 2) };
    unsafe { GetLocaleInfoEx(PCWSTR::null(), what | LOCALE_RETURN_NUMBER, Some(b)) };
    n
}

/// Of the regions with US measures, only these also use °F.
fn uses_fahrenheit() -> bool {
    let mut b = [0u16; 16];
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SISO3166CTRYNAME, Some(&mut b)) }.max(1) as usize;
    ["US", "BS", "BZ", "KY", "PW", "LR", "FM", "MH"].contains(&String::from_utf16_lossy(&b[..n - 1]).as_str())
}

/// Primary screen, its area and scale.
fn primary() -> (HMONITOR, RECT, f32) {
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (m, mi.rcMonitor, x as f32 / 96.0)
    }
}

/// How often this monitor shows a new picture, in Hz.
fn refresh_rate(m: HMONITOR) -> f64 {
    unsafe {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let mut d = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        let known = GetMonitorInfoW(m, &mut i as *mut _ as *mut MONITORINFO).as_bool() && EnumDisplaySettingsW(PCWSTR(i.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut d).as_bool();
        if known { d.dmDisplayFrequency as f64 } else { 0.0 }
    }
}

/// Smallest area holding both.
fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y)
}

impl App {
    fn new(hwnd: HWND, g: Gfx, rx: Receiver<Msg>, cfg: Config, path: PathBuf, demo: bool) -> Result<Self> {
        let (monitor, screen, _) = primary();
        let (clock, date) = time_strings();
        let accent = system_accent();
        let mut st = Island::default();
        st.welcome = !cfg.welcomed && !demo;
        st.tick(0.0, false);
        let top = if cfg.notch { 0.0 } else { 8.0 };
        Ok(Self {
            hwnd, g, st, path, save: false, rx, notify: None, media: None, audio: None, devices: None, headset: None, updates: None, weather: None, update: None, leave: Leave::Nothing, monitor, screen, rows: vec![], hits: vec![],
            w: Spring::new(60.0, 0.42, 0.26), h: Spring::new(30.0, 0.40, 0.20), top: Spring::new(top, 0.4, 0.2),
            bubble: Spring::new(0.0, 0.45, 0.25), content: Spring::new(0.0, 0.30, 0.0), light: Spring::new(0.0, 0.3, 0.0),
            alpha: Spring::new(0.0, 0.5, 0.0), scroll: Spring::new(0.0, 0.25, 0.0), slide: Spring::new(0.0, 0.32, 0.1),
            tone: Spring::new((cfg.look == Look::White || (cfg.look == Look::Windows && shell::windows_is_light())) as u8 as f32, 0.45, 0.0),
            vol: Spring::new(0.0, 0.22, 0.0), beat: f32::NAN, peak: Default::default(), metering: false, ghost: (0.0, Rect::default()), side: 0.0, turned: 0.0, animate: shell::animations(),
            windows_light: shell::windows_is_light(), sliding: None, mode: Mode::Idle, page: Page::Home, accent, accent_to: accent, system_accent: accent, pointer: None, left_at: 0.0, rests: None, fahrenheit: uses_fahrenheit(),
            active_at: now(), press: None, clock, date, battery: system::battery(), output: None, volume: None, full: false, foreground: 0,
            shift: (0, 0), shift_at: now(), shown: false, dirty: true, tick_ms: 0, bars_on: false, place: Default::default(), region: Default::default(), pace: Pace::new(refresh_rate(monitor)), hz: refresh_rate(monitor), demo, cfg,
        })
    }

    fn rect(&self) -> Rect {
        let w = self.w.pos.clamp(20.0, CANVAS_W - 20.0);
        // Only while minimising may it leave through the top edge.
        let top = if self.full || self.top.pos < -3.0 { self.top.pos } else { self.top.pos.max(0.0) };
        Rect::new((CANVAS_W - w) / 2.0, top, w, self.h.pos.clamp(20.0, CANVAS_H - 12.0))
    }

    fn hit(&self, p: (f32, f32)) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| h.r.has(p))
    }

    fn wake_up(&mut self) {
        self.active_at = now();
        self.dirty = true;
    }

    fn on(&mut self, e: Ev) {
        let s = self.g.scale;
        match e {
            Ev::Move(x, y) => {
                let p = (x / s, y / s);
                if self.pointer.is_none() {
                    unsafe {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                    }
                }
                if self.pointer.is_none() {
                    self.rests = Some(now());
                }
                self.pointer = Some(p);
                // Reaching for the small volume message opens the full card.
                if matches!(self.st.hud(), Some(Hud::Volume { .. })) && self.mode == Mode::Hud {
                    self.st.show_volume(now());
                }
                if let Some(pr) = &mut self.press {
                    let dx = p.0 - pr.at.0;
                    if dx.abs() > 6.0 {
                        pr.moved = true;
                    }
                    let slide = if let Some(Act::Slide(c, x0, w)) = pr.act { Some((c, (p.0 - x0) / w)) } else { None };
                    if pr.moved && pr.swipe.is_some() {
                        self.sliding = pr.swipe.clone();
                        self.slide.snap(dx);
                    }
                    if let Some((c, v)) = slide {
                        self.set_level(c, v);
                    }
                }
                self.wake_up();
            }
            Ev::Leave => {
                self.pointer = None;
                self.rests = None;
                self.left_at = now();
                self.wake_up();
            }
            Ev::Down(x, y) => {
                self.rests = None; // Whoever clicks has decided.
                let p = (x / s, y / s);
                let h = self.hit(p).map(|h| (h.act.clone(), h.swipe.clone()));
                let (act, swipe) = h.map_or((None, None), |h| (Some(h.0), h.1));
                if let Some(Act::Slide(c, x0, w)) = act {
                    self.set_level(c, (p.0 - x0) / w);
                }
                self.press = Some(Press { at: p, act, swipe, moved: false });
                unsafe { SetCapture(self.hwnd) };
            }
            Ev::Up(x, y) => {
                let p = (x / s, y / s);
                let Some(pr) = self.press.take() else { return };
                unsafe { let _ = ReleaseCapture(); }
                if pr.moved && pr.swipe.is_some() {
                    self.slide.target = if self.slide.pos.abs() > SWIPE { 420.0 * self.slide.pos.signum() } else { 0.0 };
                } else if let Some(Act::Seek(x0, w)) = pr.act {
                    self.seek((p.0 - x0) / w);
                } else if let (Some(a), Some(h)) = (pr.act, self.hit(p)) {
                    // Released where it was pressed.
                    if h.act == a {
                        self.act(a);
                    }
                }
                self.wake_up();
            }
            Ev::LostCapture => {
                if self.press.take().is_some() {
                    self.slide.target = 0.0;
                    self.dirty = true;
                }
            }
            Ev::Wheel(d, shift) => {
                self.rests = None;
                // An open panel with nothing to scroll leaves the wheel to the volume too.
                if self.st.expanded && self.st.page == Page::Home && self.most_scroll() <= 0.0 {
                    let at = self.st.audio.out.map_or(0.5, |l| l.at);
                    self.set_level(Channel::Out, at + d * 0.02);
                    self.wake_up();
                } else if !self.st.expanded && shift {
                    self.turned += d;
                    if self.turned.abs() >= 1.0 {
                        let next = self.st.audio.step_output(-self.turned.signum() as i32).map(|e| e.id.clone());
                        self.turned = 0.0;
                        if let Some(id) = next {
                            self.act(Act::UseSound(id));
                        }
                    }
                    self.st.show_volume(now());
                    self.wake_up();
                } else if !self.st.expanded {
                    let at = self.st.audio.out.map_or(0.5, |l| l.at);
                    if self.audio.is_some() {
                        self.sound(audio::Cmd::Nudge(d * 0.02));
                    } else {
                        self.set_level(Channel::Out, at + d * 0.02);
                    }
                    if (d > 0.0 && at > 0.999) || (d < 0.0 && at < 0.001) {
                        self.w.vel += 120.0 * d.signum(); // Nowhere further to go.
                    }
                    self.st.show_volume(now());
                    self.wake_up();
                } else {
                    self.scroll.target -= d * 58.0;
                    self.clamp_scroll();
                    self.wake_up();
                }
            }
            Ev::Middle => {
                if !self.st.expanded {
                    self.act(Act::Mute(Channel::Out));
                }
            }
            Ev::Menu => self.menu(),
            Ev::Tick => self.tick(),
            Ev::Deadline => self.dirty = true,
            Ev::Display => self.display(),
            Ev::Colour => {
                self.system_accent = system_accent();
                self.dirty = true;
            }
            Ev::Hardware => self.look_for_devices(),
            Ev::Woke => {
                self.look_for_devices();
                self.ask_weather(weather::Cmd::Fresh);
            }
            Ev::Taskbar => shell::tray(self.hwnd, WM_TRAY, true),
            Ev::Wake => {
                while let Ok(m) = self.rx.try_recv() {
                    self.msg(m);
                }
            }
        }
    }

    fn msg(&mut self, m: Msg) {
        let t = now();
        match m {
            Msg::Notices(list) => {
                let fresh = self.st.sync(list, &self.cfg.habits, t);
                let loud = fresh.iter().filter_map(|id| self.st.notice(*id)).any(|n| n.kind != Kind::Promo);
                if loud && self.cfg.sound && !self.full {
                    unsafe { let _ = PlaySoundW(w!("Notification.Default"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM); }
                }
                if !fresh.is_empty() {
                    self.active_at = t;
                }
            }
            Msg::Access(ok) => self.st.access_denied = !ok,
            Msg::Media(m) => {
                let was = self.st.media.as_ref().is_some_and(|m| m.playing);
                if m.as_ref().is_some_and(|m| m.playing) != was {
                    self.active_at = t;
                }
                self.st.set_media(m, t);
            }
            Msg::Volume(l) => {
                let was = self.volume.replace(l);
                if self.st.audio.out.is_some() && !self.sliding_volume(Channel::Out) {
                    self.st.audio.out = Some(l);
                }
                let changed = was.is_none_or(|w| (w.at - l.at).abs() > 0.004 || w.muted != l.muted);
                if self.mode == Mode::Volume {
                    self.st.show_volume(t);
                } else if changed && self.cfg.volume && !self.st.expanded {
                    self.st.show_hud(Hud::Volume { level: l.at, muted: l.muted }, t);
                    self.active_at = t;
                }
            }
            Msg::Mic(_) if self.sliding_volume(Channel::Mic) => {}
            Msg::Mic(l) => self.st.audio.mic = Some(l),
            Msg::Audio(mut a) => {
                // While a slider is held it leads, and what Windows reports is a moment old.
                if let Some(Act::Slide(c, ..)) = self.press.as_ref().and_then(|p| p.act.clone()) {
                    if let (Some(l), Some(m)) = (a.level_mut(c), self.st.audio.level(c)) {
                        *l = m;
                    }
                }
                let now_on = a.output().map(|e| (e.id.clone(), e.name.clone()));
                if let Some((id, name)) = now_on {
                    let before = self.output.replace(id.clone());
                    if before.as_ref() != Some(&id) {
                        self.volume = a.out;
                    }
                    let moved = before.is_some_and(|o| o != id);
                    if moved && !self.st.expanded {
                        self.st.show_hud(Hud::Output(name), t);
                        self.active_at = t;
                    }
                }
                let same = |x: &[crate::core::audio::Endpoint], y: &[crate::core::audio::Endpoint]| x.iter().map(|e| &e.id).eq(y.iter().map(|e| &e.id));
                // Headphones often appear here before Windows lists them as connected.
                if !same(&a.outputs, &self.st.audio.outputs) || !same(&a.inputs, &self.st.audio.inputs) {
                    self.look_for_devices();
                }
                self.st.audio = a;
                self.clamp_scroll();
            }
            Msg::Devices(list) => {
                // A reading that was under way when the feature was switched off.
                let list = if self.cfg.devices { list } else { vec![] };
                self.device_news(list, t);
            }
            Msg::Weather(n) => {
                use weather::News;
                self.st.no_weather = None;
                match n {
                    News::Now(w) => self.st.weather = Some(w),
                    News::Place(p) => {
                        self.cfg.place = Some(p);
                        self.save = true;
                        self.st.weather = None;
                    }
                    News::NoSuchPlace(name) => {
                        shell::log(&format!("weather: no place called {name:?}"));
                        self.st.weather = None;
                        self.st.no_weather = Some("There is no town by that name. Try the nearest larger one, or its English name.");
                    }
                    News::NoLocation => {
                        self.st.weather = None;
                        self.st.no_weather = Some("Windows isn't sharing where this PC is. Choose a town to see its weather.");
                    }
                    // An older answer is better than none.
                    News::Failed => self.st.no_weather = Some("The weather service can't be reached. FlowIsland will try again."),
                }
            }
            Msg::Headset(id, status) => {
                if let (Status::Ready(s), Some(d)) = (&status, self.st.devices.list.iter_mut().find(|d| d.id == id)) {
                    if let Some(w) = s.power.worn() {
                        (d.battery, d.charging, d.parts) = (Some(w.level), w.charging, s.power);
                    }
                }
                if let Some(h) = self.st.headset.as_mut().filter(|h| h.0 == id) {
                    h.1 = status;
                    self.clamp_scroll();
                }
            }
            Msg::Update { news, asked } => {
                if matches!(news, UpdateNews::Ready(_) | UpdateNews::Out(_)) {
                    self.update = Some(news.clone());
                }
                // Automatic updates stay silent until the new version is running.
                if asked || matches!(news, UpdateNews::Out(_)) {
                    self.st.show_hud(Hud::Update(news), t);
                    self.active_at = t;
                }
            }
        }
        self.dirty = true;
    }

    fn tell(&self, c: media::Cmd) {
        if let Some(t) = &self.media {
            let _ = t.send(c);
        }
    }

    fn sliding_volume(&self, c: Channel) -> bool {
        matches!(self.press.as_ref().and_then(|p| p.act.as_ref()), Some(Act::Slide(s, ..)) if *s == c)
    }

    fn sound(&self, c: audio::Cmd) {
        if let Some(t) = &self.audio {
            let _ = t.send(c);
        }
    }

    fn ask_weather(&self, c: weather::Cmd) {
        if let Some(t) = &self.weather {
            let _ = t.send(c);
        }
    }

    fn choose_place(&mut self) {
        let old = self.cfg.place.as_ref().map_or("", |p| &p.name).to_string();
        if let Some(name) = ask::line("Weather", "Town or city:", &old) {
            self.st.no_weather = None;
            self.st.weather = None;
            self.ask_weather(weather::Cmd::Find(name));
            self.cfg.weather = true;
            self.open(Page::Weather);
        }
    }

    /// Brings the calendar up to date, or moves it.
    fn turn_calendar(&mut self, away: i32) {
        let t = unsafe { GetLocalTime() };
        let c = &mut self.st.calendar;
        let today = Date { year: t.wYear as i32, month: t.wMonth as u32, day: t.wDay as u32 };
        let away = away.clamp(-2400, 2400);
        if c.today == today && c.away == away && !c.names.is_empty() {
            return;
        }
        (c.today, c.away) = (today, away);
        c.first = locale_number(LOCALE_IFIRSTDAYOFWEEK).min(6);
        c.long = date_words(today, PCWSTR::null());
        let (year, month) = c.month();
        c.title = date_words(Date { year, month, day: 1 }, w!("MMMM yyyy"));
        // The first of June 2026 was a Monday.
        c.names = (1..=7).map(|day| date_words(Date { year: 2026, month: 6, day }, w!("ddd"))).collect();
        self.dirty = true;
    }

    fn look_for_devices(&self) {
        if let Some(t) = &self.devices {
            let _ = t.send(devices::Cmd::Changed);
        }
    }

    fn device_news(&mut self, list: Vec<Device>, t: f64) {
        // One message at a time; the last is the most important.
        let mut news = self.st.devices.sync(list, self.cfg.low_battery);
        news.sort_by_key(|e| match e {
            Event::Disconnected(_) => 0,
            Event::Connected(_) => 1,
            Event::Low(_) => 2,
        });
        for e in news {
            let hud = match e {
                Event::Connected(d) if self.cfg.connect_alerts => Hud::Device(DeviceNews::Connected, d),
                Event::Disconnected(d) if self.cfg.connect_alerts => Hud::Device(DeviceNews::Disconnected, d),
                Event::Low(d) => Hud::Device(DeviceNews::Low, d),
                _ => continue,
            };
            self.st.show_hud(hud, t);
            self.active_at = t;
        }
    }

    /// Moves a slider. The screen follows at once and Windows a moment later.
    fn set_level(&mut self, c: Channel, v: f32) {
        let v = v.clamp(0.0, 1.0);
        if let Some(l) = self.st.audio.level_mut(c) {
            *l = Level { at: v, muted: l.muted && v == 0.0 };
            self.sound(audio::Cmd::Set(c, v));
        }
    }

    fn seek(&mut self, f: f32) {
        let t = now();
        if let Some(m) = &mut self.st.media {
            let p = f.clamp(0.0, 1.0) as f64 * m.duration;
            (m.position, m.at) = (p, t);
            self.tell(media::Cmd::Seek(p));
        }
    }

    fn dismiss(&mut self, ids: &[u32]) {
        self.st.dismiss(ids);
        if let Some(t) = &self.notify {
            let real = ids.iter().copied().filter(|id| *id < SAMPLE_ID).collect();
            let _ = t.send(notify::Cmd::Remove(real));
        }
    }

    fn learn(&mut self, id: u32, opened: bool) {
        if let Some(n) = self.st.notice(id) {
            let app = n.raw.app_id.clone();
            self.cfg.habits.record(&app, opened);
            self.save = true;
        }
    }

    fn act(&mut self, a: Act) {
        let t = now();
        match a {
            Act::Toggle => {
                if self.st.welcome {
                    return;
                }
                self.st.expanded = !self.st.expanded;
                self.st.close_volume();
                self.go(Page::Home);
                self.st.open_group = None;
                self.left_at = t;
            }
            Act::Menu => self.menu(),
            Act::Open(id) => {
                if let Some(n) = self.st.notice(id) {
                    shell::open_app(&n.raw.app_id.clone());
                }
                self.learn(id, true);
                self.dismiss(&[id]);
                self.st.expanded = false;
            }
            Act::Dismiss(ids) => {
                if let Some(id) = ids.first() {
                    self.learn(*id, false);
                }
                self.dismiss(&ids);
            }
            Act::Copy(c) => {
                if shell::copy(self.hwnd, &c) {
                    self.st.end_peek();
                    self.st.expanded = false;
                    self.st.show_hud(Hud::Copied, t);
                }
            }
            Act::PlayPause => {
                // Show the change at once; the player confirms it shortly.
                if let Some(mut m) = self.st.media.clone() {
                    (m.position, m.at, m.playing) = (m.now_at(t), t, !m.playing);
                    self.st.set_media(Some(m), t);
                }
                self.tell(media::Cmd::PlayPause);
            }
            Act::Next => self.tell(media::Cmd::Next),
            Act::Prev => self.tell(media::Cmd::Prev),
            Act::Nothing | Act::Seek(..) | Act::Slide(..) => {}
            Act::Mute(c) => {
                if let Some(l) = self.st.audio.level_mut(c) {
                    l.muted ^= true;
                    let on = l.muted;
                    self.sound(audio::Cmd::Mute(c, on));
                }
            }
            Act::UseSound(id) => {
                for list in [&mut self.st.audio.outputs, &mut self.st.audio.inputs] {
                    if list.iter().any(|e| e.id == id) {
                        list.iter_mut().for_each(|e| e.default = e.id == id);
                    }
                }
                self.sound(audio::Cmd::Use(id));
            }
            Act::Page(p) => self.go(p),
            Act::Show(p) => self.open(p),
            Act::Month(0) => self.turn_calendar(0),
            Act::Month(n) => self.turn_calendar(self.st.calendar.away + n),
            Act::ChoosePlace => self.choose_place(),
            Act::Link(u) => shell::open(u.into()),
            Act::OnIsland(id) => {
                if !self.cfg.hidden_devices.remove(&id) {
                    self.cfg.hidden_devices.insert(id);
                }
                self.save = true;
            }
            Act::Headset(id) => self.open_headset(id),
            Act::Wish(s) => {
                if let Some((_, Status::Ready(state))) = &mut self.st.headset {
                    state.expect(s); // Shown at once. The headset confirms or corrects it.
                }
                self.tell_headset(headset::Cmd::Set(s));
            }
            Act::Timer(m) => {
                self.st.timer_len = m as f64 * 60.0;
                self.st.timer_end = Some(t + self.st.timer_len);
            }
            Act::CancelTimer => self.st.timer_end = None,
            Act::ClearAll => {
                let ids: Vec<u32> = self.st.notices.iter().map(|n| n.raw.id).collect();
                self.dismiss(&ids);
            }
            Act::Group(id) => self.st.open_group = Some(id),
            Act::FixAccess => shell::open("ms-settings:privacy-notifications".into()),
            Act::OpenDnd => shell::open("ms-settings:notifications".into()),
            Act::WelcomeDone => {
                self.st.welcome = false;
                self.cfg.welcomed = true;
                self.save = true;
            }
        }
        self.wake_up();
    }

    fn tell_headset(&self, c: headset::Cmd) {
        if let Some(t) = &self.headset {
            let _ = t.send(c);
        }
    }

    fn open_headset(&mut self, id: String) {
        let Some((name, brand)) = self.st.devices.present().find(|d| d.id == id).and_then(|d| Some((d.name.clone(), d.brand?))) else { return };
        let status = if self.demo { Status::Ready(sample_headset()) } else { Status::Connecting };
        // Coming straight back to it: keep what is known, since the connection is still there.
        if !matches!(&self.st.headset, Some((old, Status::Ready(_))) if *old == id) {
            self.st.headset = Some((id.clone(), status));
        }
        self.tell_headset(headset::Cmd::Open { id, name, brand });
        self.open(Page::Headset);
    }

    fn open(&mut self, p: Page) {
        self.st.expanded = !self.st.welcome;
        self.st.close_volume();
        self.go(p);
        self.left_at = now();
    }

    fn go(&mut self, p: Page) {
        self.st.page = p;
        self.turn_calendar(0); // The weather page needs the names of the days, too.
        if p == Page::Weather {
            self.ask_weather(weather::Cmd::Fresh);
        }
        self.scroll.snap(0.0);
    }

    fn tick(&mut self) {
        let t = now();
        let s = time_strings();
        if (&s.0, &s.1) != (&self.clock, &self.date) {
            (self.clock, self.date) = s;
            self.turn_calendar(self.st.calendar.away);
            self.dirty = true;
        }
        if !self.demo {
            let b = system::battery();
            if let (Some((p, ac)), Some((op, oac))) = (b, self.battery) {
                if ac != oac || (!ac && op > 20 && p <= 20) {
                    self.st.show_hud(Hud::Power { percent: p, charging: ac }, t);
                    self.active_at = t;
                }
            }
            if b != self.battery {
                self.battery = b;
                self.dirty = true;
            }
        }
        let full = self.cfg.minimise_fullscreen && shell::fullscreen_on(self.hwnd, self.monitor);
        if full != self.full {
            self.full = full;
            self.st.expanded &= !full;
            self.wake_up();
        }
        // Another topmost window may have covered the island.
        let f = unsafe { GetForegroundWindow() }.0 as isize;
        if f != self.foreground {
            self.foreground = f;
            unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        }
        // Windows does not always tell when the island shrinks away from under the pointer.
        if self.pointer.is_some() && self.press.is_none() && self.region != Default::default() {
            let (mut p, mut r) = (POINT::default(), RECT::default());
            let known = unsafe { GetCursorPos(&mut p).and_then(|_| GetWindowRect(self.hwnd, &mut r)).is_ok() };
            let (x, y, a) = (p.x - r.left, p.y - r.top, self.region);
            if known && (x < a.0 || y < a.1 || x >= a.2 || y >= a.3) {
                self.on(Ev::Leave);
            }
        }
        if self.cfg.pixel_shift && t - self.shift_at > 60.0 && self.pointer.is_none() {
            self.shift_at = t;
            let k = (t / 60.0) as i32;
            self.shift = ([0, 1, 2, 1, 0, -1, -2, -1][(k % 8) as usize], [0, 1, 2, 1][(k / 8 % 4) as usize]);
            self.dirty = true;
        }
        if self.st.timer_end.is_some() || self.st.expanded {
            self.dirty = true;
        }
        if t - self.active_at > IDLE_AFTER && self.alpha.target > 0.9 && self.mode == Mode::Idle {
            self.dirty = true;
        }
        // Nothing is on screen and nobody is using it, so a restart goes unnoticed.
        let quiet = self.mode == Mode::Idle && !self.full && self.pointer.is_none() && self.press.is_none() && t - self.active_at > UPDATE_AFTER;
        if quiet && self.cfg.auto_update && matches!(self.update, Some(UpdateNews::Ready(_))) {
            self.quit(Leave::Restart);
        }
        if std::mem::take(&mut self.save) {
            if let Err(e) = self.cfg.save(&self.path) {
                shell::log(&format!("could not save settings: {e}"));
            }
        }
    }

    fn quit(&mut self, how: Leave) {
        self.leave = how;
        unsafe { PostQuitMessage(0) };
    }

    fn display(&mut self) {
        let (m, r, dpi) = primary();
        let scale = dpi * self.cfg.scale_percent as f32 / 100.0;
        (self.monitor, self.screen) = (m, r);
        if (scale - self.g.scale).abs() > 0.001 {
            if let Err(e) = self.g.resize(scale) {
                shell::log(&format!("could not resize: {e}"));
            }
            self.region = Default::default();
        }
        self.hz = refresh_rate(m);
        self.pace.refresh(self.hz);
        self.windows_light = shell::windows_is_light();
        self.animate = shell::animations();
        self.dirty = true;
    }

    fn clamp_scroll(&mut self) {
        self.scroll.target = self.scroll.target.clamp(0.0, self.most_scroll());
    }

    fn most_scroll(&self) -> f32 {
        if self.st.page == Page::Sound {
            let (all, seen) = view::sound_height(&self.st);
            all - seen
        } else if self.st.page == Page::Headset {
            let (all, seen) = view::headset_height(&self.st);
            all - seen
        } else if self.st.page == Page::Devices {
            let (all, seen) = pages::devices_height(&self.st);
            all - seen
        } else if self.st.page == Page::Home {
            (self.rows.len() as f32 * 58.0 - view::list_height(self.rows.len())).max(0.0)
        } else {
            0.0
        }
    }

    /// Moves everything forward. Returns true while something is still moving.
    fn step(&mut self, dt: f32) -> bool {
        let t = now();
        let hold = self.pointer.is_some() || self.press.is_some();
        if !self.full {
            self.st.tick(t, hold);
        }
        if self.st.expanded && !hold && t - self.left_at > CLOSE_AFTER {
            self.st.expanded = false;
        }
        // A resting pointer opens what it is on: the weather, a battery, or the whole panel.
        if self.cfg.hover && !self.full && self.press.is_none() && self.rests.is_some_and(|r| t - r >= REST) {
            self.rests = None;
            if !self.st.expanded && matches!(self.mode, Mode::Idle | Mode::Activity) {
                let page = self.pointer.and_then(|p| self.hit(p)).and_then(|h| if let Act::Show(p) = h.act { Some(p) } else { None });
                self.st.open_group = None;
                self.open(page.unwrap_or(Page::Home));
            }
        }
        // A finished swipe removes the notification.
        if let Some(ids) = &self.sliding {
            if self.press.is_none() {
                if self.slide.target != 0.0 && self.slide.pos.abs() > 300.0 {
                    let ids = ids.clone();
                    self.learn(ids[0], false);
                    self.dismiss(&ids);
                    self.sliding = None;
                    self.slide.snap(0.0);
                } else if self.slide.settled() {
                    self.sliding = None;
                }
            }
        }

        // Worked out here so that it can never lag behind or be forgotten.
        self.st.pc = this_pc(self.battery);
        let mode = self.st.mode(t);
        let before = self.rect();
        let mut changed = mode != self.mode;
        if self.st.page == Page::Headset && self.st.headset_device().is_none() {
            self.go(Page::Home); // It was switched off or put away.
        }
        let page = if mode == Mode::Expanded { self.st.page } else { Page::Home };
        if page != self.page {
            if self.page == Page::Headset {
                self.tell_headset(headset::Cmd::Close);
            }
            self.page = page;
            // Pages slide past each other; opening and closing do not.
            self.side = match (changed, page) {
                (true, _) => 0.0,
                (_, Page::Home) => -1.0,
                _ => 1.0,
            };
            changed = true;
            self.content.snap(0.0);
            self.sound(audio::Cmd::Watch(page == Page::Sound));
        }
        if changed {
            self.g.remember(((before.y + before.h + 2.0).max(1.0) * self.g.scale) as i32);
            self.ghost = (1.0, before);
        }
        self.rows = if mode == Mode::Expanded { view::rows(&self.st.groups(&self.cfg.habits, unix())) } else { vec![] };
        self.clamp_scroll();
        if mode != self.mode {
            let growing = matches!(mode, Mode::Expanded | Mode::Peek(_) | Mode::Welcome | Mode::Volume);
            self.side = 0.0;
            self.w.tune(if growing { 0.42 } else { 0.36 }, if growing { 0.26 } else { 0.12 });
            self.h.tune(if growing { 0.44 } else { 0.34 }, if growing { 0.24 } else { 0.08 });
            self.content.snap(0.0);
            self.content.target = 1.0;
            self.slide.snap(0.0);
            self.sliding = None;
            self.active_at = t;
            self.mode = mode;
        }
        self.content.target = 1.0;
        let (mut w, h) = view::measure(&self.g, &self.st, &self.cfg, mode, &self.rows, (&self.clock, &self.date, self.fahrenheit()), t);
        if self.pointer.is_some() && matches!(mode, Mode::Idle | Mode::Activity | Mode::Hud) {
            w += 8.0;
        }
        // Gives a little under a press.
        let h = if self.press.as_ref().is_some_and(|p| matches!(p.act, Some(Act::Toggle))) && mode != Mode::Expanded {
            w -= 9.0;
            h - 2.0
        } else {
            h
        };
        self.top.target = if self.cfg.notch { 0.0 } else { 8.0 };
        // Minimised: draws itself together and slips out through the top edge.
        let (w, h) = if self.full {
            self.top.target = -34.0;
            (72.0, 24.0)
        } else {
            (w, h)
        };
        self.w.target = w;
        self.h.target = h;
        self.bubble.target = (mode == Mode::Activity && self.st.live_media(t) && self.st.timer_end.is_some()) as u8 as f32;
        self.light.target = self.pointer.is_some() as u8 as f32;
        let idle = mode == Mode::Idle && self.pointer.is_none() && t - self.active_at > IDLE_AFTER;
        // Batteries that should always show keep the island dimly visible.
        let pinned = !view::tags(&self.st, &self.cfg).is_empty();
        self.alpha.target = match self.cfg.idle {
            _ if self.full => 0.0,
            IdleMode::Dim if idle => 0.42,
            // Not quite zero, so the pointer can still find it.
            IdleMode::Hide if idle && !pinned => 0.012,
            IdleMode::Hide if idle => 0.42,
            _ => 1.0,
        };

        self.tone.target = match self.cfg.look {
            Look::Black => 0.0,
            Look::White => 1.0,
            Look::Windows => self.windows_light as u8 as f32,
        };
        self.vol.target = self.st.audio.out.map_or(0.0, |l| l.at);
        if self.sliding_volume(Channel::Out) {
            self.vol.snap(self.vol.target); // Stays under the finger.
        }
        let p = self.peak.get();
        self.beat = if !self.metering || p.is_nan() {
            f32::NAN
        } else {
            let from = if self.beat.is_nan() { 0.0 } else { self.beat };
            from + (p - from) * (1.0 - (-dt * if p > from { 28.0 } else { 9.0 }).exp())
        };
        self.accent_to = self.pick_accent(mode, t);
        let k = 1.0 - (-dt * 7.0).exp();
        let d = (self.accent.0 - self.accent_to.0).abs() + (self.accent.1 - self.accent_to.1).abs() + (self.accent.2 - self.accent_to.2).abs();
        let recolour = d > 0.01;
        self.accent = if recolour { self.accent.mix(self.accent_to, k) } else { self.accent_to };

        let mut moving = recolour;
        if self.ghost.0 > 0.0 {
            self.ghost.0 = (self.ghost.0 - dt / GHOST).max(0.0);
            moving = true;
            if self.ghost.0 == 0.0 || !self.animate {
                self.ghost.0 = 0.0;
                self.g.forget();
            }
        }
        for s in [&mut self.w, &mut self.h, &mut self.top, &mut self.bubble, &mut self.content, &mut self.light, &mut self.alpha, &mut self.scroll, &mut self.tone, &mut self.vol] {
            if !self.animate {
                s.snap(s.target);
            }
            moving |= s.step(dt);
        }
        if self.press.is_none() {
            moving |= self.slide.step(dt);
        }
        self.timers(mode, t);
        moving
    }

    fn fahrenheit(&self) -> bool {
        self.cfg.fahrenheit.unwrap_or(self.fahrenheit)
    }

    fn pick_accent(&self, mode: Mode, _t: f64) -> Rgb {
        if self.cfg.mono {
            return Rgb(0.88, 0.88, 0.9);
        }
        if !self.cfg.dynamic_theme {
            return self.system_accent;
        }
        let from = match mode {
            Mode::Peek(id) => self.st.notice(id).and_then(|n| n.raw.icon.as_ref()),
            Mode::Activity | Mode::Expanded | Mode::Hud => self.st.media.as_ref().and_then(|m| m.art.as_ref()),
            _ => None,
        };
        from.and_then(|i| dominant(&i.bgra)).unwrap_or(self.system_accent)
    }

    fn timers(&mut self, mode: Mode, t: f64) {
        unsafe {
            let visible = self.alpha.target > 0.0;
            let fast = visible && (self.st.timer_end.is_some() || mode == Mode::Expanded);
            let ms = if fast { 250 } else { 1000 };
            if ms != self.tick_ms {
                self.tick_ms = ms;
                SetCoalescableTimer(Some(self.hwnd), TICK, ms, None, if fast { 0 } else { 250 });
            }
            let bars = visible && (mode == Mode::Volume || mode == Mode::Activity && self.st.media.as_ref().is_some_and(|m| m.playing));
            if bars != self.metering {
                self.metering = bars;
                self.sound(audio::Cmd::Meter(bars));
            }
            self.bars_on = bars;
            let mut next = if self.full { None } else { self.st.next_deadline(t) };
            if self.st.expanded && self.pointer.is_none() {
                let c = self.left_at + CLOSE_AFTER;
                next = Some(next.map_or(c, |n| n.min(c)));
            }
            if let Some(r) = self.rests.filter(|_| self.cfg.hover && matches!(mode, Mode::Idle | Mode::Activity)) {
                next = Some(next.map_or(r + REST, |n| n.min(r + REST)));
            }
            match next {
                Some(d) => { SetTimer(Some(self.hwnd), DEADLINE, (((d - t) * 1000.0) as i64 + 12).clamp(12, 3_600_000) as u32, None); }
                None => { let _ = KillTimer(Some(self.hwnd), DEADLINE); }
            }
        }
    }

    fn draw(&mut self) {
        if self.alpha.pos <= 0.004 && self.alpha.target == 0.0 {
            if std::mem::replace(&mut self.shown, false) {
                unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); }
            }
            return;
        }
        let r = self.rect();
        let v = View {
            st: &self.st, cfg: &self.cfg, mode: self.mode, rows: &self.rows, r, bubble: self.bubble.pos, pal: Palette::new(self.accent, self.tone.pos),
            content: self.content.pos, ghost: (self.ghost.0 * self.ghost.0, self.ghost.1), side: self.side, vol: self.vol.pos, beat: self.beat, pointer: self.pointer, light: self.light.pos,
            swipe: self.sliding.as_ref().map(|i| (i[0], self.slide.pos)), scroll: self.scroll.pos,
            now: now(), unix: unix(), clock: &self.clock, date: &self.date, fahrenheit: self.fahrenheit(), battery: self.battery,
        };
        match self.g.frame(|g| view::draw(g, &v)).and_then(|h| h) {
            Ok(h) => self.hits = h,
            Err(_) => {
                // The graphics device was reset. Try again shortly, without spinning.
                std::thread::sleep(std::time::Duration::from_millis(100));
                return self.dirty = true;
            }
        }
        let s = self.g.scale;
        let x = (self.screen.left + self.screen.right) / 2 - self.g.px.0 / 2 + self.shift.0;
        let y = self.screen.top + if self.cfg.notch { 0 } else { self.shift.1 };
        let rows = ((r.y + r.h + 4.0).max(1.0) * s).ceil() as i32;
        if self.g.direct() {
            self.settle_window(x, y, r);
        }
        if self.g.present(self.hwnd, x, y, rows, self.alpha.pos.clamp(0.004, 1.0)).is_err() {
            self.dirty = true;
        }
        if !std::mem::replace(&mut self.shown, true) {
            unsafe { let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); }
        }
    }

    /// Places the window, and gives the mouse only the part with the island on it. A new
    /// region costs Windows some work, so while the island moves it covers the whole way.
    fn settle_window(&mut self, x: i32, y: i32, r: Rect) {
        let s = self.g.scale;
        let place = (x, y, self.g.px.0, self.g.px.1);
        if place != self.place {
            self.place = place;
            unsafe { let _ = SetWindowPos(self.hwnd, None, x, y, place.2, place.3, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW); }
        }
        let mut all = r;
        if !self.g.still {
            let (w, h) = (self.w.target * 1.08, self.h.target * 1.08);
            all = around(all, Rect::new((CANVAS_W - w) / 2.0, self.top.target, w, h));
        }
        if self.bubble.pos > 0.02 || self.bubble.target > 0.0 {
            all.w += all.h.min(44.0) + 20.0;
        }
        let side = if self.cfg.notch { 10.0 } else { 1.5 };
        let px = |v: f32| (v * s).round() as i32;
        let need = (px(all.x - side), px(all.y - 1.5), px(all.x + all.w + side), px(all.y + all.h + 1.5));
        let has = self.region;
        let holds = has.0 <= need.0 && has.1 <= need.1 && has.2 >= need.2 && has.3 >= need.3;
        if if self.g.still { has != need } else { !holds } {
            self.region = need;
            // Windows owns the region from here on.
            unsafe { SetWindowRgn(self.hwnd, Some(CreateRectRgn(need.0, need.1, need.2, need.3)), false); }
        }
    }

    fn menu(&mut self) {
        let c = &self.cfg;
        // Levels the island can show, to choose from.
        let chips: Vec<(String, String)> = self.st.pc.iter().chain(&self.st.devices.list).filter(|d| d.battery.is_some()).take(40).map(|d| (d.id.clone(), d.name.replace('&', "&&"))).collect();
        // Connected, but nobody can say how full they are.
        let silent: Vec<String> = self.st.devices.present().filter(|d| d.battery.is_none()).take(20).map(|d| d.name.replace('&', "&&")).collect();
        // Headsets whose settings can be changed.
        let sets: Vec<(String, String)> = self.st.devices.present().filter(|d| d.brand.is_some()).take(10).map(|d| (d.id.clone(), d.name.replace('&', "&&"))).collect();
        let picked = unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            let item = |m: HMENU, id: usize, s: &str, on: bool| {
                let _ = AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { MENU_ITEM_FLAGS(0) }, id, &HSTRING::from(s));
            };
            let line = |m: HMENU| { let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null()); };
            item(m, 1, "Mac-style notch", c.notch);
            item(m, 4, "OLED pixel shift", c.pixel_shift);
            item(m, 18, "Open on hover", c.hover);
            if let Ok(sub) = CreatePopupMenu() {
                item(sub, 16, "Time", c.time);
                item(sub, 15, "Date", c.date);
                item(sub, 17, "Weather", c.weather);
                item(sub, 71, "Batteries", c.island_batteries);
                let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, w!("Show on the island"));
            }
            if let Ok(sub) = CreatePopupMenu() {
                item(sub, 90, &c.place.as_ref().map_or("Choose a town…".to_string(), |p| format!("Town: {}…", p.name.replace('&', "&&"))), false);
                item(sub, 91, "Use this PC's location", c.place.is_none());
                line(sub);
                item(sub, 92, "Celsius", !self.fahrenheit());
                item(sub, 93, "Fahrenheit", self.fahrenheit());
                let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, w!("Weather"));
            }
            let sizes: Vec<_> = SIZES.iter().map(|p| (format!("{p}%"), c.scale_percent == *p)).collect();
            let pick = |s: &str, on: bool| (s.to_string(), on);
            let groups = [
                ("Theme", 40, vec![pick("Black", c.look == Look::Black), pick("White", c.look == Look::White), pick("Match Windows", c.look == Look::Windows)]),
                ("Colour", 50, vec![pick("From music and apps", c.dynamic_theme && !c.mono), pick("Windows accent", !c.dynamic_theme && !c.mono), pick("None", c.mono)]),
                ("Background", 60, vec![pick("Solid", c.true_black), pick("Glass", !c.true_black)]),
                ("When idle", 20, vec![pick("Stay bright", c.idle == IdleMode::Bright), pick("Dim", c.idle == IdleMode::Dim), pick("Hide", c.idle == IdleMode::Hide)]),
                ("Size", 30, sizes),
            ];
            for (name, base, items) in groups {
                let Ok(sub) = CreatePopupMenu() else { continue };
                for (i, (s, on)) in items.iter().enumerate() {
                    item(sub, base + i, s, *on);
                }
                let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, &HSTRING::from(name));
            }
            line(m);
            if let Ok(sub) = CreatePopupMenu() {
                item(sub, 70, "Read wireless devices", c.devices);
                item(sub, 72, "Tell me when devices connect", c.connect_alerts);
                item(sub, 73, "Warn when a battery is low", c.low_battery > 0);
                if !chips.is_empty() || !silent.is_empty() {
                    line(sub);
                    item(sub, 74, "Show every battery", c.hidden_devices.is_empty());
                    for (i, (id, name)) in chips.iter().enumerate() {
                        item(sub, 100 + i, name, !c.hidden_devices.contains(id));
                    }
                    for name in &silent {
                        let _ = AppendMenuW(sub, MF_STRING | MF_GRAYED, 0, &HSTRING::from(format!("{name} (no level)")));
                    }
                }
                let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, w!("Devices and batteries"));
            }
            item(m, 13, "Sound…", false);
            for (i, (_, name)) in sets.iter().enumerate() {
                item(m, 140 + i, &format!("{name}…"), false);
            }
            line(m);
            item(m, 14, "Glow on the media bar", c.glow);
            item(m, 5, "Notification sound", c.sound);
            item(m, 6, "Show volume changes", c.volume);
            item(m, 7, "Minimise in full screen", c.minimise_fullscreen);
            item(m, 8, "Start with Windows", shell::runs_at_startup());
            line(m);
            item(m, 9, "Turn off Windows pop-ups…", false);
            item(m, 10, "Send test notifications", false);
            item(m, 11, "Forget sorting habits", false);
            line(m);
            if let Ok(sub) = CreatePopupMenu() {
                item(sub, 80, "Install updates automatically", c.auto_update);
                match &self.update {
                    Some(UpdateNews::Ready(v)) => item(sub, 82, &format!("Restart to update to {v}"), false),
                    Some(UpdateNews::Out(v)) => item(sub, 83, &format!("Get version {v}…"), false),
                    _ => item(sub, 81, "Check now", false),
                }
                item(sub, 83, &format!("What's new (this is {})…", update::VERSION), false);
                let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, w!("Updates"));
            }
            item(m, 12, "Quit", false);
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            // Without this the menu does not close when clicking elsewhere.
            let before = GetForegroundWindow();
            let _ = SetForegroundWindow(self.hwnd);
            let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, self.hwnd, None);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(m);
            // Hand the keyboard back to whatever the user was working in.
            if !before.is_invalid() && GetForegroundWindow() == self.hwnd {
                let _ = SetForegroundWindow(before);
            }
            r.0
        };
        let c = &mut self.cfg;
        match picked {
            1 => c.notch ^= true,
            4 => { c.pixel_shift ^= true; self.shift = (0, 0) }
            5 => c.sound ^= true,
            6 => c.volume ^= true,
            7 => c.minimise_fullscreen ^= true,
            8 => shell::set_startup(!shell::runs_at_startup()),
            9 => shell::open("ms-settings:notifications".into()),
            10 => self.test_notifications(),
            11 => c.habits.clear(),
            12 => {
                let how = if c.auto_update { Leave::Install } else { Leave::Nothing };
                self.quit(how);
            }
            13 => {
                self.open(Page::Sound);
                return;
            }
            14 => c.glow ^= true,
            15 => c.date ^= true,
            16 => c.time ^= true,
            17 | 91 => {
                if picked == 17 { c.weather ^= true } else { (c.weather, c.place) = (true, None) }
                let want = weather::Cmd::Want(c.weather, c.place.clone());
                self.ask_weather(want);
                (self.st.weather, self.st.no_weather) = (None, None);
            }
            18 => c.hover ^= true,
            90 => {
                self.choose_place();
                self.save = true;
                return;
            }
            92 | 93 => c.fahrenheit = Some(picked == 93),
            70 => {
                c.devices ^= true;
                let on = c.devices;
                if let Some(t) = &self.devices {
                    let _ = t.send(devices::Cmd::Enable(on));
                }
                if !on {
                    self.st.devices = Default::default();
                }
            }
            80 => {
                c.auto_update ^= true;
                let on = c.auto_update;
                if let Some(t) = &self.updates {
                    let _ = t.send(update::Cmd::Auto(on));
                }
            }
            81 => {
                if let Some(t) = &self.updates {
                    let _ = t.send(update::Cmd::CheckNow);
                }
            }
            82 => self.quit(Leave::Restart),
            83 => shell::open(format!("{RELEASES}latest")),
            71 => c.island_batteries ^= true,
            72 => c.connect_alerts ^= true,
            74 => c.hidden_devices.clear(),
            73 => c.low_battery = if c.low_battery > 0 { 0 } else { 20 },
            n @ 100..=139 => {
                if let Some((id, _)) = chips.get(n as usize - 100) {
                    if !c.hidden_devices.remove(id) {
                        c.hidden_devices.insert(id.clone());
                    }
                }
            }
            n @ 140..=149 => {
                if let Some((id, _)) = sets.get(n as usize - 140) {
                    self.open_headset(id.clone());
                }
                return;
            }
            20 => c.idle = IdleMode::Bright,
            21 => c.idle = IdleMode::Dim,
            22 => c.idle = IdleMode::Hide,
            30..=33 => { c.scale_percent = SIZES[picked as usize - 30]; self.display() }
            40..=42 => c.look = [Look::Black, Look::White, Look::Windows][picked as usize - 40],
            50..=52 => (c.dynamic_theme, c.mono) = [(true, false), (false, false), (c.dynamic_theme, true)][picked as usize - 50],
            60 | 61 => c.true_black = picked == 60,
            _ => {}
        }
        self.save |= picked != 0;
        self.left_at = now();
        self.wake_up();
    }

    /// Local samples only; they never enter Notification Center.
    fn test_notifications(&mut self) {
        let mut list: Vec<Raw> = self.st.notices.iter().map(|n| n.raw.clone()).collect();
        list.retain(|r| r.id < SAMPLE_ID);
        self.st.dismiss(&(SAMPLE_ID..SAMPLE_ID + 8).collect::<Vec<_>>());
        self.st.sync(list.clone(), &self.cfg.habits, now());
        list.extend(samples());
        self.st.expanded = false;
        self.msg(Msg::Notices(list));
    }
}

const SAMPLE_ID: u32 = 0xF100_0000;

fn samples() -> Vec<Raw> {
    let t = unix();
    let s = |i: u32, app: &str, title: &str, body: &str, ago: i64| Raw {
        id: SAMPLE_ID + i, app_id: format!("sample.{app}"), app: app.into(), title: title.into(), body: body.into(), time: t - ago, icon: None,
    };
    vec![
        s(0, "Store", "Flash sale", "50% off everything until midnight", 40),
        s(1, "Teams", "Priya", "Can you check the server room camera when you get a minute? It dropped off again after the update.", 65),
        s(2, "Bank", "Security code", "Your code is 482913. It expires in 5 minutes.", 2),
        s(3, "Teams", "Leo", "Thanks, that fixed it", 400),
        s(4, "Clock", "Reminder", "Backup window starts in 10 minutes", 90),
        s(5, "Backup", "Backup finished", "214 files copied", 1500),
        s(6, "Mail", "Weekly report", "", 5000),
        s(7, "Teams", "Ana", "Lunch at 12?", 900),
    ]
}

fn sample_media() -> Media {
    let (w, h) = (96u32, 96u32);
    let bgra = (0..w * h).flat_map(|i| {
        let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        let sun = ((x - 0.62).powi(2) + (y - 0.38).powi(2)).sqrt() < 0.2;
        let c = if sun { [150.0, 214.0, 255.0] } else { [120.0 - 60.0 * y, 70.0 + 40.0 * y, 200.0 + 50.0 * y] };
        [c[0] as u8, c[1] as u8, c[2] as u8, 255]
    }).collect();
    Media {
        title: "Night Drive".into(), artist: "Sample Artist".into(), playing: true, can_prev: true, can_next: true, can_seek: true,
        position: 74.0, duration: 212.0, rate: 1.0, at: now(), art: Some(std::sync::Arc::new(crate::core::state::Image { w, h, bgra })),
    }
}

fn this_pc(b: Option<(u8, bool)>) -> Option<Device> {
    b.map(|(level, charging)| Device { id: "pc".into(), name: "This PC".into(), class: Class::Laptop, battery: Some(level), charging, link: Link::On, ..Default::default() })
}

fn sample_devices() -> Vec<Device> {
    let d = |id: &str, name: &str, class, battery, charging, link| Device { id: id.into(), name: name.into(), class, battery: Some(battery), charging, link, ..Default::default() };
    vec![
        d("a", "Arctis Nova 7", Class::Headset, 76, false, Link::On),
        d("b", "MX Master 3S", Class::Mouse, 14, false, Link::On),
        d("c", "Keychron K3", Class::Keyboard, 58, true, Link::On),
    ]
}

/// Earbuds with everything their page can show.
fn sample_buds() -> Device {
    let p = |l, c| Power::new(l, c);
    let parts = Powers { left: p(84, false), right: p(79, false), case: p(62, true), whole: None };
    Device { id: "e".into(), name: "Ear (2)".into(), class: Class::Earbuds, battery: Some(79), parts, link: Link::On, brand: Some(Brand::Nothing), charging: false }
}

fn sample_weather() -> Weather {
    // 31 December 2026, 6:00 in the morning.
    let t = 1_798_696_800;
    let codes = [2u8, 3, 61, 63, 80, 0];
    Weather {
        place: "Sydney".into(), temp: 23.4, feels: 24.6, humidity: 64, wind: 17.0, code: 2, day: true, offset: 0,
        hours: (0..19).map(|i| Hour { time: t + 3600 * i, temp: 23.0 + (i as f32 * 0.4).sin() * 5.0, code: codes[(i / 3) as usize % 6], day: !(14..=18).contains(&i), wet: Some((i * 5) as u8) }).collect(),
        days: [(2u8, 19.0, 27.0), (61, 18.0, 23.0), (95, 17.0, 22.0), (3, 18.0, 25.0), (0, 20.0, 31.0), (45, 19.0, 26.0)].iter().enumerate().map(|(i, d)| Day { time: t + 86_400 * i as i64, code: d.0, low: d.1, high: d.2 }).collect(),
    }
}

fn sample_headset() -> State {
    let o = |topic, names: &[&'static str], now| Choice { topic, options: names.iter().enumerate().map(|(i, n)| (i as u8, (*n).into())).collect(), now };
    State {
        power: sample_buds().parts,
        choices: vec![
            o(Topic::Noise, &["Noise cancelling", "Transparency", "Off"], Some(0)),
            o(Topic::Strength, &["High", "Mid", "Low", "Adaptive"], Some(3)),
            o(Topic::Sound, &["Balanced", "More bass", "More treble", "Voice", "Custom"], Some(1)),
        ],
        switches: vec![(Switch::Wear, true), (Switch::LowDelay, false)],
    }
}

fn sample_audio() -> Audio {
    use crate::core::audio::{AppSound, Endpoint};
    let e = |id: &str, name: &str, kind, default| Endpoint { id: id.into(), name: name.into(), kind, default };
    let l = |at, muted| Level { at, muted };
    Audio {
        outputs: vec![e("1", "Speakers", Class::Speaker, false), e("2", "Arctis Nova 7", Class::Headset, true), e("3", "DELL U2723QE", Class::Display, false)],
        inputs: vec![e("4", "Arctis Nova 7", Class::Headset, true), e("5", "Webcam", Class::Other, false)],
        out: Some(l(0.62, false)),
        mic: Some(l(0.8, true)),
        apps: vec![
            AppSound { pid: 1, name: "Spotify".into(), level: l(0.7, false) },
            AppSound { pid: 2, name: "Microsoft Edge".into(), level: l(1.0, false) },
            AppSound { pid: 0, name: "System sounds".into(), level: l(0.35, false) },
        ],
    }
}

/// `direct` windows have no picture of their own: the graphics card provides it.
fn window(name: PCWSTR, direct: bool) -> Result<HWND> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let c = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassExW(&c);
        TASKBAR.with(|t| *t.borrow_mut() = RegisterWindowMessageW(w!("TaskbarCreated")));
        let kind = if direct { WS_EX_NOREDIRECTIONBITMAP } else { WS_EX_LAYERED };
        CreateWindowExW(kind | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name, w!("FlowIsland"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)
    }
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        return snapshot(args.get(i + 1).map_or(".", |s| s.as_str()));
    }
    if args.iter().any(|a| a == "--report") {
        return report();
    }
    if let Some(i) = args.iter().position(|a| a == "--check") {
        // Asked by the version before this one: does this start, and is it the right one?
        std::process::exit((args.get(i + 1).map(String::as_str) != Some(update::VERSION)) as i32);
    }
    // One copy at a time.
    let lock = unsafe { CreateMutexW(None, false, w!("FlowIsland.single"))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Ok(());
    }
    let demo = args.iter().any(|a| a == "--demo");
    let path = shell::data_dir().join("settings.json");
    let cfg = Config::load(&path);
    let scale = primary().2 * cfg.scale_percent as f32 / 100.0;
    let mut g = Gfx::new(CANVAS_W, CANVAS_H, scale, !args.iter().any(|a| a == "--memory"))?;
    let mut hwnd = window(w!("FlowIslandWindow"), g.direct())?;
    if let Err(e) = g.attach(hwnd) {
        shell::log(&format!("drawing through memory: {e}"));
        unsafe { let _ = DestroyWindow(hwnd); }
        g = Gfx::new(CANVAS_W, CANVAS_H, scale, false)?;
        hwnd = window(w!("FlowIslandWindow"), false)?;
    }
    let (tx, rx) = channel();
    let mut app = App::new(hwnd, g, rx, cfg, path, demo)?;
    let ui = Ui { tx, hwnd: hwnd.0 as isize };
    if demo {
        app.st.sync(vec![], &app.cfg.habits, now());
        app.st.set_media(Some(sample_media()), now());
        app.st.audio = sample_audio();
        app.device_news(sample_devices().into_iter().take(2).chain([sample_buds()]).collect(), now());
        app.st.weather = Some(sample_weather());
        if !args.iter().any(|a| a == "--calm") {
            app.test_notifications();
        }
    } else {
        app.notify = Some(notify::start(ui.clone()));
        app.media = Some(media::start(ui.clone()));
        let (sound, peak) = audio::start(ui.clone());
        (app.audio, app.peak) = (Some(sound), peak);
        app.devices = Some(devices::start(ui.clone(), app.cfg.devices));
        app.weather = Some(weather::start(ui.clone(), app.cfg.weather, app.cfg.place.clone()));
        let from = args.iter().position(|a| a == "--update-from").and_then(|i| args.get(i + 1).cloned());
        app.headset = Some(headset::start(ui.clone()));
        app.updates = Some(update::start(ui.clone(), app.cfg.auto_update, app.cfg.failed_update.clone(), from));
        if args.iter().any(|a| a == "--updated") {
            app.st.show_hud(Hud::Update(UpdateNews::Updated(update::VERSION.into())), now());
        }
    }
    shell::tray(hwnd, WM_TRAY, true);
    let end = args.iter().position(|a| a == "--seconds").and_then(|i| args.get(i + 1)?.parse::<f64>().ok());
    let r = main_loop(&mut app, end);
    shell::tray(hwnd, WM_TRAY, false);
    if app.save {
        let _ = app.cfg.save(&app.path);
    }
    if let (true, Some(UpdateNews::Ready(v))) = (app.leave != Leave::Nothing, app.update.clone()) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = CloseHandle(lock); // Lets the next copy start.
        }
        finish_update(&mut app, &v);
    }
    r
}

fn finish_update(app: &mut App, v: &str) {
    let changed = update::swap();
    match &changed {
        Ok(()) => shell::log(&format!("update: {} replaced by {v}", update::VERSION)),
        Err(e) => shell::log(&format!("update: could not replace the program: {e}")),
    }
    let restart = app.leave == Leave::Restart;
    if changed.is_ok() && (!restart || update::restart(true)) {
        return;
    }
    // Carry on with this version and leave that one alone.
    shell::log(&format!("update: staying on {}", update::VERSION));
    app.cfg.failed_update = v.into();
    let _ = app.cfg.save(&app.path);
    if restart {
        update::restart(false);
    }
}

fn main_loop(app: &mut App, end: Option<f64>) -> Result<()> {
    let mut m = MSG::default();
    let mut moving = true;
    app.pace.start(now());
    let (mut frames, mut work) = (0u64, 0.0);
    // How evenly motion was shown, for the log.
    let (mut steady, mut late, mut since) = (0u64, 0u64, None);
    loop {
        if !moving && !app.dirty {
            if app.bars_on {
                // Follows the music at about 60 pictures a second.
                unsafe { MsgWaitForMultipleObjectsEx(None, 15, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
                app.dirty = true;
            } else {
                // Sleeps here, using no processor time, until something happens.
                if !unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
                    return Ok(());
                }
                unsafe { DispatchMessageW(&m) };
                app.pace.start(now());
            }
            since = None;
        }
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            if m.message == WM_QUIT {
                return Ok(());
            }
            unsafe { DispatchMessageW(&m) };
        }
        while let Some(e) = EVENTS.with(|q| q.borrow_mut().pop_front()) {
            app.on(e);
        }
        if end.is_some_and(|e| now() > e) {
            shell::log(&format!(
                "ran {:.0}s, {frames} frames, {:.2} ms each, {} at {:.0} Hz, {late} of {steady} moving frames late",
                now(), work * 1000.0 / frames.max(1) as f64, if app.g.direct() { "direct" } else { "through memory" }, app.hz
            ));
            return Ok(());
        }
        if !moving && !app.dirty {
            continue;
        }
        app.dirty = false;
        let t = now();
        let dt = app.pace.step(t);
        if let Some(before) = since.replace(t) {
            steady += 1;
            late += (t - before > 1.5 / app.hz.max(20.0)) as u64;
        }
        moving = app.step(dt);
        app.g.still = !moving;
        app.draw();
        frames += 1;
        work += now() - t;
        if moving {
            // One picture per refresh, whatever the monitor's rate.
            let before = now();
            if !(app.shown && app.g.wait()) && unsafe { DwmFlush() }.is_err() || now() - before < 0.0002 && now() - t < 0.001 {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
    }
}

/// Writes what the app can see to `report.txt` beside the settings, for bug reports.
fn report() -> Result<()> {
    let (tx, rx) = channel();
    let (sound, _) = audio::start(Ui { tx, hwnd: 0 });
    let cfg = Config::load(&shell::data_dir().join("settings.json"));
    let mut s = format!(
        "FlowIsland {}\nThis PC's battery {:?}\nOn the island {}, read wireless devices {}, left off {}\n{}",
        env!("CARGO_PKG_VERSION"), system::battery(), cfg.island_batteries, cfg.devices, cfg.hidden_devices.len(), devices::report()
    );
    let _ = sound.send(audio::Cmd::Watch(true));
    // The first answer comes before the request for app levels, the second after it.
    for _ in 0..2 {
        while let Ok(m) = rx.recv_timeout(std::time::Duration::from_secs(5)) {
            if let Msg::Audio(a) = m {
                if !a.outputs.is_empty() || !a.inputs.is_empty() {
                    s += &format!("Sound\n  out {:?} {:?}\n  in {:?} {:?}\n  {} apps\n", a.out, a.outputs.iter().map(|e| (&e.name, e.default)).collect::<Vec<_>>(), a.mic, a.inputs.iter().map(|e| (&e.name, e.default)).collect::<Vec<_>>(), a.apps.len());
                }
                break;
            }
        }
    }
    s += &format!("Updates\n  {}\n", update::probe());
    if cfg.weather {
        s += &format!("Weather service {}\n", weather::check());
    }
    let p = shell::data_dir().join("report.txt");
    let _ = std::fs::create_dir_all(shell::data_dir());
    if let Err(e) = std::fs::write(&p, s) {
        shell::log(&format!("could not write the report: {e}"));
    }
    Ok(())
}

/// Development aid: writes each state as raw BGRA so the design can be reviewed.
fn snapshot(dir: &str) -> Result<()> {
    let hwnd = window(w!("FlowIslandSnapshot"), false)?;
    let (_tx, rx) = channel();
    let mut app = App::new(hwnd, Gfx::new(CANVAS_W, CANVAS_H, 2.0, false)?, rx, Config::default(), PathBuf::new(), true)?;
    app.cfg.island_batteries = false;
    app.animate = true;
    app.clock = "6:19".into();
    app.date = "Thu 31 Dec".into();
    app.battery = Some((82, false));
    app.st.sync(vec![], &app.cfg.habits, now());
    let shot = |app: &mut App, name: &str| {
        for _ in 0..400 {
            app.active_at = now();
            app.left_at = now();
            app.step(1.0 / 60.0);
        }
        app.draw();
        let _ = std::fs::write(format!("{dir}/{name}-{}x{}.bgra", app.g.px.0, app.g.px.1), app.g.pixels());
    };
    let p = SAMPLE_ID;
    // Kinds of device, all on one island.
    let kinds = [(Class::Mouse, "Mouse"), (Class::Keyboard, "Keyboard"), (Class::Headset, "Headphones"), (Class::Earbuds, "Earbuds"), (Class::Speaker, "Speaker"), (Class::Controller, "Controller"), (Class::Phone, "Phone"), (Class::Watch, "Watch"), (Class::Pen, "Pen"), (Class::Laptop, "PC"), (Class::Display, "Display"), (Class::Other, "Other")];
    app.cfg.island_batteries = true;
    for (i, k) in kinds.chunks(4).enumerate() {
        app.st.devices = Default::default();
        app.st.devices.sync(k.iter().enumerate().map(|(n, k)| Device { id: k.1.into(), name: k.1.into(), class: k.0, battery: Some(92 - 27 * n as u8), charging: n == 1, link: Link::On, ..Default::default() }).collect(), 20);
        shot(&mut app, &format!("{}-icons", 34 + i));
    }
    app.st.devices = Default::default();
    app.cfg.island_batteries = false;
    shot(&mut app, "01-idle");
    app.cfg.notch = true;
    shot(&mut app, "02-notch-idle");
    app.cfg.notch = false;
    app.st.welcome = true;
    shot(&mut app, "03-welcome");
    app.st.welcome = false;
    app.st.sync(samples(), &app.cfg.habits, now());
    shot(&mut app, "04-peek-code");
    app.st.dismiss(&[p + 2, p + 4]);
    shot(&mut app, "05-peek-message");
    app.cfg.notch = true;
    app.pointer = Some((330.0, 60.0));
    shot(&mut app, "06-peek-notch-hover");
    app.cfg.notch = false;
    app.pointer = None;
    app.st.end_peek();
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    app.st.sync(vec![], &app.cfg.habits, now());
    app.st.set_media(Some(sample_media()), now());
    shot(&mut app, "07-music");
    app.st.timer_len = 1500.0;
    app.st.timer_end = Some(now() + 1000.0);
    shot(&mut app, "08-music-timer");
    app.cfg.notch = true;
    shot(&mut app, "09-music-timer-notch");
    app.cfg.notch = false;
    app.st.media = None;
    shot(&mut app, "10-timer");
    app.st.show_hud(Hud::Volume { level: 0.62, muted: false }, now() + 60.0);
    app.st.audio.out = Some(Level { at: 0.62, muted: false });
    shot(&mut app, "11-volume");
    app.st.audio.out = None;
    app.st.show_hud(Hud::Power { percent: 64, charging: true }, now() + 60.0);
    shot(&mut app, "12-power");
    app.st.set_media(Some(sample_media()), now());
    app.st.expanded = true;
    app.st.sync(samples(), &app.cfg.habits, now());
    app.pointer = Some((200.0, 330.0));
    shot(&mut app, "13-expanded");
    app.cfg.notch = true;
    app.cfg.true_black = false;
    app.pointer = Some((220.0, 138.0));
    app.st.timer_end = None;
    app.st.open_group = Some("sample.Teams".into());
    shot(&mut app, "14-expanded-notch-glass");
    app.st.media = None;
    app.pointer = None;
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    shot(&mut app, "15-expanded-empty");
    // Wireless devices and sound.
    app.cfg.notch = false;
    app.cfg.true_black = true;
    app.st.expanded = false;
    app.st.audio = sample_audio();
    app.st.devices.sync(sample_devices(), 20);
    let d = sample_devices();
    app.st.show_hud(Hud::Device(DeviceNews::Connected, d[0].clone()), now() + 60.0);
    shot(&mut app, "22-device-connected");
    app.st.show_hud(Hud::Device(DeviceNews::Low, d[1].clone()), now() + 60.0);
    shot(&mut app, "23-device-low");
    app.st.tick(now() + 100.0, false);
    app.st.show_hud(Hud::Output("Arctis Nova 7".into()), now() + 60.0);
    shot(&mut app, "24-output");
    app.st.tick(now() + 100.0, false);
    app.st.show_hud(Hud::Update(UpdateNews::Updated("1.0.1".into())), now() + 60.0);
    shot(&mut app, "32-updated");
    app.st.show_hud(Hud::Update(UpdateNews::Ready("1.0.1".into())), now() + 60.0);
    shot(&mut app, "33-update-ready");
    app.st.tick(now() + 100.0, false);
    app.cfg.island_batteries = true;
    shot(&mut app, "25-always-idle");
    app.cfg.notch = true;
    shot(&mut app, "40-notch-batteries");
    let others = std::mem::take(&mut app.st.devices);
    shot(&mut app, "41-notch-laptop-only");
    app.st.devices = others;
    app.cfg.notch = false;
    shot(&mut app, "25-always-idle");
    // Part way through opening, with the last picture still fading.
    app.st.expanded = true;
    (0..4).for_each(|_| { app.step(1.0 / 60.0); });
    app.draw();
    let _ = std::fs::write(format!("{dir}/39-opening-{}x{}.bgra", app.g.px.0, app.g.px.1), app.g.pixels());
    app.st.expanded = false;
    app.pointer = Some((230.0, 60.0));
    app.st.show_volume(now() + 60.0);
    app.metering = true;
    app.beat = 0.5;
    shot(&mut app, "37-volume-card");
    app.cfg.look = Look::White;
    shot(&mut app, "38-white-volume-card");
    app.cfg.look = Look::Black;
    app.st.close_volume();
    app.pointer = None;
    app.st.set_media(Some(sample_media()), now());
    shot(&mut app, "26-always-music");
    app.st.expanded = true;
    shot(&mut app, "27-panel");
    app.st.sync(vec![], &app.cfg.habits, now());
    app.st.sync(samples(), &app.cfg.habits, now());
    app.cfg.true_black = false;
    app.pointer = Some((230.0, 141.0));
    shot(&mut app, "28-panel-full-glass");
    app.cfg.true_black = true;
    app.st.page = Page::Sound;
    app.pointer = Some((150.0, 130.0));
    shot(&mut app, "29-sound");
    app.cfg.look = Look::White;
    shot(&mut app, "30-white-sound");
    app.st.devices.sync(sample_devices().into_iter().take(2).chain([sample_buds()]).collect(), 20);
    app.pointer = None;
    app.st.page = Page::Headset;
    app.st.headset = Some(("e".into(), Status::Ready(sample_headset())));
    shot(&mut app, "43-white-headset");
    app.cfg.look = Look::Black;
    app.pointer = Some((150.0, 200.0));
    shot(&mut app, "42-headset");
    app.st.headset = Some(("e".into(), Status::Failed));
    shot(&mut app, "44-headset-busy");
    app.st.page = Page::Home;
    app.pointer = Some((390.0, 270.0));
    shot(&mut app, "45-panel-headset");
    app.st.page = Page::Devices;
    app.pointer = Some((390.0, 80.0));
    shot(&mut app, "46-devices");
    app.st.weather = Some(sample_weather());
    app.fahrenheit = false;
    app.go(Page::Weather);
    app.pointer = None;
    shot(&mut app, "47-weather");
    app.go(Page::Calendar);
    shot(&mut app, "48-calendar");
    app.go(Page::Home);
    shot(&mut app, "49-panel-weather");
    app.st.expanded = false;
    app.st.media = None;
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    app.pointer = Some((270.0, 20.0));
    shot(&mut app, "50-idle-everything");
    app.st.devices = Default::default();
    app.st.pc = None;
    app.pointer = None;
    app.cfg.notch = true;
    for (i, (code, day)) in [(0, false), (2, false), (45, true), (53, true), (63, true), (73, true), (95, true), (0, true)].into_iter().enumerate() {
        if let Some(w) = &mut app.st.weather { (w.code, w.day) = (code, day) }
        shot(&mut app, &format!("{}-sky", 51 + i));
    }
    app.cfg.notch = false;
    app.st.weather = None;
    app.st.no_weather = Some("Windows isn't sharing where this PC is. Choose a town to see its weather.");
    app.st.expanded = true;
    app.go(Page::Weather);
    shot(&mut app, "59-no-weather");
    app.st.set_media(Some(sample_media()), now());
    app.st.sync(vec![], &app.cfg.habits, now());
    app.st.sync(samples(), &app.cfg.habits, now());
    app.st.devices.sync(sample_devices(), 20);
    app.cfg.look = Look::White;
    app.st.page = Page::Home;
    app.pointer = None;
    shot(&mut app, "31-white-panel");
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    app.st.sync(vec![], &app.cfg.habits, now());
    app.st.media = None;
    app.st.audio = Audio::default();
    app.st.devices = Default::default();
    app.cfg.island_batteries = false;
    // The same states in the white theme.
    app.cfg.look = Look::White;
    app.cfg.notch = false;
    app.cfg.true_black = true;
    app.st.expanded = false;
    app.st.show_hud(Hud::Copied, now() - 10.0);
    shot(&mut app, "16-white-idle");
    app.st.set_media(Some(sample_media()), now());
    app.st.timer_len = 1500.0;
    app.st.timer_end = Some(now() + 1000.0);
    shot(&mut app, "17-white-music-timer");
    app.cfg.notch = true;
    shot(&mut app, "18-white-notch");
    app.cfg.notch = false;
    app.st.sync(vec![], &app.cfg.habits, now());
    app.st.sync(samples(), &app.cfg.habits, now());
    shot(&mut app, "19-white-peek");
    app.st.expanded = true;
    app.pointer = Some((200.0, 330.0));
    shot(&mut app, "20-white-expanded");
    app.cfg.look = Look::Black;
    app.cfg.mono = true;
    shot(&mut app, "21-black-no-colour");
    Ok(())
}
