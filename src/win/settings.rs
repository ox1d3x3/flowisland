//! The settings window: an ordinary window, drawn like the island and in its colours.
use super::app::Display;
use super::gfx::{Align, Font, Gfx, Rect};
use super::shell::Startup;
use super::view::{self, View};
use super::{now, pages, unix};
use crate::core::config::{Config, Dial, IdleMode, Look, Motion, Source, MAX_MIXES};
use crate::core::device::{Class, Device, Link};
use crate::core::audio::{Profile, KINDS, MAX_PROFILES};
use crate::core::items::{Item, Set, Thing, When};
use crate::core::games::Gaming;
use crate::core::lyrics::Show;
use crate::core::search::{Engine, Spot};
use crate::core::keys::{Combo, Hotkey};
use crate::core::rules::{clock, Rule, MAX_PEOPLE};
use crate::core::spring::Spring;
use crate::core::state::{Island, Mode};
use crate::core::theme::{Hex, Mix, Palette, Rgb, THEMES};
use crate::core::update::UpdateNews;
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::{w, Result, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 880.0;
const H: f32 = 644.0;
const SIDE: f32 = 200.0;
/// Left edge and width of what is beside the list of pages.
const X: f32 = SIDE + 26.0;
const WIDE: f32 = W - X - 26.0;
const TOP: f32 = 62.0;
const PREVIEW_H: f32 = 150.0;
const CLOSED_H: f32 = 112.0;
/// One line of the list of things.
const LINE: f32 = 54.0;
const TILE: (f32, f32) = (148.0, 92.0);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tab {
    General,
    Themes,
    Island,
    Behaviour,
    Alerts,
    Calendar,
    Apps,
    Quiet,
    Sound,
    Keys,
    Devices,
    Advanced,
    About,
}

/// Each page, and the heading above it where a new group begins.
const TABS: [(Tab, &str, &str); 13] = [
    (Tab::General, "General", ""),
    (Tab::Themes, "Themes", "Look and feel"),
    (Tab::Island, "Island", ""),
    (Tab::Behaviour, "Behaviour", ""),
    (Tab::Alerts, "Alerts", "Notifications"),
    (Tab::Calendar, "Calendar", ""),
    (Tab::Apps, "Apps", ""),
    (Tab::Quiet, "Quiet hours", ""),
    (Tab::Sound, "Sound", "Devices"),
    (Tab::Devices, "Batteries", ""),
    (Tab::Keys, "Search and keys", ""),
    (Tab::Advanced, "Advanced", "FlowIsland"),
    (Tab::About, "Updates", ""),
];
const TAB_H: f32 = 34.0;
const HEAD_H: f32 = 23.0;

/// Where this page is in the list, from the top of the window.
fn tab_y(t: Tab) -> f32 {
    let at = TABS.iter().position(|x| x.0 == t).unwrap_or(0);
    TOP - 4.0 + at as f32 * TAB_H + TABS[..=at].iter().filter(|x| !x.2.is_empty()).count() as f32 * HEAD_H
}

/// Settings that are on or off.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Flag {
    Hover,
    Fullscreen,
    GameQuiet,
    Startup,
    PixelShift,
    Glow,
    Sound,
    Volume,
    Devices,
    Connect,
    History,
    Sensors,
    Downloads,
    Progress,
    Shelf,
    Clips,
    Screens,
    LightAll,
    AutoUpdate,
    Detailed,
    Greet,
    Meetings,
    QuietNow,
    Schedule,
    QuietCalls,
    QuietCodes,
    QuietAlarms,
    Keys,
    Search,
}

/// The three colours of a combination.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    Back,
    Accent,
    Second,
}

impl Part {
    pub fn of(self, m: &mut Mix) -> &mut Hex {
        match self {
            Part::Back => &mut m.back,
            Part::Accent => &mut m.accent,
            Part::Second => &mut m.second,
        }
    }
}

/// What a click asks for.
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    // Handled here.
    Tab(Tab),
    Part(Part),
    Type,
    Square(Rect),
    Hue(Rect),
    Slide(Dial, Rect),
    /// Takes hold of a thing in the list, to put it somewhere else.
    Grab(Thing),
    /// The next keys pressed become this shortcut.
    Record(Hotkey),
    // Handled by the app.
    Flag(Flag),
    Turn(Dial, u32),
    Notch(bool),
    Look(Look),
    Theme(Mix),
    Colour(Part, Hex),
    Source(Source),
    Solid(bool),
    Idle(IdleMode),
    Gaming(Gaming),
    Motion(Motion),
    /// When this shows on the closed island, and where in the row.
    When(Thing, When),
    Move(Thing, usize),
    Items(Set),
    Music(When),
    Lyrics(Show),
    Engine(Engine),
    Spot(Spot),
    Fahrenheit(bool),
    Display(String),
    Device(String),
    /// What a sound device is, by name.
    Kind(String, Class),
    /// App id, its name and what it may do.
    Rule(String, String, Rule),
    Day(usize),
    AddPerson,
    AddCalendar,
    DropCalendar(usize),
    /// Asks what to call the user.
    Name,
    /// Shows the greeting now.
    Greet,
    DropPerson(usize),
    Combo(Hotkey, Option<Combo>),
    SaveProfile,
    UseProfile(usize),
    RenameProfile(usize),
    DropProfile(usize),
    Surprise,
    Keep,
    Drop(usize),
    Copy,
    Paste,
    Place,
    Here,
    Popups,
    /// Turns Windows' own pop-ups off, or puts back what was there.
    SetUp(bool),
    Access,
    Samples,
    Forget,
    ForgetBatteries,
    Reset,
    Check,
    /// Write a report that can be sent.
    Report,
    Folder,
    Update,
    /// Puts FlowIsland among the installed apps: where it is, in Program Files, or after asking.
    Install(Option<bool>),
    /// Back from that question.
    Never,
    Show,
    Remove,
    Link(&'static str),
    Close,
}

pub enum Ev {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    LostCapture,
    Wheel(f32),
    /// A key, and which of Ctrl, Alt, Shift and Win are held.
    Key(VIRTUAL_KEY, [bool; 4]),
    Char(char),
    Paint,
    /// New scaling, and where Windows wants the window.
    Dpi(RECT),
    Close,
}

thread_local! {
    /// Where the window is held while it is moved, from its corner.
    static HELD: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    /// The button in the title bar that is pressed.
    static BUTTON: Cell<u32> = const { Cell::new(0) };
}

/// A shortcut is being typed, so keys with Alt are not for the window's menu.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// The letter that comes with a recorded Alt + Space would open the window's own menu.
static HUSH: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    let e = match m {
        // Windows would keep this thread to itself while a finger is on the title bar, and the
        // island would stand still. So moving and closing are done here.
        WM_NCLBUTTONDOWN if [HTCAPTION, HTCLOSE, HTMINBUTTON].contains(&(wp.0 as u32)) => {
            BUTTON.set(wp.0 as u32);
            let (mut p, mut r) = (POINT::default(), RECT::default());
            if wp.0 as u32 == HTCAPTION && GetCursorPos(&mut p).and_then(|_| GetWindowRect(h, &mut r)).is_ok() {
                HELD.set(Some((p.x - r.left, p.y - r.top)));
                SetCapture(h);
            }
            return LRESULT(0);
        }
        WM_NCLBUTTONUP if BUTTON.replace(0) == wp.0 as u32 => match wp.0 as u32 {
            HTCLOSE => Ev::Close,
            HTMINBUTTON => {
                let _ = ShowWindow(h, SW_MINIMIZE);
                return LRESULT(0);
            }
            _ => return LRESULT(0),
        },
        WM_MOUSEMOVE if HELD.get().is_some() => {
            let mut p = POINT::default();
            if let (Some((x, y)), Ok(())) = (HELD.get(), GetCursorPos(&mut p)) {
                let _ = SetWindowPos(h, None, p.x - x, p.y - y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP if HELD.take().is_some() => {
            let _ = ReleaseCapture();
            return LRESULT(0);
        }
        WM_MOUSEMOVE => Ev::Move(xy().0, xy().1),
        WM_MOUSELEAVE => Ev::Leave,
        // Here and not once the event is looked at, so that every press lets go of the mouse again.
        WM_LBUTTONDOWN => {
            SetCapture(h);
            Ev::Down(xy().0, xy().1)
        }
        WM_LBUTTONUP => {
            super::app::push(super::app::Ev::Panel(Ev::Up(xy().0, xy().1)));
            let _ = ReleaseCapture();
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            HELD.set(None);
            Ev::LostCapture
        }
        WM_MOUSEWHEEL => Ev::Wheel((wp.0 >> 16 & 0xffff) as i16 as f32 / 120.0),
        WM_SYSCHAR if HUSH.swap(false, Relaxed) || wp.0 != 32 => return LRESULT(0),
        _ if m == WM_KEYDOWN || m == WM_SYSKEYDOWN && RECORDING.load(Relaxed) => {
            HUSH.store(m == WM_SYSKEYDOWN, Relaxed);
            let held = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
            Ev::Key(VIRTUAL_KEY(wp.0 as u16), [held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT), held(VK_LWIN) || held(VK_RWIN)])
        }
        WM_CHAR => Ev::Char(char::from_u32(wp.0 as u32).unwrap_or('\0')),
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            Ev::Paint
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_DPICHANGED => Ev::Dpi(*(lp.0 as *const RECT)),
        WM_CLOSE => Ev::Close,
        _ => return DefWindowProcW(h, m, wp, lp),
    };
    super::app::push(super::app::Ev::Panel(e));
    LRESULT(0)
}

/// Everything the window shows that is not its own.
pub struct Info<'a> {
    pub cfg: &'a Config,
    pub st: &'a Island,
    pub back: Rgb,
    pub accent: Rgb,
    pub second: Rgb,
    pub tone: f32,
    pub system_accent: Rgb,
    pub windows_light: bool,
    pub clock: &'a str,
    pub date: &'a str,
    pub fahrenheit: bool,
    pub animate: bool,
    pub update: Option<&'a UpdateNews>,
    pub check: Check,
    pub coming: Option<&'a (String, Option<f32>)>,
    /// Windows' Do not disturb, where it is known.
    pub quiet: Option<&'a str>,
    /// Shortcuts another app has.
    pub taken: &'a BTreeSet<Hotkey>,
}

/// How looking for a new version goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Not asked for, or there is one.
    Not,
    Looking,
    Latest,
    Failed,
}

/// One line on a card.
struct Row {
    title: String,
    about: String,
    ctl: Ctl,
    /// Dimmed and left alone when another setting makes it pointless.
    on: bool,
}

enum Ctl {
    Switch(bool, Do),
    Dial(Dial),
    /// One of several.
    Pick(Vec<(String, bool, Do)>),
    Buttons(Vec<(String, Do)>),
    /// How far something is.
    Bar(f32),
    Nothing,
}

fn folder() -> Option<String> {
    super::install::here().map(|d| d.to_string_lossy().into_owned())
}
fn row(title: impl Into<String>, about: impl Into<String>, ctl: Ctl) -> Row {
    Row { title: title.into(), about: about.into(), ctl, on: true }
}
fn pick<T: PartialEq + Clone>(now: &T, all: &[(&str, T)], f: impl Fn(T) -> Do) -> Ctl {
    Ctl::Pick(all.iter().map(|(s, v)| (s.to_string(), v == now, f(v.clone()))).collect())
}

/// What stays between pictures, apart from the canvas.
struct State {
    tab: Tab,
    scroll: Spring,
    /// Height of the page last drawn, and of the part that is visible.
    full: (f32, f32),
    enter: Spring,
    hits: Vec<(Rect, Do)>,
    pointer: Option<(f32, f32)>,
    press: Option<Do>,
    /// Switches on their way.
    moving: HashMap<Flag, Spring>,
    /// Where each thing of the island is in its list, on the way to its place.
    lines: HashMap<Thing, Spring>,
    /// Top of that list on the page last drawn, and its order.
    list: (f32, Vec<Thing>),
    /// Marker beside the chosen page.
    mark: Spring,
    part: Part,
    hsv: [f32; 3],
    /// Digits typed so far, while the colour field has the keyboard.
    typed: Option<String>,
    recording: Option<Hotkey>,
    note: String,
    /// The next click on Reset means it.
    armed: bool,
    startup: Startup,
    /// Folder of the installed program, if this is that one.
    installed: Option<String>,
    installing: bool,
    /// Folder that the question where to install is about. It stays while the question fades.
    place: String,
    asking: Spring,
    /// How far our own new version is, which follows the truth softly.
    far: Spring,
    displays: Vec<Display>,
    /// Sample music and sound for the preview.
    demo: Island,
}

pub struct Panel {
    pub hwnd: HWND,
    g: Gfx,
    s: State,
    caption: u32,
    dirty: bool,
    moving: bool,
}

/// Background of our other windows: a little off the island's own, so that they can be told apart.
pub fn base(back: Rgb, tone: f32) -> Rgb {
    if tone > 0.5 { back.mix(Rgb(0.42, 0.44, 0.52), 0.09) } else { back.mix(Rgb(0.62, 0.64, 0.72), 0.075) }
}

fn style() -> WINDOW_STYLE {
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
}

/// Logical size times this fits on the display, however small it is.
fn fitting(dpi: f32, work: RECT) -> f32 {
    let (w, h) = ((work.right - work.left) as f32, (work.bottom - work.top) as f32);
    dpi.min((w - 20.0) / W).min((h - 34.0 * dpi - 10.0) / H).max(0.6)
}

fn frame_for(px: (i32, i32), dpi: f32) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: px.0, bottom: px.1 };
    unsafe { let _ = AdjustWindowRectExForDpi(&mut r, style(), false, WINDOW_EX_STYLE(0), (dpi * 96.0) as u32); }
    r
}

fn work_area(m: HMONITOR) -> RECT {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { let _ = GetMonitorInfoW(m, &mut mi); }
    mi.rcWork
}

impl Panel {
    pub fn open(monitor: HMONITOR, dpi: f32, direct: bool, demo: Island, startup: Startup, displays: Vec<Display>) -> Result<Self> {
        let work = work_area(monitor);
        let mut g = Gfx::new(W, H, fitting(dpi, work), direct)?;
        let make = |direct: bool, px: (i32, i32)| unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("FlowIslandSettings");
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: inst,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: LoadIconW(Some(inst), windows::core::PCWSTR(1 as _)).unwrap_or_default(),
                lpszClassName: name,
                ..Default::default()
            });
            let r = frame_for(px, dpi);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let (x, y) = ((work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2);
            let kind = if direct { WS_EX_NOREDIRECTIONBITMAP } else { WINDOW_EX_STYLE(0) };
            CreateWindowExW(kind, name, w!("FlowIsland settings"), style(), x, y, w, h, None, None, Some(inst), None)
        };
        let mut hwnd = make(g.direct(), g.px)?;
        if g.attach(hwnd).is_err() {
            unsafe { let _ = DestroyWindow(hwnd); }
            g = Gfx::new(W, H, g.scale, false)?;
            hwnd = make(false, g.px)?;
        }
        Ok(Self::with(hwnd, g, demo, startup, displays))
    }

    fn with(hwnd: HWND, g: Gfx, demo: Island, startup: Startup, displays: Vec<Display>) -> Self {
        let s = State {
            tab: Tab::General, scroll: Spring::new(0.0, 0.25, 0.0), full: (0.0, 0.0), enter: Spring::new(0.0, 0.32, 0.0), hits: vec![], pointer: None, press: None,
            moving: HashMap::new(), lines: HashMap::new(), list: (0.0, vec![]), mark: Spring::new(tab_y(Tab::General), 0.3, 0.2), part: Part::Accent, hsv: [0.0; 3], typed: None, recording: None, note: String::new(), armed: false, startup, installed: folder(), installing: false, place: String::new(), asking: Spring::new(0.0, 0.3, 0.1), far: Spring::new(0.0, 0.35, 0.0), displays, demo,
        };
        Self { hwnd, g, s, caption: u32::MAX, dirty: true, moving: false }
    }

    /// For pictures only: no window behind it.
    pub fn picture(scale: f32, demo: Island) -> Result<Self> {
        Ok(Self::with(HWND::default(), Gfx::new(W, H, scale, false)?, demo, Startup::On, vec![]))
    }

    pub fn look_at(&mut self, tab: Tab, scroll: f32, pointer: Option<(f32, f32)>) {
        self.s.show(tab);
        self.s.scroll.snap(scroll);
        self.s.enter.snap(1.0);
        self.s.mark.snap(self.s.mark.target);
        self.s.pointer = pointer;
    }

    pub fn point(&mut self, p: Option<(f32, f32)>) {
        self.s.pointer = p;
    }

    pub fn pixels(&self) -> ((i32, i32), Vec<u8>) {
        (self.g.px, self.g.pixels())
    }

    /// Turns to this page.
    pub fn turn(&mut self, tab: Tab) {
        self.s.show(tab);
        self.dirty = true;
    }

    pub fn show(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if IsIconic(self.hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.dirty = true;
    }

    /// Something it shows has changed.
    /// How often to look again while the island moves, in seconds. Drawing this window takes time from
    /// the island, which on a fast display has only four milliseconds for each picture.
    pub fn pace(&self) -> f64 {
        if matches!(self.s.tab, Tab::Themes | Tab::Island) { 0.031 } else { 0.1 }
    }
    pub fn refresh(&mut self) {
        self.dirty = true;
    }
    /// For pictures: the question where to install.
    pub fn sample(&mut self, ask: bool) {
        (self.s.installed, self.s.place) = (None, r"D:\Apps\FlowIsland".into());
        self.s.asking.target = ask as u8 as f32;
    }

    pub fn ask_where(&mut self, place: String) {
        (self.s.place, self.s.asking.target) = (place, 1.0);
        self.dirty = true;
    }

    /// Installing goes on, or has ended.
    pub fn install(&mut self, on: bool) {
        (self.s.installing, self.s.installed) = (on, folder());
        self.s.asking.target = 0.0;
        self.dirty = true;
    }

    pub fn set_startup(&mut self, on: Startup) {
        self.s.startup = on;
    }
    pub fn set_displays(&mut self, d: Vec<Display>) {
        self.s.displays = d;
        self.dirty = true;
    }
    /// On another page than Updates, which shows it anyway.
    pub fn answer(&mut self, s: &str) {
        if self.s.tab != Tab::About {
            self.s.note = s.into();
        }
        self.dirty = true;
    }
    pub fn say(&mut self, s: &str) {
        self.s.note = s.into();
        self.dirty = true;
    }
    pub fn recording(&self) -> bool {
        self.s.recording.is_some()
    }
    pub fn part(&self) -> Part {
        self.s.part
    }
    pub fn busy(&self) -> bool {
        (self.dirty || self.moving) && !unsafe { IsIconic(self.hwnd) }.as_bool()
    }
    pub fn on(&mut self, e: Ev) -> Option<Do> {
        let r = self.handle(e);
        RECORDING.store(self.recording(), Relaxed);
        r
    }

    fn handle(&mut self, e: Ev) -> Option<Do> {
        let k = self.g.scale;
        let s = &mut self.s;
        self.dirty = true;
        match e {
            Ev::Paint => {}
            Ev::Close => return Some(Do::Close),
            Ev::Move(x, y) => {
                let p = (x / k, y / k);
                if s.pointer.is_none() {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    unsafe { let _ = TrackMouseEvent(&mut t); }
                }
                s.pointer = Some(p);
                return s.drag(p);
            }
            Ev::Leave => s.pointer = None,
            Ev::Down(x, y) => {
                let p = (x / k, y / k);
                s.note.clear();
                let hit = s.hit(p);
                if hit != Some(Do::Type) {
                    s.typed = None;
                }
                s.recording = None;
                if hit != Some(Do::Reset) {
                    s.armed = false;
                }
                s.press = hit;
                return s.drag(p);
            }
            Ev::Up(x, y) => {
                let a = s.press.take()?;
                if s.hit((x / k, y / k)).as_ref() != Some(&a) {
                    return None;
                }
                match a {
                    Do::Tab(t) => s.show(t),
                    Do::Part(p) => s.part = p,
                    Do::Type => s.typed = Some(String::new()),
                    Do::Record(h) => s.recording = Some(h),
                    Do::Square(_) | Do::Hue(_) | Do::Slide(..) | Do::Grab(_) => {}
                    Do::Never => s.asking.target = 0.0,
                    Do::Reset if !s.armed => s.armed = true,
                    a => {
                        s.armed = false;
                        return Some(a);
                    }
                }
            }
            Ev::LostCapture => s.press = None,
            Ev::Wheel(d) => s.roll(-d * 70.0),
            Ev::Key(key, held) if s.recording.is_some() => return s.record(key, held),
            Ev::Key(key, held) => match key {
                VK_ESCAPE if s.asking.target > 0.0 => s.asking.target = 0.0,
                VK_ESCAPE if s.typed.is_some() => s.typed = None,
                VK_ESCAPE => return Some(Do::Close),
                VK_DOWN => s.roll(60.0),
                VK_UP => s.roll(-60.0),
                VK_NEXT => s.roll(300.0),
                VK_PRIOR => s.roll(-300.0),
                VK_TAB => {
                    let at = TABS.iter().position(|t| t.0 == s.tab).unwrap_or(0);
                    s.show(TABS[(at + if held[2] { TABS.len() - 1 } else { 1 }) % TABS.len()].0);
                }
                _ => {}
            },
            Ev::Char('\u{16}') if s.tab == Tab::Themes => return Some(Do::Paste),
            Ev::Char(c) => return s.typing(c),
            Ev::Dpi(r) => {
                let dpi = unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.0;
                let m = unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST) };
                let _ = self.g.resize(fitting(dpi, work_area(m)));
                let f = frame_for(self.g.px, dpi);
                unsafe { let _ = SetWindowPos(self.hwnd, None, r.left, r.top, f.right - f.left, f.bottom - f.top, SWP_NOACTIVATE | SWP_NOZORDER); }
            }
        }
        None
    }

    pub fn draw(&mut self, i: &Info, dt: f32) {
        let s = &mut self.s;
        let mut moving = false;
        s.enter.target = 1.0;
        match i.coming {
            Some((_, part)) => s.far.target = part.unwrap_or(1.0),
            None => s.far.snap(0.0),
        }
        for x in [&mut s.scroll, &mut s.enter, &mut s.mark, &mut s.asking, &mut s.far].into_iter().chain(s.moving.values_mut()).chain(s.lines.values_mut()) {
            if !i.animate {
                x.snap(x.target);
            }
            moving |= x.step(dt);
        }
        let base = base(i.back, i.tone);
        let pal = Palette::over(base, i.accent, i.second, i.tone);
        self.g.still = !moving;
        let ok = self.g.frame(|g| {
            let mut p = Pen { g, i, pal, s, hits: vec![] };
            p.window();
            p.where_to();
            let hits = p.hits;
            s.hits = hits;
        });
        // Switches that were touched have only just been told to move.
        moving |= s.moving.values().chain(s.lines.values()).any(|x| !x.settled()) || !s.scroll.settled() || !s.asking.settled();
        self.moving = moving;
        self.dirty = ok.is_err();
        if ok.is_ok() && !self.hwnd.is_invalid() {
            self.dirty |= self.g.paint(self.hwnd).is_err();
            self.dress(base, i.tone > 0.5);
        }
        if self.dirty && !self.hwnd.is_invalid() {
            std::thread::sleep(std::time::Duration::from_millis(100)); // The graphics card is starting over.
        }
    }

    /// Gives the title bar the window's colour.
    fn dress(&mut self, c: Rgb, light: bool) {
        let h = Hex::from(c).0;
        if std::mem::replace(&mut self.caption, h) == h {
            return;
        }
        let bgr = (h & 0xff) << 16 | h & 0xff00 | h >> 16;
        let dark = BOOL(!light as i32);
        unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_CAPTION_COLOR, &bgr as *const _ as _, 4);
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() {
            unsafe { let _ = DestroyWindow(self.hwnd); }
        }
    }
}

impl State {
    fn show(&mut self, t: Tab) {
        if t != self.tab {
            self.tab = t;
            self.scroll.snap(0.0);
            self.enter.snap(0.0);
            self.enter.target = 1.0;
            self.mark.target = tab_y(t);
        }
        self.typed = None;
        self.recording = None;
        self.armed = false;
    }

    fn record(&mut self, key: VIRTUAL_KEY, [ctrl, alt, shift, win]: [bool; 4]) -> Option<Do> {
        let h = self.recording?;
        let c = Combo { ctrl, alt, shift, win, key: key.0 };
        self.note.clear();
        match key {
            VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN => return None,
            VK_ESCAPE => {}
            VK_BACK | VK_DELETE => {
                self.recording = None;
                return Some(Do::Combo(h, None));
            }
            _ if c.fits() => {
                self.recording = None;
                return Some(Do::Combo(h, Some(c)));
            }
            _ => {
                self.note = "Hold Ctrl, Alt or Win and press a letter, number or F key".into();
                return None;
            }
        }
        self.recording = None;
        None
    }

    fn hit(&self, p: (f32, f32)) -> Option<Do> {
        self.hits.iter().rev().find(|h| h.0.has(p)).map(|h| h.1.clone())
    }

    fn roll(&mut self, by: f32) {
        self.scroll.target = (self.scroll.target + by).clamp(0.0, (self.full.0 - self.full.1).max(0.0));
    }

    /// Follows the pointer with whatever it holds.
    fn drag(&mut self, p: (f32, f32)) -> Option<Do> {
        let along = |r: Rect| ((p.0 - r.x) / r.w).clamp(0.0, 1.0);
        match self.press.clone()? {
            Do::Slide(d, r) => {
                let (min, max, _) = d.range();
                Some(Do::Turn(d, min + (along(r) * (max - min) as f32).round() as u32))
            }
            Do::Grab(t) => {
                let (top, order) = &self.list;
                let to = (((p.1 - top) / LINE).floor().max(0.0) as usize).min(order.len().saturating_sub(1));
                (order.get(to) != Some(&t)).then_some(Do::Move(t, to))
            }
            Do::Hue(r) => {
                self.hsv[0] = along(r).min(0.999);
                Some(self.chosen())
            }
            Do::Square(r) => {
                (self.hsv[1], self.hsv[2]) = (along(r), 1.0 - ((p.1 - r.y) / r.h).clamp(0.0, 1.0));
                Some(self.chosen())
            }
            _ => None,
        }
    }

    fn chosen(&self) -> Do {
        Do::Colour(self.part, Rgb::from_hsv(self.hsv).into())
    }

    fn typing(&mut self, c: char) -> Option<Do> {
        let t = self.typed.as_mut()?;
        match c {
            '\u{8}' => { t.pop(); }
            '\r' => self.typed = None,
            c if c.is_ascii_hexdigit() && t.len() < 6 => {
                t.push(c.to_ascii_uppercase());
                if let Some(h) = Hex::read(t) {
                    self.typed = None;
                    return Some(Do::Colour(self.part, h));
                }
            }
            _ => {}
        }
        None
    }
}

/// The colours on show, whether or not they come from a combination.
pub fn mix_now(cfg: &Config, back: Rgb, accent: Rgb) -> Mix {
    cfg.theme.unwrap_or(Mix { back: back.into(), accent: accent.into(), second: accent.into() })
}

struct Pen<'a> {
    g: &'a mut Gfx,
    i: &'a Info<'a>,
    pal: Palette,
    s: &'a mut State,
    hits: Vec<(Rect, Do)>,
}

impl Pen<'_> {
    fn hot(&self, r: Rect) -> bool {
        self.s.pointer.is_some_and(|p| r.has(p))
    }
    fn text(&self, s: &str, f: Font, r: Rect, a: f32) {
        self.g.text(s, f, r, self.pal.fg, a, Align::Left);
    }

    fn window(&mut self) {
        let pal = self.pal;
        self.g.fill(Rect::new(0.0, 0.0, W, H), 0.0, pal.bg, 1.0);
        // The combination's light, faintly, from the top left.
        if let Ok(all) = self.g.shape(Rect::new(0.0, 0.0, W, H), 0.0, false) {
            let _ = self.g.glow(&all, (60.0, -40.0), 520.0, 320.0, pal.accent, 0.10);
            let _ = self.g.glow(&all, (W, H + 60.0), 480.0, 300.0, pal.second, 0.07);
        }
        self.side();
        let e = self.s.enter.pos.clamp(0.0, 1.0);
        self.g.fade = e;
        self.g.shift(0.0, (1.0 - e) * 10.0);
        let title = TABS.iter().find(|t| t.0 == self.s.tab).map_or("", |t| t.1);
        self.text(title, Font::Clock, Rect::new(X, 16.0, 220.0, 34.0), 1.0);
        self.g.text(&self.s.note, Font::Body, Rect::new(X + 220.0, 18.0, WIDE - 220.0, 30.0), pal.accent, 1.0, Align::Right);
        let mut top = TOP;
        if self.s.tab == Tab::Island {
            self.closed(Rect::new(X, TOP, WIDE, CLOSED_H));
            self.g.fade = e;
            self.g.shift(0.0, (1.0 - e) * 10.0);
            top += CLOSED_H + 8.0;
        }
        if self.s.tab == Tab::Themes {
            self.preview(Rect::new(X, TOP, WIDE, PREVIEW_H));
            self.g.fade = e;
            self.g.shift(0.0, (1.0 - e) * 10.0);
            top += PREVIEW_H + 8.0;
        }
        let port = Rect::new(SIDE, top, W - SIDE, H - top);
        let from = self.hits.len();
        let mut y = top + 6.0 - self.s.scroll.pos;
        let start = y;
        clipped(self, port, |p| p.page(&mut y));
        // Nothing outside the visible part can be clicked.
        for h in &mut self.hits[from..] {
            let (a, b) = (h.0.y.max(port.y), (h.0.y + h.0.h).min(port.y + port.h));
            (h.0.y, h.0.h) = (a, (b - a).max(0.0));
        }
        self.s.full = (y - start + 24.0, port.h);
        self.s.roll(0.0);
        let (full, seen) = self.s.full;
        if full > seen {
            let h = (seen * seen / full).max(30.0);
            let at = self.s.scroll.pos / (full - seen) * (seen - h - 12.0);
            self.g.fill(Rect::new(W - 9.0, port.y + 6.0 + at, 3.0, h), 1.5, pal.fg, 0.25);
        }
        self.g.fade = 1.0;
        self.g.shift(0.0, 0.0);
    }

    fn side(&mut self) {
        let pal = self.pal;
        self.g.fill(Rect::new(20.0, 22.0, 34.0, 14.0), 7.0, self.i.back, 1.0);
        self.g.frame_line(Rect::new(20.0, 22.0, 34.0, 14.0), 7.0, 1.2, pal.accent, 0.9);
        self.g.dot(47.0, 29.0, 3.0, pal.second, 1.0);
        self.text("FlowIsland", Font::Title, Rect::new(64.0, 18.0, 120.0, 22.0), 1.0);
        let line = |y: f32| Rect::new(12.0, y, SIDE - 24.0, TAB_H - 2.0);
        let m = line(self.s.mark.pos);
        self.g.fill(m, 11.0, pal.fg, 0.10);
        self.g.fill(Rect::new(m.x, m.y + 8.0, 3.0, 16.0), 1.5, pal.accent, 1.0);
        for (t, name, head) in &TABS {
            let r = line(tab_y(*t));
            if !head.is_empty() {
                self.text(head, Font::Small, Rect::new(24.0, r.y - 18.0, 150.0, 16.0), 0.5);
            }
            let (here, hot) = (*t == self.s.tab, self.hot(r));
            if hot && !here {
                self.g.fill(r, 11.0, pal.fg, 0.05);
            }
            let a = if here || hot { 1.0 } else { 0.72 };
            sign(self.g, *t, r.x + 24.0, r.centre().1, if here { pal.accent } else { pal.fg }, a);
            self.text(name, if here { Font::Title } else { Font::Body }, Rect { x: r.x + 46.0, w: r.w - 50.0, ..r }, a);
            self.hits.push((r, Do::Tab(*t)));
        }
        self.text(concat!("Version ", env!("CARGO_PKG_VERSION")), Font::Small, Rect::new(24.0, H - 34.0, 150.0, 18.0), 0.5);
    }

    fn wall(&mut self, r: Rect) {
        let (a, b, c) = (Rgb(0.20, 0.42, 0.78), Rgb(0.52, 0.36, 0.76), Rgb(0.93, 0.56, 0.52));
        self.g.gradient(r, 18.0, "wall", (40, 12), &[a, b, c], 1.0, |u, v| {
            let t = (0.75 * u + 0.35 * v).clamp(0.0, 1.0);
            (if t < 0.55 { a.mix(b, t / 0.55) } else { b.mix(c, (t - 0.55) / 0.45) }, 1.0)
        });
    }

    /// The closed island as it is with these settings, by itself and beside music.
    fn closed(&mut self, r: Rect) {
        self.wall(r);
        let i = self.i;
        let pal = Palette::over(i.back, i.accent, i.second, i.tone);
        let d = &mut self.s.demo;
        (d.devices, d.pc, d.weather, d.music) = (i.st.devices.clone(), i.st.pc.clone(), i.st.weather.clone(), When::Always);
        d.audio.out = i.st.audio.out;
        d.stats = i.st.stats.clone();
        let cfg = Config { notch: false, ..i.cfg.clone() };
        let words = (i.clock, i.date, i.fahrenheit);
        let t = now();
        self.g.push_clip(r);
        for (mode, y) in [(Mode::Idle, 16.0), (Mode::Activity, 62.0)] {
            let st = &self.s.demo;
            let (w, h) = view::measure(self.g, st, &cfg, mode, &[], words, t);
            let v = View {
                st, cfg: &cfg, mode, rows: &[], r: Rect::new(r.x + (r.w - w) / 2.0, r.y + y, w, h), bubble: 0.0, pod: (0.0, 34.0, false), pal, content: 1.0, age: None, ghost: (0.0, Rect::default()), side: 0.0,
                vol: 0.62, beat: f32::NAN, bars: Some([0.9, 0.6, 0.75, 0.4]), pointer: None, light: 0.0, swipe: None, scroll: 0.0, pick: 0.0, still: true, now: t, unix: unix(), clock: i.clock, date: i.date, fahrenheit: i.fahrenheit, battery: None,
            };
            let _ = view::draw(self.g, &v);
        }
        self.g.pop_clip();
    }

    /// Everything the closed island can show. Each has its own answer to when, and can be dragged.
    fn things(&mut self, y: &mut f32) {
        let c = self.i.cfg;
        self.head(y, "Drag to change the order. What doesn't fit is left out, from the end");
        let all: Vec<_> = c.items.iter().copied().collect();
        let top = *y;
        self.panel(Rect::new(X, top, WIDE, LINE * all.len() as f32));
        self.s.list = (top, all.iter().map(|i| i.what).collect());
        let held = match self.s.press {
            Some(Do::Grab(t)) => Some(t),
            _ => None,
        };
        let most = LINE * (all.len() - 1) as f32;
        let mut later = None;
        for (n, i) in all.iter().enumerate() {
            let to = LINE * n as f32;
            let s = self.s.lines.entry(i.what).or_insert_with(|| Spring::new(to, 0.28, 0.12));
            s.target = to;
            if let Some(p) = self.s.pointer.filter(|_| held == Some(i.what)) {
                s.pos = (p.1 - top - LINE / 2.0).clamp(0.0, most); // Under the pointer, from where it glides home.
                s.vel = 0.0;
                later = Some((i, s.pos));
                continue;
            }
            let at = s.pos;
            self.thing(i, top + at, false);
            if n > 0 {
                self.g.fill(Rect::new(X + 16.0, top + to - 0.5, WIDE - 32.0, 1.0), 0.0, self.pal.fg, 0.07);
            }
        }
        if let Some((i, at)) = later {
            self.thing(i, top + at, true);
        }
        *y += LINE * all.len() as f32 + 14.0;
        let set = |s: &str, x| (s.to_string(), Do::Items(x));
        self.card(y, vec![row("Start from", "The order stays as it is", Ctl::Buttons(vec![set("A little", Set::Little), set("The usual", Set::Usual), set("Everything", Set::All)]))]);
    }

    fn thing(&mut self, i: &Item, y: f32, held: bool) {
        let r = Rect::new(X, y, WIDE, LINE);
        if held {
            let b = Rect::new(r.x + 4.0, r.y + 2.0, r.w - 8.0, r.h - 4.0);
            self.g.fill(b, 12.0, self.pal.bg, 1.0);
            self.g.fill(b, 12.0, self.pal.fg, 0.12);
        }
        let grip = Rect { w: 250.0, ..r };
        let a = if held || self.hot(grip) { 0.8 } else { 0.35 };
        for n in 0..6 {
            self.g.dot(r.x + 17.0 + (n % 2) as f32 * 5.0, r.centre().1 - 5.0 + (n / 2) as f32 * 5.0, 1.3, self.pal.fg, a);
        }
        self.hits.push((grip, Do::Grab(i.what)));
        let t = i.what;
        self.row(Rect::new(r.x + 36.0, r.y, r.w - 52.0, r.h), row(t.name(), t.need(), pick(&i.when, &When::ALL, |w| Do::When(t, w))));
    }

    /// The real island, drawn by the same code, on a piece of desktop.
    fn preview(&mut self, r: Rect) {
        self.wall(r);
        let i = self.i;
        let pal = Palette::over(i.back, i.accent, i.second, i.tone);
        let words = (i.clock, i.date, i.fahrenheit);
        let t = now();
        let mut one = |st: &Island, mode: Mode, x: Option<f32>, y: f32, cfg: &Config| {
            let (w, h) = view::measure(self.g, st, cfg, mode, &[], words, t);
            let v = View {
                st, cfg, mode, rows: &[], r: Rect::new(x.unwrap_or(r.x + (r.w - w) / 2.0), y, w, h), bubble: 0.0, pod: (0.0, 34.0, false), pal, content: 1.0, age: None, ghost: (0.0, Rect::default()), side: 0.0,
                vol: 0.62, beat: f32::NAN, bars: None, pointer: None, light: 0.0, swipe: None, scroll: 0.0, pick: 0.0, still: true, now: t, unix: unix(), clock: i.clock, date: i.date, fahrenheit: i.fahrenheit, battery: None,
            };
            let _ = view::draw(self.g, &v);
        };
        one(i.st, Mode::Idle, None, r.y + if i.cfg.notch { 0.0 } else { 12.0 }, i.cfg);
        // Below it, music and the volume card, which show both colours.
        let mut cfg = Config { notch: false, ..i.cfg.clone() };
        cfg.items.choose(Set::Little);
        one(&self.s.demo, Mode::Activity, Some(r.x + 18.0), r.y + 82.0, &cfg);
        one(&self.s.demo, Mode::Volume, Some(r.x + r.w - 398.0), r.y + 66.0, &cfg);
    }

    fn page(&mut self, y: &mut f32) {
        let (c, i) = (self.i.cfg, self.i);
        let flag = |on: bool, f: Flag| Ctl::Switch(on, Do::Flag(f));
        match self.s.tab {
            Tab::General => {
                self.head(y, "On this PC");
                let usual = super::install::usual().to_string_lossy().into_owned();
                self.card(y, vec![match &self.s.installed {
                    _ if self.s.installing => row("Installing…", "Windows asks for your permission, as it does for every app in Program Files", Ctl::Nothing),
                    Some(d) => row("FlowIsland is installed", d.clone(), Ctl::Buttons(vec![("Show it".into(), Do::Show), ("Remove…".into(), Do::Remove)])),
                    None => row("Running without installing", "Installed, it gets a place to stay and an entry in Start", Ctl::Buttons(vec![("Install permanently".into(), Do::Install(None))])),
                }]);
                if self.s.installed.is_none() {
                    self.words(y, &format!("It goes to {usual}, and the download is no longer needed. In a folder of your own, you can choose to keep it there. To remove it, use the button here or Windows' list of apps."));
                }
                self.head(y, "With Windows");
                self.card(y, vec![row("Start with Windows", match self.s.startup {
                    Startup::On => "From the folder it is in now",
                    Startup::Off => "",
                    Startup::Barred => "Switched off in Task Manager. Switch it on here to allow it again",
                    Startup::Elsewhere => "Windows starts another copy. Switch it on to start this one",
                    Startup::Admin => "Windows leaves it out: its file is set to always run as administrator",
                }, flag(matches!(self.s.startup, Startup::On | Startup::Admin), Flag::Startup))]);
            }
            Tab::Themes => self.themes(y),
            Tab::Island => {
                self.things(y);
                self.head(y, "Music");
                self.card(y, vec![row("Music on the island", "Always keeps it there while it is paused", pick(&c.music, &[("Always", When::Always), ("While it plays", When::Needed), ("Off", When::Off)], Do::Music)),
                    row("Lyrics", "Sends title, artist and length to LRCLIB", pick(&c.lyrics, &[("On the island", Show::Island), ("Page only", Show::Page), ("Off", Show::Off)], Do::Lyrics))]);
                self.head(y, "Greeting and news");
                let mut v = vec![
                    row("Greet me", "Hello and a summary after the start, then something new now and then", flag(c.greet, Flag::Greet)),
                    row("Something new every", "Never over music, notifications, full screen or quiet hours", Ctl::Dial(Dial::GreetEvery)),
                    row("Your name", if c.name.is_empty() { "As your Windows account has it" } else { c.name.as_str() }, Ctl::Buttons(vec![("Show it now".into(), Do::Greet), ("Change…".into(), Do::Name)])),
                ];
                v[1..].iter_mut().for_each(|r| r.on = c.greet);
                self.card(y, v);
                self.head(y, "File shelf");
                self.card(y, vec![row("Drop files on the island", "They stay where they are, but are at hand to drag anywhere", flag(c.shelf_on, Flag::Shelf))]);
                self.head(y, "Clipboard");
                self.card(y, vec![row("Remember what was copied", "The last 30 texts and pictures, until FlowIsland closes. Not what apps mark as private", flag(c.clips, Flag::Clips))]);
                self.head(y, "Displays");
                let mut all = row("Change all displays together", "With the slider on the open island and the shortcuts. Each has its own on the Displays page", flag(c.light_all, Flag::LightAll));
                all.on = c.screens;
                self.card(y, vec![row("Control the displays", "Brightness, refresh rate, night light and what your monitor offers", flag(c.screens, Flag::Screens)), all]);
                self.head(y, "Weather");
                let mut place = vec![("Choose a town…".to_string(), Do::Place)];
                if c.place.is_some() {
                    place.push(("Use my location".into(), Do::Here));
                }
                let mut a = row("Place", c.place.as_ref().map_or("Where Windows says this PC is".to_string(), |p| p.name.clone()), Ctl::Buttons(place));
                let mut b = row("Temperature", "", pick(&i.fahrenheit, &[("Celsius", false), ("Fahrenheit", true)], Do::Fahrenheit));
                (a.on, b.on) = (c.weather(), c.weather());
                self.card(y, vec![a, b]);
                self.head(y, "Shape and place");
                let mut gap = row("Distance from the top", "", Ctl::Dial(Dial::Gap));
                gap.on = !c.notch;
                let mut v = vec![
                    row("Shape", "", pick(&c.notch, &[("Floating", false), ("Notch", true)], Do::Notch)),
                    row("Size", "", Ctl::Dial(Dial::Size)),
                    gap,
                ];
                if self.s.displays.len() > 1 {
                    let known = self.s.displays.iter().any(|d| d.name == c.display);
                    let all = self.s.displays.iter().take(4).map(|d| {
                        let on = if known { d.name == c.display } else { d.main };
                        let n = d.name.trim_start_matches(r"\\.\DISPLAY");
                        // The main one keeps its meaning when screens are swapped.
                        (if d.main { format!("{n} (main)") } else { n.to_string() }, on, Do::Display(if d.main { String::new() } else { d.name.clone() }))
                    }).collect();
                    let size = self.s.displays.iter().find(|d| if known { d.name == c.display } else { d.main }).map_or(String::new(), |d| format!("{} × {}", d.size.0, d.size.1));
                    v.push(row("Display", size, Ctl::Pick(all)));
                }
                self.card(y, v);
            }
            Tab::Behaviour => {
                self.head(y, "Opening and closing");
                let mut after = row("Rest the pointer for", "", Ctl::Dial(Dial::HoverAfter));
                after.on = c.hover;
                self.card(y, vec![
                    row("Open on hover", "Rest the pointer on the island instead of clicking", flag(c.hover, Flag::Hover)),
                    after,
                    row("Close after the pointer leaves", "", Ctl::Dial(Dial::CloseAfter)),
                ]);
                self.head(y, "When idle");
                let mut after = row("After", "", Ctl::Dial(Dial::IdleAfter));
                let mut light = row("Brightness when dimmed", "", Ctl::Dial(Dial::IdleLight));
                (after.on, light.on) = (c.idle != IdleMode::Bright, c.idle != IdleMode::Bright);
                self.card(y, vec![row("The island", "", pick(&c.idle, &[("Stays bright", IdleMode::Bright), ("Dims", IdleMode::Dim), ("Hides", IdleMode::Hide)], Do::Idle)), after, light]);
                self.head(y, "Games and full screen");
                let mut hold = row("Hold pop-ups back in games", "Only what may interrupt quiet hours comes through", flag(c.game_quiet, Flag::GameQuiet));
                hold.on = c.gaming() != Gaming::Off;
                self.card(y, vec![
                    row("Small view", "Load, mouse battery and microphone", pick(&c.gaming(), &[("In games", Gaming::Games), ("In any full screen", Gaming::Any), ("Off", Gaming::Off)], Do::Gaming)),
                    hold,
                    row("Minimise in full screen", "Out of the way of videos and presentations, and of games without the small view", flag(c.minimise_fullscreen, Flag::Fullscreen)),
                ]);
            }
            Tab::Alerts => {
                self.head(y, "Set up notifications");
                let open = ("Windows settings".to_string(), Do::Popups);
                let (about, buttons) = match i.quiet {
                    None => ("Turn on Do not disturb there, so that nothing shows twice", vec![open]),
                    Some(q) if q == super::quiet::OFF => ("Now everything shows twice. One press turns on Do not disturb", vec![open, ("Set it up".into(), Do::SetUp(true))]),
                    Some(_) => ("All set. Only the island shows notifications, and Notification Center keeps them", vec![open, ("Put it back".into(), Do::SetUp(false))]),
                };
                let mut all = vec![row("Windows' own pop-ups", about, Ctl::Buttons(buttons))];
                if i.st.access_denied {
                    all.push(row("Access to notifications", "Windows holds them back from FlowIsland. Allow it there", Ctl::Buttons(vec![("Allow in Windows".into(), Do::Access)])));
                }
                self.card(y, all);
                self.head(y, "Notifications");
                self.card(y, vec![
                    row("Sound", "", flag(c.sound, Flag::Sound)),
                    row("Try it", "Shows a few samples", Ctl::Buttons(vec![("Send samples".into(), Do::Samples)])),
                    row("Smart sorting", "It learns which apps you open and which you dismiss", Ctl::Buttons(vec![("Forget what it learned".into(), Do::Forget)])),
                ]);
                self.head(y, "Everything else");
                self.card(y, vec![
                    row("Volume changes", "", flag(c.volume, Flag::Volume)),
                    row("Apps using the microphone or camera", "With a dot on the island for as long as they do", flag(c.sensors, Flag::Sensors)),
                    row("Downloads", "What a browser is saving in your Downloads folder", flag(c.downloads, Flag::Downloads)),
                    row("App and Windows updates", "A bubble beside the island shows how far they are", flag(c.progress, Flag::Progress)),
                    row("Devices connecting and disconnecting", "", flag(c.connect_alerts, Flag::Connect)),
                    row("Warn when a battery is below", "", Ctl::Dial(Dial::LowBattery)),
                ]);
            }
            Tab::Calendar => {
                self.words(y, "Shows your next meeting with the time left and a Join button, and your days on the calendar page.");
                self.head(y, "Your calendars");
                let all = &i.st.calendars;
                let mut v = vec![row("Add a calendar", "Paste its link in iCal format, or the place of an .ics file", Ctl::Buttons(vec![("Add…".into(), Do::AddCalendar)]))];
                v.extend(all.iter().enumerate().map(|(n, k)| {
                    let about = match k.state {
                        Ok(0) => "Nothing coming up".to_string(),
                        Ok(1) => "1 coming up".into(),
                        Ok(n) => format!("{n} coming up"),
                        Err(e) => e.into(),
                    };
                    row(k.name.clone(), about, Ctl::Buttons(vec![("Remove".into(), Do::DropCalendar(n))]))
                }));
                self.card(y, v);
                self.head(y, "Reminders");
                let mut ahead = row("Before it begins", "And once more when it does", Ctl::Dial(Dial::MeetingAhead));
                ahead.on = c.meetings;
                self.card(y, vec![row("Say when a meeting comes up", "Not in quiet hours", flag(c.meetings, Flag::Meetings)), ahead]);
                self.head(y, "Where to find the link");
                self.card(y, vec![
                    row("Google Calendar", "Settings of your calendar, \"Secret address in iCal format\"", Ctl::Buttons(vec![("Open".into(), Do::Link("https://calendar.google.com/calendar/r/settings"))])),
                    row("Outlook.com", "Shared calendars, \"Publish a calendar\", the ICS link", Ctl::Buttons(vec![("Open".into(), Do::Link("https://outlook.live.com/calendar/0/options/calendar/SharedCalendars"))])),
                    row("Microsoft 365 at work", "The same place, if your company allows it", Ctl::Buttons(vec![("Open".into(), Do::Link("https://outlook.office.com/calendar/options/calendar/SharedCalendars"))])),
                    row("Apple iCloud", "Share the calendar as a public calendar and copy its link", Ctl::Buttons(vec![("Open".into(), Do::Link("https://www.icloud.com/calendar"))])),
                ]);
                self.words(y, "Whoever has such a link can read the calendar. FlowIsland keeps it encrypted on this PC, and asks only the calendar's own server, every 15 minutes.");
            }
            Tab::Apps => {
                let v: Vec<Row> = c.apps.list().into_iter().map(|(id, a)| row(a.name.clone(), "", pick(&a.rule, &Rule::ALL, |r| Do::Rule(id.clone(), a.name.clone(), r)))).collect();
                self.words(y, "Smart sorts for you and keeps to quiet hours. Always show pops up even then. Silent only joins the list. Block keeps an app out of the island; Windows still lists it.");
                if v.is_empty() {
                    self.card(y, vec![row("No app has sent a notification yet", "Each one appears here once it does", Ctl::Nothing)]);
                } else {
                    self.card(y, v);
                }
            }
            Tab::Quiet => {
                let q = &c.quiet;
                let now = match () {
                    _ if i.st.quiet && !q.now => format!("Until {}", clock(q.to)),
                    _ if q.skip => format!("Off until {}", clock(q.from)),
                    _ => "Until you switch it off".into(),
                };
                self.card(y, vec![row("Quiet now", now, flag(i.st.quiet, Flag::QuietNow))]);
                self.head(y, "On a schedule");
                let mut v = vec![
                    row("Follow the schedule", "", flag(q.schedule, Flag::Schedule)),
                    row("From", "", Ctl::Dial(Dial::QuietFrom)),
                    row("Until", if q.to <= q.from { "The next day" } else { "" }, Ctl::Dial(Dial::QuietTo)),
                    row("Starts on", "", Ctl::Pick(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].iter().enumerate().map(|(n, d)| (d.to_string(), q.days[n], Do::Day(n))).collect())),
                ];
                v[1..].iter_mut().for_each(|r| r.on = q.schedule);
                self.card(y, v);
                self.head(y, "What gets through");
                let mut v = vec![
                    row("Calls", "", flag(q.calls, Flag::QuietCalls)),
                    row("Security codes", "", flag(q.codes, Flag::QuietCodes)),
                    row("Alarms", "From the Windows Clock app", flag(q.alarms, Flag::QuietAlarms)),
                    row("People", "Whoever's name is in the title of a notification", if q.people.len() < MAX_PEOPLE { Ctl::Buttons(vec![("Add a name…".into(), Do::AddPerson)]) } else { Ctl::Nothing }),
                ];
                v.extend(q.people.iter().enumerate().map(|(n, p)| row(p.clone(), "", Ctl::Buttons(vec![("Remove".into(), Do::DropPerson(n))]))));
                self.card(y, v);
                self.words(y, "Everything else waits in the list, without a pop-up or a sound. Apps set to Always show get through as well.");
            }
            Tab::Sound => {
                self.words(y, "A profile is an output and a microphone that belong together. Choose both in Windows or on the island's Sound page, then save them here.");
                let a = &i.st.audio;
                let mut v: Vec<Row> = c.profiles.iter().enumerate().map(|(n, p)| {
                    let about = parts(p);
                    let there = a.devices_of(p) != (None, None);
                    let about = if there { about } else { format!("{about}, not connected") };
                    let first = if a.uses(p) { "In use" } else { "Use" };
                    row(p.name.clone(), about, Ctl::Buttons(vec![(first.into(), Do::UseProfile(n)), ("Rename…".into(), Do::RenameProfile(n)), ("Remove".into(), Do::DropProfile(n))]))
                }).collect();
                if c.profiles.len() < MAX_PROFILES {
                    let now = a.profile().map_or("No sound device is in use".into(), |p| parts(&p));
                    v.push(row("In use now", now, Ctl::Buttons(vec![("Save as a profile".into(), Do::SaveProfile)])));
                }
                self.card(y, v);
                self.words(y, "Switch from the Sound page, the taskbar icon's menu or with a shortcut.");
                if !a.outputs.is_empty() {
                    self.head(y, "What your devices are");
                    self.card(y, a.outputs.iter().map(|e| {
                        let about = if e.kind == e.guess { "Recognised" } else { "Your choice" };
                        row(e.name.clone(), about, pick(&e.kind, &KINDS, |k| Do::Kind(e.name.clone(), k)))
                    }).collect());
                    self.words(y, "For their pictures. On the island's Sound page, a click on the picture changes it too.");
                }
            }
            Tab::Keys => {
                let now = c.keys.map.get(&Hotkey::Search).copied();
                let here = self.s.recording == Some(Hotkey::Search);
                let usual = [Combo::ALT_SPACE, Combo::CTRL_SPACE];
                let mut keys: Vec<(String, bool, Do)> = usual.iter().map(|k| (k.to_string(), now == Some(*k) && !here, Do::Combo(Hotkey::Search, Some(*k)))).collect();
                let own = now.filter(|k| !usual.contains(k));
                keys.push((if here { "Press the keys…".into() } else { own.map_or("Other…".into(), |k| k.to_string()) }, own.is_some() || here, Do::Record(Hotkey::Search)));
                let about = match now {
                    _ if here => "Escape keeps the old ones",
                    _ if i.taken.contains(&Hotkey::Search) => "Another app already uses these keys",
                    Some(Combo::ALT_SPACE) => "If PowerToys Run has the same keys, change them there",
                    _ => "Click the last one to choose any keys",
                };
                self.card(y, vec![
                    row("Search from anywhere", "Apps, files, windows, settings, sums and the web", flag(c.keys.search, Flag::Search)),
                    Row { on: c.keys.search, ..row("Opens with", about, Ctl::Pick(keys)) },
                    row("Where it opens", "The bar comes up on the display the pointer is on", pick(&c.search_in, &[("In the middle", Spot::Middle), ("On the island", Spot::Island)], Do::Spot)),
                    row("Search the web with", "In your browser, and only once you press Enter", Ctl::Pick(Engine::ALL.iter().map(|e| (e.name().into(), *e == c.engine, Do::Engine(*e))).collect())),
                ]);
                self.head(y, "More shortcuts");
                self.card(y, vec![row("Keyboard shortcuts", "They work in every app", flag(c.keys.on, Flag::Keys))]);
                self.head(y, "Click one to change it");
                let v = Hotkey::ALL.into_iter().filter(|h| *h != Hotkey::Search).map(|h| {
                    let here = self.s.recording == Some(h);
                    let s = if here { "Press the new keys…".into() } else { c.keys.map.get(&h).map_or("Not set".into(), |k| k.to_string()) };
                    let about = match h {
                        _ if here => "Escape keeps the old ones, Backspace removes them",
                        _ if i.taken.contains(&h) => "Windows or another app already uses these keys",
                        Hotkey::Open => "Copies the code, if it has one",
                        Hotkey::Clipboard => "One click copies something again",
                        Hotkey::Brighter | Hotkey::Darker => "In steps of ten",
                        _ => "",
                    };
                    Row { on: c.keys.on, ..row(h.name(), about, Ctl::Buttons(vec![(s, Do::Record(h))])) }
                }).collect();
                self.card(y, v);
            }
            Tab::Devices => {
                self.card(y, vec![row("Read wireless devices", "Batteries of mice, keyboards, headsets and controllers", flag(c.devices, Flag::Devices))]);
                self.head(y, "Battery history");
                self.card(y, vec![
                    row("Remember levels", "For charts and the time left. Click a level on the Devices page", flag(c.battery_history, Flag::History)),
                    row("Thirty days, kept only on this PC", "", Ctl::Buttons(vec![("Delete history".into(), Do::ForgetBatteries)])),
                ]);
                self.head(y, "Batteries on the closed island");
                let v: Vec<Row> = pages::listed(i.st).into_iter().map(|d| device(d, c)).collect();
                if v.is_empty() {
                    self.card(y, vec![row("Nothing with a battery is connected", "", Ctl::Nothing)]);
                } else {
                    self.card(y, v);
                }
            }
            Tab::Advanced => {
                self.head(y, "Motion");
                let mut m = row("Feel", if i.animate { "Matches your display's refresh rate" } else { "Windows is set to show no animations" }, pick(&c.motion, &[("Calm", Motion::Calm), ("Fluid", Motion::Fluid), ("Lively", Motion::Lively), ("Quick", Motion::Quick)], Do::Motion));
                m.on = i.animate;
                self.card(y, vec![m]);
                self.head(y, "Light and shape");
                self.card(y, vec![
                    row("Background", "", pick(&c.true_black, &[("Solid", true), ("Glass", false)], Do::Solid)),
                    row("Coloured light", "Along the lower edge and under the pointer", Ctl::Dial(Dial::Light)),
                    row("Glow on the media bar", "", flag(c.glow, Flag::Glow)),
                    row("Corners when open", "", Ctl::Dial(Dial::Corners)),
                    row("OLED pixel shift", "Moves a pixel now and then, against burn-in", flag(c.pixel_shift, Flag::PixelShift)),
                ]);
                self.head(y, "When something goes wrong");
                self.card(y, vec![
                    row("Detailed log", "For finding faults. Switch it on, let it go wrong again, then make a report", flag(c.detailed_log, Flag::Detailed)),
                    row("Report a problem", "Leaves out names, towns and files. You see it before it is sent", Ctl::Buttons(vec![("Make a report".into(), Do::Report), ("Open folder".into(), Do::Folder)])),
                ]);
                self.head(y, "Start over");
                let s = if self.s.armed { "Click again to reset" } else { "Reset settings" };
                self.card(y, vec![row("Everything as it was at first", "Keeps your colours, town, rules, sound profiles and what sorting learned", Ctl::Buttons(vec![(s.into(), Do::Reset)]))]);
            }
            Tab::About => {
                let (have, one) = (concat!("You have version ", env!("CARGO_PKG_VERSION")), |s: &str, d| Ctl::Buttons(vec![(s.into(), d)]));
                let first = match (i.coming, i.update) {
                    (Some((name, Some(_))), _) => row(format!("Downloading {name}"), format!("{}%", (self.s.far.pos.clamp(0.0, 1.0) * 100.0).round()), Ctl::Bar(self.s.far.pos)),
                    (Some((name, None)), _) => row(format!("Installing {name}…"), "Windows downloads it and puts it in place. You can go on meanwhile", Ctl::Nothing),
                    (_, Some(UpdateNews::Ready(v))) => row(format!("Version {v} is ready"), have, one("Restart to update", Do::Update)),
                    (_, Some(UpdateNews::Out(v))) => row(format!("Version {v} is out"), have, one("Get it", Do::Link(NEWS))),
                    _ => match i.check {
                        Check::Not => row(have, "", one("Check now", Do::Check)),
                        Check::Looking => row(have, "Looking for a newer one…", Ctl::Nothing),
                        Check::Latest => row(have, "Up to date", one("Check again", Do::Check)),
                        Check::Failed => row(have, "GitHub could not be reached. Is this PC online?", one("Try again", Do::Check)),
                    },
                };
                self.card(y, vec![
                    first,
                    row("Install updates automatically", "While you are not using the island", flag(c.auto_update, Flag::AutoUpdate)),
                ]);
                self.head(y, "About");
                self.card(y, vec![
                    row("What's new", "", Ctl::Buttons(vec![("Open".into(), Do::Link(NEWS))])),
                    row("Source code", "Free and open, under the MIT licence", Ctl::Buttons(vec![("Open".into(), Do::Link("https://github.com/ox1d3x3/flowisland"))])),
                    row("Something wrong?", "Leaves out names, towns and files. You see it before it is sent", Ctl::Buttons(vec![("Make a report".into(), Do::Report)])),
                ]);
            }
        }
    }

    /// The question where to install, over everything else.
    fn where_to(&mut self) {
        let a = self.s.asking.pos.clamp(0.0, 1.0);
        if a < 0.01 {
            return;
        }
        let (pal, at) = (self.pal, std::mem::take(&mut self.s.place));
        self.hits.clear();
        self.g.fill(Rect::new(0.0, 0.0, W, H), 0.0, pal.bg, 0.78 * a);
        self.g.fade = a;
        self.g.shift(0.0, (1.0 - self.s.asking.pos) * 16.0);
        let r = Rect::new((W - 520.0) / 2.0, 142.0, 520.0, 318.0);
        self.g.fill(r, 22.0, pal.bg, 1.0);
        self.g.fill(r, 22.0, pal.fg, 0.06);
        self.g.frame_line(r, 22.0, 1.0, pal.fg, 0.10);
        let (x, w) = (r.x + 24.0, r.w - 48.0);
        self.text("Where should FlowIsland live?", Font::Title, Rect::new(x, r.y + 20.0, w, 24.0), 1.0);
        self.text("You can change your mind: remove it and install it again.", Font::Body, Rect::new(x, r.y + 46.0, w, 20.0), 0.6);
        let usual = super::install::usual().to_string_lossy().into_owned();
        for (n, (title, place, about, stay)) in [("Program Files", &usual, "Recommended. Windows asks for your permission once", false), ("This folder", &at, "Stays where it is now. Needs no permission", true)].into_iter().enumerate() {
            let b = Rect::new(x, r.y + 82.0 + n as f32 * 88.0, w, 78.0);
            let hot = self.hot(b);
            self.g.fill(b, 14.0, if stay { pal.fg } else { pal.accent }, if hot { 0.20 } else if stay { 0.07 } else { 0.13 });
            self.g.frame_line(b, 14.0, 1.2, if stay { pal.fg } else { pal.accent }, if stay { 0.10 } else { 0.75 });
            self.text(title, Font::Title, Rect::new(b.x + 16.0, b.y + 9.0, b.w - 32.0, 20.0), 1.0);
            self.text(place, Font::Body, Rect::new(b.x + 16.0, b.y + 30.0, b.w - 32.0, 20.0), 0.85);
            self.text(about, Font::Small, Rect::new(b.x + 16.0, b.y + 50.0, b.w - 32.0, 18.0), 0.6);
            self.hits.push((b, Do::Install(Some(stay))));
        }
        self.button(Rect::new(r.x + r.w - 24.0 - 92.0, r.y + r.h - 50.0, 92.0, 32.0), "Not now", Do::Never);
        if self.s.asking.target == 0.0 {
            self.hits.clear();
        }
        self.s.place = at;
        self.g.fade = 1.0;
        self.g.shift(0.0, 0.0);
    }

    fn head(&mut self, y: &mut f32, s: &str) {
        self.g.text(s, Font::Small, Rect::new(X + 4.0, *y + 6.0, WIDE, 20.0), self.pal.fg, 0.6, Align::Left);
        *y += 30.0;
    }

    /// A few lines about the page.
    fn words(&mut self, y: &mut f32, s: &str) {
        let lines = (self.g.text_width(s, Font::Small) / (WIDE - 40.0)).ceil();
        self.g.text_lines(s, Font::Small, Rect::new(X + 4.0, *y + 4.0, WIDE - 8.0, 17.0 * lines), self.pal.fg, 0.6, Align::Left, true);
        *y += 17.0 * lines + 14.0;
    }

    fn panel(&self, r: Rect) {
        let (c, a) = if self.pal.tone > 0.5 { (Rgb(1.0, 1.0, 1.0), 0.72) } else { (self.pal.fg, 0.055) };
        self.g.fill(r, 14.0, c, a);
    }

    fn card(&mut self, y: &mut f32, rows: Vec<Row>) {
        let high = |r: &Row| if r.about.is_empty() { 46.0 } else { 56.0 };
        let all = Rect::new(X, *y, WIDE, rows.iter().map(high).sum());
        self.panel(all);
        let n = rows.len();
        for (k, r) in rows.into_iter().enumerate() {
            let area = Rect::new(X + 16.0, *y, WIDE - 32.0, high(&r));
            self.row(area, r);
            *y += area.h;
            if k + 1 < n {
                self.g.fill(Rect::new(area.x, *y - 0.5, area.w, 1.0), 0.0, self.pal.fg, 0.07);
            }
        }
        *y += 14.0;
    }

    fn row(&mut self, r: Rect, w: Row) {
        let (cy, fade) = (r.centre().1, self.g.fade);
        if !w.on {
            self.g.fade *= 0.38;
        }
        let from = self.hits.len();
        let mut right = r.x + r.w;
        match w.ctl {
            Ctl::Nothing => {}
            Ctl::Bar(f) => {
                right -= 260.0;
                let bar = Rect::new(right, cy - 3.0, 260.0, 6.0);
                self.g.fill(bar, 3.0, self.pal.fg, 0.14);
                self.g.sweep(Rect { w: (260.0 * f.clamp(0.0, 1.0)).max(6.0), ..bar }, 3.0, self.pal.accent, self.pal.second, 1.0);
            }
            Ctl::Switch(on, a) => {
                right -= 40.0;
                self.switch(right, cy, on, &a);
                // The whole line can be clicked.
                self.hits.push((r, a));
            }
            Ctl::Dial(d) => {
                right -= 260.0;
                self.dial(Rect::new(right, r.y, 260.0, r.h), d);
            }
            Ctl::Pick(all) => {
                let ws: Vec<f32> = all.iter().map(|a| self.g.text_width(&a.0, Font::Button) + 26.0).collect();
                right -= ws.iter().sum::<f32>() + 6.0;
                let bar = Rect::new(right, cy - 16.0, r.x + r.w - right, 32.0);
                self.g.fill(bar, 11.0, self.pal.fg, 0.07);
                let mut x = bar.x + 3.0;
                for ((s, on, a), w) in all.into_iter().zip(ws) {
                    let b = Rect::new(x + 1.0, bar.y + 3.0, w - 2.0, 26.0);
                    if on {
                        self.g.fill(b, 8.5, self.pal.accent, 1.0);
                    } else if self.hot(b) {
                        self.g.fill(b, 8.5, self.pal.fg, 0.09);
                    }
                    let c = if on { self.pal.on_accent() } else { self.pal.fg };
                    self.g.text(&s, Font::Button, b, c, if on { 1.0 } else { 0.8 }, Align::Centre);
                    self.hits.push((b, a));
                    x += w;
                }
            }
            Ctl::Buttons(all) => {
                for (s, a) in all.into_iter().rev() {
                    let w = self.g.text_width(&s, Font::Button) + 28.0;
                    right -= w;
                    self.button(Rect::new(right, cy - 15.0, w, 30.0), &s, a);
                    right -= 8.0;
                }
            }
        }
        if !w.on {
            self.hits.truncate(from);
        }
        let t = Rect::new(r.x, r.y, (right - r.x - 14.0).max(0.0), r.h);
        if w.about.is_empty() {
            self.text(&w.title, Font::Body, t, 0.95);
        } else {
            self.text(&w.title, Font::Body, Rect { y: cy - 19.0, h: 19.0, ..t }, 0.95);
            self.text(&w.about, Font::Small, Rect { y: cy + 1.0, h: 16.0, ..t }, 0.6);
        }
        self.g.fade = fade;
    }

    fn button(&mut self, r: Rect, s: &str, a: Do) {
        self.g.fill(r, 10.0, self.pal.fg, if self.hot(r) { 0.18 } else { 0.10 });
        self.g.text(s, Font::Button, r, self.pal.fg, 0.95, Align::Centre);
        self.hits.push((r, a));
    }

    fn switch(&mut self, x: f32, cy: f32, on: bool, a: &Do) {
        let to = on as u8 as f32;
        // Only the fixed ones glide; the list of devices may change under them.
        let t = if let Do::Flag(f) = a {
            let s = self.s.moving.entry(*f).or_insert_with(|| Spring::new(to, 0.28, 0.15));
            s.target = to;
            s.pos
        } else {
            to
        };
        let k = t.clamp(0.0, 1.0);
        let r = Rect::new(x, cy - 11.0, 40.0, 22.0);
        self.g.fill(r, 11.0, self.pal.fg, 0.18 * (1.0 - k));
        self.g.fill(r, 11.0, self.pal.accent, k);
        self.g.dot(x + 11.0 + 18.0 * t, cy, 8.0, self.pal.fg.mix(self.pal.on_accent(), k), 0.8 + 0.2 * k);
    }

    fn dial(&mut self, r: Rect, d: Dial) {
        let v = self.i.cfg.dial(d);
        let (min, max, _) = d.range();
        let cy = r.centre().1;
        let bar = Rect::new(r.x + 8.0, cy - 2.5, r.w - 72.0, 5.0);
        let grab = Rect::new(bar.x - 8.0, cy - 14.0, bar.w + 16.0, 28.0);
        let held = matches!(self.s.press, Some(Do::Slide(h, _)) if h == d);
        let t = (v - min) as f32 / (max - min) as f32;
        self.g.fill(bar, 2.5, self.pal.fg, 0.16);
        self.g.sweep(Rect { w: (bar.w * t).max(5.0), ..bar }, 2.5, self.pal.accent, self.pal.second, 1.0);
        self.g.dot(bar.x + bar.w * t, cy, if held || self.hot(grab) { 8.5 } else { 7.0 }, self.pal.fg, 1.0);
        self.g.text(&d.say(v), Font::Small, Rect::new(r.x + r.w - 54.0, r.y, 54.0, r.h), self.pal.fg, 0.8, Align::Right);
        self.hits.push((grab, Do::Slide(d, bar)));
    }

    fn themes(&mut self, y: &mut f32) {
        let i = self.i;
        let c = i.cfg;
        let plain = |light: bool| Mix { back: Hex(if light { 0xFFFFFF } else { 0 }), accent: i.system_accent.into(), second: i.system_accent.into() };
        let mut all = vec![
            ("Black", plain(false), c.theme.is_none() && c.look == Look::Black, Do::Look(Look::Black)),
            ("White", plain(true), c.theme.is_none() && c.look == Look::White, Do::Look(Look::White)),
            ("Match Windows", plain(i.windows_light), c.theme.is_none() && c.look == Look::Windows, Do::Look(Look::Windows)),
        ];
        all.extend(THEMES.iter().map(|(n, m)| (*n, *m, c.theme == Some(*m), Do::Theme(*m))));
        for (n, (name, m, on, a)) in all.iter().enumerate() {
            self.tile(slot(*y, n), name, m, *on, a.clone());
        }
        let b = slot(*y, all.len());
        self.surprise(b);
        *y += (all.len() / 4 + 1) as f32 * (TILE.1 + 10.0) + 4.0;

        self.head(y, "Accents");
        let mut from = vec![("Music and apps", Source::Media), ("Windows", Source::Windows), ("No colour", Source::None)];
        if c.theme.is_some() {
            from.insert(0, ("The theme", Source::Theme));
        }
        self.card(y, vec![row("Take the colour from", "", pick(&c.source(), &from, Do::Source))]);

        self.head(y, "Your own colours");
        self.picker(y);
        if !c.mixes.is_empty() {
            self.head(y, "Saved");
            for (n, m) in c.mixes.iter().enumerate() {
                let r = slot(*y, n);
                self.tile(r, &format!("Mine {}", n + 1), m, c.theme == Some(*m), Do::Theme(*m));
                if self.hot(r) {
                    let x = Rect::new(r.x + r.w - 26.0, r.y + 6.0, 20.0, 20.0);
                    let (cx, cy) = x.centre();
                    self.g.dot(cx, cy, 10.0, Rgb(0.0, 0.0, 0.0), if self.hot(x) { 0.85 } else { 0.55 });
                    for s in [-1.0, 1.0] {
                        self.g.line(&[(cx - 3.0, cy - 3.0 * s), (cx + 3.0, cy + 3.0 * s)], 1.6, Rgb(1.0, 1.0, 1.0), 1.0);
                    }
                    self.hits.push((x, Do::Drop(n)));
                }
            }
            *y += c.mixes.len().div_ceil(4) as f32 * (TILE.1 + 10.0);
        }
    }

    /// A small island on a wall lit by its colours.
    fn tile(&mut self, r: Rect, name: &str, m: &Mix, on: bool, a: Do) {
        let (back, one, two) = (m.back.rgb(), m.accent.rgb(), m.second.rgb());
        let pic = Rect { h: r.h - 24.0, ..r };
        let wall = Rgb(0.13, 0.14, 0.18);
        self.g.gradient(pic, 13.0, "tile", (24, 12), &[one, two], 1.0, |u, v| (wall.mix(one.mix(two, u), 0.30 + 0.40 * v), 1.0));
        let hot = self.hot(r);
        if on || hot {
            let o = Rect::new(pic.x - 2.5, pic.y - 2.5, pic.w + 5.0, pic.h + 5.0);
            self.g.frame_line(o, 15.0, 2.0, if on { self.pal.accent } else { self.pal.fg }, if on { 1.0 } else { 0.25 });
        }
        let pal = Palette::over(back, one, two, back.is_light() as u8 as f32);
        let (cx, cy) = pic.centre();
        let pill = Rect::new(cx - 52.0, cy - 13.0, 104.0, 26.0);
        self.g.fill(pill, 13.0, back, 1.0);
        self.g.dot(pill.x + 14.0, cy, 5.0, pal.accent, 1.0);
        self.g.fill(Rect::new(pill.x + 27.0, cy - 2.0, 62.0, 4.0), 2.0, pal.fg, 0.2);
        self.g.sweep(Rect::new(pill.x + 27.0, cy - 2.0, 42.0, 4.0), 2.0, pal.accent, pal.second, 1.0);
        self.g.text(name, Font::Small, Rect::new(r.x, r.y + r.h - 21.0, r.w, 18.0), self.pal.fg, if on { 1.0 } else { 0.75 }, Align::Centre);
        self.hits.push((r, a));
    }

    fn surprise(&mut self, r: Rect) {
        let pic = Rect { h: r.h - 24.0, ..r };
        let hot = self.hot(r);
        self.g.gradient(pic, 13.0, "rainbow", (48, 1), &[], if hot { 0.95 } else { 0.7 }, |u, _| (Rgb::from_hsv([u * 0.9, 0.55, 0.95]), 1.0));
        let (cx, cy) = pic.centre();
        for (x, y, k) in [(cx - 3.0, cy + 1.0, 10.0), (cx + 11.0, cy - 9.0, 5.0)] {
            let star: Vec<_> = (0..8).map(|i| { let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); let q = if i % 2 == 0 { k } else { k * 0.3 }; (x + q * c, y + q * s) }).collect();
            self.g.poly(&star, Rgb(1.0, 1.0, 1.0), 0.96);
        }
        self.g.text("Surprise me", Font::Small, Rect::new(r.x, r.y + r.h - 21.0, r.w, 18.0), self.pal.fg, 0.75, Align::Centre);
        self.hits.push((r, Do::Surprise));
    }

    fn picker(&mut self, y: &mut f32) {
        let r = Rect::new(X, *y, WIDE, 218.0);
        self.panel(r);
        let mut m = mix_now(self.i.cfg, self.i.back, self.i.accent);
        // Which of the three is being changed.
        for (n, (p, name)) in [(Part::Back, "Background"), (Part::Accent, "Accent"), (Part::Second, "Second colour")].into_iter().enumerate() {
            let b = Rect::new(r.x + 14.0, r.y + 14.0 + n as f32 * 50.0, 168.0, 44.0);
            let on = self.s.part == p;
            self.g.fill(b, 11.0, self.pal.fg, if on { 0.12 } else if self.hot(b) { 0.07 } else { 0.03 });
            let c = *p.of(&mut m);
            self.g.dot(b.x + 23.0, b.centre().1, 13.0, c.rgb(), 1.0);
            self.g.ring(b.x + 23.0, b.centre().1, 13.0, 1.0, 1.2, self.pal.fg, 0.35);
            self.text(name, Font::Body, Rect::new(b.x + 46.0, b.y + 5.0, 118.0, 18.0), if on { 1.0 } else { 0.8 });
            self.text(&c.to_string(), Font::Small, Rect::new(b.x + 46.0, b.y + 22.0, 118.0, 16.0), 0.55);
            self.hits.push((b, Do::Part(p)));
        }
        let c = *self.s.part.of(&mut m);
        // Greys have no hue and black has no saturation, so remember those as they were.
        if Hex::from(Rgb::from_hsv(self.s.hsv)) != c {
            self.s.hsv = c.rgb().hsv();
        }
        let [h, s, v] = self.s.hsv;
        let sq = Rect::new(r.x + 200.0, r.y + 14.0, WIDE - 214.0, 112.0);
        self.g.gradient(sq, 10.0, "square", (48, 48), &[Rgb(h, 0.0, 0.0)], 1.0, |u, w| (Rgb::from_hsv([h, u, 1.0 - w]), 1.0));
        self.hits.push((sq, Do::Square(sq)));
        self.knob(sq.x + sq.w * s, sq.y + sq.h * (1.0 - v), c.rgb());
        let bar = Rect::new(sq.x, sq.y + sq.h + 14.0, sq.w, 14.0);
        self.g.gradient(bar, 7.0, "hue", (96, 1), &[], 1.0, |u, _| (Rgb::from_hsv([u, 0.85, 1.0]), 1.0));
        self.hits.push((Rect { y: bar.y - 5.0, h: bar.h + 10.0, ..bar }, Do::Hue(bar)));
        self.knob(bar.x + bar.w * h, bar.centre().1, Rgb::from_hsv([h, 0.85, 1.0]));

        let line = r.y + 172.0;
        let f = Rect::new(r.x + 14.0, line, 168.0, 32.0);
        let open = self.s.typed.is_some();
        self.g.fill(f, 10.0, self.pal.fg, if self.hot(f) || open { 0.12 } else { 0.07 });
        if open {
            self.g.frame_line(f, 10.0, 1.5, self.pal.accent, 1.0);
        }
        let shown = self.s.typed.as_ref().map_or_else(|| c.to_string(), |t| format!("#{t}|"));
        self.text(&shown, Font::Pill, Rect { x: f.x + 12.0, w: 90.0, ..f }, 0.95);
        self.g.text(if open { "" } else { "Type" }, Font::Small, Rect { w: f.w - 12.0, ..f }, self.pal.fg, 0.5, Align::Right);
        self.hits.push((f, Do::Type));
        let mut x = r.x + r.w - 14.0;
        let room = self.i.cfg.mixes.len() < MAX_MIXES;
        for (s, a) in [("Paste code", Do::Paste), ("Copy code", Do::Copy), (if room { "Save this one" } else { "Saved list is full" }, Do::Keep)] {
            let w = self.g.text_width(s, Font::Button) + 28.0;
            x -= w;
            self.button(Rect::new(x, line, w, 32.0), s, a);
            x -= 8.0;
        }
        *y += r.h + 14.0;
    }

    fn knob(&self, x: f32, y: f32, c: Rgb) {
        self.g.dot(x, y, 10.0, Rgb(0.0, 0.0, 0.0), 0.22);
        self.g.dot(x, y, 9.0, Rgb(1.0, 1.0, 1.0), 1.0);
        self.g.dot(x, y, 6.5, c, 1.0);
    }
}

const NEWS: &str = "https://github.com/ox1d3x3/flowisland/releases/latest";

/// Clips drawing to `r`, handing the whole pen on.
fn clipped(p: &mut Pen, r: Rect, f: impl FnOnce(&mut Pen)) {
    p.g.push_clip(r);
    f(p);
    p.g.pop_clip();
}

/// What a sound profile is made of.
fn parts(p: &Profile) -> String {
    match (&p.out, &p.mic) {
        (Some(o), Some(m)) if o.1 == m.1 => format!("{} and its microphone", o.1),
        (o, m) => o.iter().chain(m).map(|d| d.1.as_str()).collect::<Vec<_>>().join(" and "),
    }
}

fn slot(y: f32, n: usize) -> Rect {
    let gap = (WIDE - 4.0 * TILE.0) / 3.0;
    Rect::new(X + (n % 4) as f32 * (TILE.0 + gap), y + (n / 4) as f32 * (TILE.1 + 10.0), TILE.0, TILE.1)
}

fn device(d: &Device, c: &Config) -> Row {
    let level = d.battery.map_or("Shares no level".to_string(), |b| format!("{b}%{}", if d.charging { ", charging" } else { "" }));
    let about = if d.link == Link::Off { format!("Not connected, last seen at {level}") } else { level };
    let ctl = if d.battery.is_some() { Ctl::Switch(!c.hidden_devices.contains(&d.id), Do::Device(d.id.clone())) } else { Ctl::Nothing };
    Row { on: c.items.shows(Thing::Batteries), ..row(d.name.clone(), about, ctl) }
}

/// The picture beside a page's name.
pub fn sign(g: &Gfx, t: Tab, x: f32, y: f32, c: Rgb, a: f32) {
    let w = 1.6;
    match t {
        Tab::General => {
            g.path(&[(x - 7.0, y - 0.6), (x, y - 6.8), (x + 7.0, y - 0.6)], w, c, a);
            g.path(&[(x - 4.8, y - 2.0), (x - 4.8, y + 6.2), (x + 4.8, y + 6.2), (x + 4.8, y - 2.0)], w, c, a);
        }
        Tab::Themes => {
            g.ring(x, y, 7.5, 1.0, w, c, a);
            for (dx, dy) in [(-3.0, -1.5), (0.5, -3.8), (3.6, -0.8)] {
                g.dot(x + dx, y + dy, 1.4, c, a);
            }
            g.dot(x - 0.4, y + 3.4, 1.9, c, a);
        }
        Tab::Island => {
            g.frame_line(Rect::new(x - 8.0, y - 4.5, 16.0, 9.0), 4.5, w, c, a);
            g.dot(x + 3.6, y, 1.6, c, a);
        }
        Tab::Behaviour => g.path(&[(x - 4.5, y - 7.0), (x - 4.5, y + 5.0), (x - 1.4, y + 2.2), (x + 0.8, y + 7.0), (x + 3.0, y + 6.0), (x + 0.9, y + 1.4), (x + 5.0, y + 1.2), (x - 4.5, y - 7.0)], w, c, a),
        Tab::Alerts => {
            g.path(&[(x - 7.0, y + 4.0), (x - 4.8, y + 1.0), (x - 4.8, y - 2.0), (x - 2.6, y - 5.6), (x, y - 6.6), (x + 2.6, y - 5.6), (x + 4.8, y - 2.0), (x + 4.8, y + 1.0), (x + 7.0, y + 4.0), (x - 7.0, y + 4.0)], w, c, a);
            g.line(&[(x - 1.6, y + 6.8), (x + 1.6, y + 6.8)], w, c, a);
        }
        Tab::Calendar => view::calendar_sign(g, x, y, 1.0, c, a),
        Tab::Apps => {
            for (dx, dy) in [(-7.0, -7.0), (1.2, -7.0), (-7.0, 1.2), (1.2, 1.2)] {
                g.frame_line(Rect::new(x + dx, y + dy, 5.8, 5.8), 1.8, w, c, a);
            }
        }
        Tab::Quiet => view::moon(g, x, y, 7.5, c, a),
        Tab::Sound => {
            for (dx, h) in [(-6.6, 3.0), (-2.2, 6.5), (2.2, 4.4), (6.6, 2.0)] {
                g.line(&[(x + dx, y - h), (x + dx, y + h)], 2.0, c, a);
            }
        }
        Tab::Keys => {
            g.frame_line(Rect::new(x - 8.0, y - 5.5, 16.0, 11.0), 2.6, w, c, a);
            for dx in [-4.0, 0.0, 4.0] {
                g.dot(x + dx, y - 1.8, 0.95, c, a);
            }
            g.line(&[(x - 3.0, y + 2.2), (x + 3.0, y + 2.2)], 1.5, c, a);
        }
        Tab::Devices => {
            g.frame_line(Rect::new(x - 5.0, y - 7.5, 10.0, 15.0), 5.0, w, c, a);
            g.line(&[(x, y - 4.4), (x, y - 1.6)], w, c, a);
        }
        Tab::Advanced => {
            for (dy, dx) in [(-4.6, 2.6), (0.0, -3.0), (4.6, 1.0)] {
                g.line(&[(x - 7.5, y + dy), (x + 7.5, y + dy)], w, c, a);
                g.dot(x + dx, y + dy, 2.5, c, a);
            }
        }
        Tab::About => {
            g.path(&[(x, y - 7.0), (x, y + 2.4)], w, c, a);
            g.path(&[(x - 3.6, y - 1.0), (x, y + 2.6), (x + 3.6, y - 1.0)], w, c, a);
            g.path(&[(x - 7.0, y + 3.4), (x - 7.0, y + 6.6), (x + 7.0, y + 6.6), (x + 7.0, y + 3.4)], w, c, a);
        }
    }
}
