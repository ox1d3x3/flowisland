//! The window, input, timing and settings menu. Runs on one thread.
use super::gfx::{Gfx, Rect};
use super::settings::{Do, Flag, Info, Panel, Tab};
use super::bar::{self, Bar, Style};
use super::install;
use super::menu::{self, item, Entry, Menu, Sign as Sgn};
use super::view::{self, Act, Hit, Row, View, CANVAS_H, CANVAS_W};
use super::{agenda, apps, ask, audio, clips, clock, devices, display, downloads, film, find, gear, guard, headset, installs, keep, lyrics, media, notify, now, orders, pages, quiet, screen, screens, sensors, settings, shelf, shell, stats, system, trace, unix, update, watch, weather, Ask, Msg, Ui, WM_WAKE};
use crate::core::agenda::Entry as Planned;
use crate::core::games::{Cover, Gaming};
use crate::core::clips::What;
use crate::core::search::{self, File, Spot, Todo};
use crate::core::lyrics::{Found, Show, Song, Words};
use crate::core::audio::{Audio, Channel, Level, Profile, KINDS, MAX_PROFILES};
use crate::core::calendar::Date;
use crate::core::display::{Dial as Shine, Display as Shown, Displays, Level as Lit, Night, Trial, TRIAL};
use crate::core::config::{Config, IdleMode, Look, Source, MAX_MIXES};
use crate::core::device::{Class, Device, Event, Link};
use crate::core::progress::{End, Job, Source as From};
use crate::core::history::History;
use crate::core::hover::Hover;
use crate::core::greet::{self, Brief, Facts, Greeter, Line, Part, Sign};
use crate::core::headset::{Brand, Choice, Power, Powers, State, Status, Switch, Topic};
use crate::core::items::{Set, Thing, When};
use crate::core::keys::{Combo, Hotkey};
use crate::core::pace::Pace;
use crate::core::rank::Kind;
use crate::core::rules::{Rule, MAX_PEOPLE};
use crate::core::sensors::Use;
use crate::core::shelf::{add, items, Item};
use crate::core::spring::Spring;
use crate::core::stats::Reading;
use crate::core::state::{DeviceNews, Hud, Image, Island, Media, Mode, Page, Raw};
use crate::core::theme::{dominant, Hex, Mix, Palette, Rgb, DEFAULT_ACCENT, THEMES};
use crate::core::update::{UpdateNews, RELEASES};
use crate::core::weather::{Day, Hour, Weather};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::ViewManagement::{UIColorType, UISettings};

const WM_TRAY: u32 = WM_APP + 2;
const TICK: usize = 1;
const DEADLINE: usize = 3;
/// How long the previous picture takes to fade once the island changes.
const GHOST: f32 = 0.16;
/// Seconds of quiet before a ready update may restart the app.
const UPDATE_AFTER: f64 = 30.0;
const SWIPE: f32 = 90.0;

pub enum Ev {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    LostCapture,
    /// Notches, and whether Shift is held.
    Wheel(f32, bool),
    Middle,
    Right,
    /// The icon beside the clock.
    Menu,
    Tick,
    Deadline,
    Display,
    Monitors,
    Wake,
    /// The display went on or off.
    Lit(bool),
    Taskbar,
    /// Windows wants to shut down or sign out.
    Ending,
    Colour,
    Hardware,
    Woke,
    Panel(settings::Ev),
    /// In the menu that is this window.
    Offer(isize, menu::Ev),
    /// In the search bar that is this window.
    Bar(isize, bar::Ev),
    /// A keyboard shortcut, by its place in `Hotkey::ALL`.
    Hotkey(usize),
    /// Typed into the search: a key that is no letter, and whether Ctrl is held.
    Key(VIRTUAL_KEY, bool),
    Char(char),
    /// Another window has the keyboard now.
    Unfocused,
}

impl Ev {
    fn name(&self) -> &'static str {
        match self {
            Ev::Move(..) | Ev::Leave => "the pointer",
            Ev::Down(..) | Ev::Up(..) | Ev::LostCapture | Ev::Wheel(..) | Ev::Middle | Ev::Right | Ev::Menu => "a button",
            Ev::Tick => "the tick",
            Ev::Deadline => "the deadline",
            Ev::Wake => "news",
            Ev::Display | Ev::Monitors | Ev::Lit(_) | Ev::Taskbar | Ev::Ending | Ev::Colour | Ev::Hardware | Ev::Woke => "a change of Windows",
            Ev::Panel(_) => "the settings window",
            Ev::Offer(..) => "the menu",
            Ev::Bar(..) => "the search bar",
            Ev::Hotkey(_) => "a shortcut",
            Ev::Key(..) | Ev::Char(_) | Ev::Unfocused => "the keyboard",
        }
    }
}

thread_local! {
    // The window procedure only queues. Windows may call it again while a menu
    // is open or a frame is being drawn, so it must never touch the app itself.
    static EVENTS: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static TASKBAR: RefCell<u32> = const { RefCell::new(0) };
}

pub fn push(e: Ev) {
    EVENTS.with(|q| q.borrow_mut().push_back(e));
}

/// What is typed into a search, on the island or in its own bar. Returns whether the message was that.
pub fn keyboard(m: u32, wp: WPARAM, lp: LPARAM) -> bool {
    match m {
        // Held down, Enter would also answer whether the PC may really restart.
        WM_KEYDOWN if wp.0 as u16 == VK_RETURN.0 && lp.0 >> 30 & 1 == 1 => {}
        WM_KEYDOWN => push(Ev::Key(VIRTUAL_KEY(wp.0 as u16), unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0)),
        WM_CHAR => push(Ev::Char(char::from_u32(wp.0 as u32).unwrap_or('\0'))),
        // Alt and F4 close the search, not the program.
        WM_SYSKEYDOWN if wp.0 as u16 == VK_F4.0 => push(Ev::Key(VK_ESCAPE, false)),
        WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_KEYMENU => {}
        _ => return false,
    }
    true
}

extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if keyboard(m, wp, lp) {
        return LRESULT(0);
    }
    let xy = || ((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32);
    match m {
        WM_MOUSEMOVE => push(Ev::Move(xy().0, xy().1)),
        WM_MOUSELEAVE => push(Ev::Leave),
        // At once, and whatever was pressed: a button let go before the event is looked at must not
        // leave the mouse tied to this window, or the rest of the program seems frozen.
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(h) };
            push(Ev::Down(xy().0, xy().1));
        }
        WM_LBUTTONUP => {
            push(Ev::Up(xy().0, xy().1)); // Before the news of the lost capture, which ends a press.
            unsafe { let _ = ReleaseCapture(); }
        }
        WM_CAPTURECHANGED => push(Ev::LostCapture),
        WM_RBUTTONUP => push(Ev::Right),
        WM_MOUSEWHEEL => push(Ev::Wheel((wp.0 >> 16 & 0xffff) as i16 as f32 / 120.0, wp.0 & 4 != 0)),
        WM_MBUTTONUP => push(Ev::Middle),
        WM_ACTIVATE if wp.0 & 0xffff == 0 => push(Ev::Unfocused),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => push(if wp.0 == TICK { Ev::Tick } else { Ev::Deadline }),
        WM_TRAY if matches!(lp.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP | WM_CONTEXTMENU) => push(Ev::Menu),
        WM_DISPLAYCHANGE => {
            push(Ev::Display);
            push(Ev::Monitors);
        }
        WM_DPICHANGED | WM_SETTINGCHANGE => push(Ev::Display),
        WM_DWMCOLORIZATIONCOLORCHANGED => push(Ev::Colour),
        WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE => {
            let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
            if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                push(Ev::Lit(s.Data[0] != 0));
            }
        }
        WM_POWERBROADCAST => { push(Ev::Tick); push(Ev::Woke) }
        WM_DEVICECHANGE => { push(Ev::Hardware); return LRESULT(1) }
        WM_WAKE => push(Ev::Wake),
        WM_HOTKEY => push(Ev::Hotkey(wp.0)),
        WM_CLOSE => unsafe { PostQuitMessage(0) },
        // Windows is about to close. Somebody may still say no, so only what must be kept is written now.
        WM_QUERYENDSESSION => {
            push(Ev::Ending);
            unsafe { let _ = PostMessageW(Some(h), WM_WAKE, WPARAM(0), LPARAM(0)); } // The loop may be asleep.
            return LRESULT(1);
        }
        // It also comes when closing was called off, with a zero, and then nothing happened.
        WM_ENDSESSION => if wp.0 != 0 {
            guard::ends_well();
            keep::finish(); // Windows may end the program as soon as this returns.
            unsafe { PostQuitMessage(0) }
        },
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
    /// Goes on as the copy that was just installed.
    Move,
}

struct Press {
    at: (f32, f32),
    act: Option<Act>,
    swipe: Option<Vec<u32>>,
    moved: bool,
}

/// What the open menu is about, besides its fixed entries.
struct Offer {
    /// Headsets, by id.
    sets: Vec<String>,
    /// The app whose notification was under the pointer: id and name.
    app: Option<(String, String)>,
}

struct App {
    hwnd: HWND,
    /// The island has begun to come in.
    came: bool,
    /// Something was shown since the start.
    met: bool,
    g: Gfx,
    st: Island,
    cfg: Config,
    path: PathBuf,
    stats: Option<Sender<stats::Want>>,
    want: stats::Want,
    /// Who uses the microphone and the camera, also while that isn't shown.
    in_use: Vec<Use>,
    /// When battery levels were last noted, and last written to disk.
    noted: f64,
    kept: f64,
    save: bool,
    rx: Receiver<Msg>,
    /// For what has to be done elsewhere.
    ui: Option<Ui>,
    /// A question is on the screen.
    asking: bool,
    /// A report is being written.
    reporting: bool,
    /// Shortcuts Windows was asked for, and those it refused.
    keys: BTreeMap<Hotkey, Combo>,
    taken: BTreeSet<Hotkey>,
    /// The menu is open, with these things on it.
    menu: Option<(Box<Menu>, Offer)>,
    /// When a click elsewhere closed it.
    menu_gone: f64,
    notify: Option<Sender<notify::Cmd>>,
    media: Option<Sender<media::Cmd>>,
    audio: Option<Sender<audio::Cmd>>,
    devices: Option<Sender<devices::Cmd>>,
    headset: Option<Sender<headset::Cmd>>,
    gear: Option<Sender<gear::Cmd>>,
    updates: Option<Sender<update::Cmd>>,
    weather: Option<Sender<weather::Cmd>>,
    agenda: Option<Sender<agenda::Cmd>>,
    clipboard: Option<clips::Clipboard>,
    lyrics: Option<Sender<Song>>,
    screens: Option<Sender<display::Cmd>>,
    /// When they were last looked at.
    screens_at: f64,
    apps: Option<Sender<apps::Cmd>>,
    /// While the search has the keyboard: who had it before.
    typing: Option<HWND>,
    /// The search, where it has a bar of its own, also on its way out.
    bar: Option<Box<Bar>>,
    finder: Option<Sender<find::Cmd>>,
    /// The files last asked for.
    sought: String,
    /// Where the mark on the chosen result is, in rows.
    pick: Spring,
    /// Clicks go through the island to the game below.
    through: bool,
    covers_at: f64,
    /// Since when the lyrics were scrolled by hand. They follow the song again a little later.
    read_at: f64,
    /// The newest version, once found, and what can be done about it.
    update: Option<UpdateNews>,
    /// Late ones among the moving pictures since the detailed log last told.
    even: (u32, u32),
    /// How the last check ended, for the settings window.
    check: settings::Check,
    /// Our own new version on its way: its name, and how far it is.
    coming: Option<(String, Option<f32>)>,
    leave: Leave,
    monitor: HMONITOR,
    screen: RECT,
    rows: Vec<Row>,
    hits: Vec<Hit>,
    w: Spring,
    h: Spring,
    top: Spring,
    bubble: Spring,
    /// The bubble for installations: how far out, how wide, and whether it still hangs on the island.
    pod: Spring,
    pod_w: Spring,
    hangs: bool,
    /// The pointer is on that bubble or right beside the island, not on it.
    aside: bool,
    /// Since when a sample of it runs.
    sample: Option<f64>,
    installs: Option<Sender<installs::Cmd>>,
    /// Looks for full screen, and whether it still owes an answer.
    covers: Option<Sender<(isize, isize)>>,
    covers_asked: bool,
    quieter: Option<Sender<quiet::Cmd>>,
    /// Windows' Do not disturb, where it is known, and when that was looked up.
    quiet: Option<String>,
    quiet_at: f64,
    quiet_look: f64,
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
    metering: audio::Follow,
    /// The bars as they were drawn last.
    bars_were: u32,
    /// Nothing else moves by itself.
    only_bars: bool,
    /// What is left of the previous picture, 1 to 0, and where it was.
    ghost: (f32, Rect),
    /// Which things the closed island showed last.
    lineup: u64,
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
    second: Rgb,
    back: Rgb,
    /// The settings window, while it is open.
    panel: Option<Box<Panel>>,
    system_accent: Rgb,
    pointer: Option<(f32, f32)>,
    left_at: f64,
    /// A page chosen in the taskbar's menu stays this long, so that the pointer can get there.
    reach: f64,
    /// Whether the pointer came to the island and rests there.
    hover: Hover,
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
    /// The display is on. While it is off nobody sees a movement.
    lit: bool,
    /// Since when the mouse is tied to one of our windows with no button down.
    held: Option<f64>,
    greeter: Greeter,
    /// What Windows calls the user.
    user: String,
    /// What was heard about the devices last.
    told_devices: Vec<Device>,
    /// When to ask for the graphics card again while drawing goes without it, and how often that was done.
    card_at: f64,
    card_tries: u32,
    /// When the detailed log last said how things stand.
    told: f64,
    dirty: bool,
    /// The last picture whose colour was worked out, and the colour.
    tint: RefCell<Option<(std::sync::Arc<Image>, Option<Rgb>)>>,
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

/// The background the settings ask for.
fn back_of(c: &Config, windows_light: bool) -> Rgb {
    let plain = |light: bool| Rgb(1.0, 1.0, 1.0).mix(Rgb(0.0, 0.0, 0.0), !light as u8 as f32);
    match (c.theme, c.look) {
        (Some(m), _) => m.back.rgb(),
        (_, Look::Black) => plain(false),
        (_, Look::White) => plain(true),
        (_, Look::Windows) => plain(windows_light),
    }
}

fn system_accent() -> Rgb {
    UISettings::new()
        .and_then(|u| u.GetColorValue(UIColorType::Accent))
        .map_or(DEFAULT_ACCENT, |c| Rgb(c.R as f32 / 255.0, c.G as f32 / 255.0, c.B as f32 / 255.0).readable())
}

/// Days since Monday, and minutes since midnight.
fn weekday() -> (usize, u32) {
    let t = unsafe { GetLocalTime() };
    ((t.wDayOfWeek as usize + 6) % 7, t.wHour as u32 * 60 + t.wMinute as u32)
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
fn secs(ms: u32) -> f64 {
    ms as f64 / 1000.0
}

/// A display, its place and its scaling.
pub struct Display {
    /// Windows' name for it, such as `\\\\.\\DISPLAY1`.
    pub name: String,
    pub size: (i32, i32),
    pub main: bool,
    pub monitor: HMONITOR,
}

pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> windows::core::BOOL {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut i as *mut _ as *mut MONITORINFO).as_bool() {
            let r = i.monitorInfo.rcMonitor;
            let n = i.szDevice.iter().position(|c| *c == 0).unwrap_or(i.szDevice.len());
            (*(p.0 as *mut Vec<Display>)).push(Display { name: String::from_utf16_lossy(&i.szDevice[..n]), size: (r.right - r.left, r.bottom - r.top), main: i.monitorInfo.dwFlags & 1 != 0, monitor: m });
        }
        windows::core::BOOL(1)
    }
    let mut v: Vec<Display> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize)); }
    v
}

/// The display with this name, or the main one while that is not connected.
fn display_for(name: &str) -> (HMONITOR, RECT, f32) {
    unsafe {
        let named = if name.is_empty() { None } else { displays().into_iter().find(|d| d.name == name).map(|d| d.monitor) };
        let m = named.unwrap_or_else(|| MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY));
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

/// What belongs to an island at rest: its soft edge, and the flares of a notch. The mouse gets this much of the
/// window, and a pointer further out is beside it. Between two different borders it would come and go for ever.
/// In pixels of the window: left, top, right and bottom.
fn reach(r: Rect, notch: bool, scale: f32) -> (i32, i32, i32, i32) {
    let side = if notch { 10.0 } else { 1.5 };
    let px = |v: f32| (v * scale).round() as i32;
    (px(r.x - side), px(r.y - 1.5), px(r.x + r.w + side), px(r.y + r.h + 1.5))
}

/// Smallest area holding both.
fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y)
}

impl App {
    fn new(hwnd: HWND, g: Gfx, rx: Receiver<Msg>, cfg: Config, path: PathBuf, demo: bool) -> Result<Self> {
        let (monitor, screen, _) = display_for(&cfg.display);
        let (clock, date) = time_strings();
        let accent = system_accent();
        let mut st = Island::default();
        st.days = 7;
        st.welcome = !cfg.welcomed && !demo;
        st.tick(0.0, false);
        let top = if cfg.notch { 0.0 } else { cfg.gap as f32 };
        let windows_light = shell::windows_is_light();
        let back = back_of(&cfg, windows_light);
        let mut app = Self {
            hwnd, g, st, path, stats: None, want: stats::Want::NOTHING, in_use: vec![], noted: 0.0, kept: now(), save: false, rx, ui: None, asking: false, reporting: false, keys: BTreeMap::new(), taken: BTreeSet::new(), menu: None, menu_gone: -1.0, notify: None, media: None, audio: None, devices: None, headset: None, gear: None, updates: None, weather: None, agenda: None, clipboard: None, lyrics: None, screens: None, screens_at: f64::MIN, apps: None, typing: None, bar: None, finder: None, sought: String::new(), pick: Spring::new(0.0, 0.2, 0.12), through: false, covers_at: f64::MIN, read_at: f64::MIN, update: None, check: settings::Check::Not, coming: None, even: (0, 0), held: None, greeter: Greeter::new(greet::FIRST), came: false, met: false, user: shell::user(), leave: Leave::Nothing, monitor, screen, rows: vec![], hits: vec![],
            w: Spring::new(60.0, 0.42, 0.26), h: Spring::new(30.0, 0.40, 0.20), top: Spring::new(top, 0.4, 0.2),
            bubble: Spring::new(0.0, 0.45, 0.25), pod: Spring::new(0.0, 0.8, 0.3), pod_w: Spring::new(34.0, 0.4, 0.1), hangs: true, aside: false, sample: None, installs: None, covers: None, covers_asked: false, quieter: None, quiet: None, quiet_at: f64::MIN, quiet_look: 0.0, content: Spring::new(0.0, 0.30, 0.0), light: Spring::new(0.0, 0.3, 0.0),
            alpha: Spring::new(0.0, 0.5, 0.0), scroll: Spring::new(0.0, 0.25, 0.0), slide: Spring::new(0.0, 0.32, 0.1),
            tone: Spring::new(back.is_light() as u8 as f32, 0.45, 0.0), back, second: accent,
            vol: Spring::new(0.0, 0.22, 0.0), beat: f32::NAN, peak: Default::default(), metering: Default::default(), bars_were: 0, only_bars: false, ghost: (0.0, Rect::default()), lineup: 0, side: 0.0, turned: 0.0, animate: shell::animations(),
            windows_light, panel: None, sliding: None, mode: Mode::Idle, page: Page::Home, accent, accent_to: accent, system_accent: accent, pointer: None, left_at: 0.0, reach: 0.0, hover: Hover::default(), fahrenheit: uses_fahrenheit(),
            active_at: now(), press: None, clock, date, battery: system::battery(), output: None, volume: None, full: false, foreground: 0,
            shift: (0, 0), shift_at: now(), shown: false, lit: true, told: 0.0, told_devices: vec![], card_at: 0.0, card_tries: 0, tint: Default::default(), dirty: true, tick_ms: 0, bars_on: false, place: Default::default(), region: Default::default(), pace: Pace::new(refresh_rate(monitor)), hz: refresh_rate(monitor), demo, cfg,
        };
        app.feel();
        Ok(app)
    }

    /// Movements that don't depend on what the island is doing.
    fn feel(&mut self) {
        let (k, b) = self.cfg.motion.feel();
        self.top.tune(0.4 * k, 0.2 * b);
        self.bubble.tune(0.45 * k, 0.25 * b);
        self.pod.tune(0.8 * k, 0.3 * b);
        self.pod_w.tune(0.4 * k, 0.1 * b);
        self.content.tune(0.30 * k, 0.0);
        self.light.tune(0.3 * k, 0.0);
        self.scroll.tune(0.25 * k, 0.0);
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

    /// What came in, for the detailed log.
    fn trace(&self, e: &Ev) {
        use settings::Ev as P;
        let at = |x: &f32, y: &f32| format!("{x:.0},{y:.0}");
        trace::note(|| match e {
            Ev::Move(..) | Ev::Tick | Ev::Wake | Ev::Char(_) | Ev::Key(..) | Ev::Offer(_, menu::Ev::Move(..) | menu::Ev::Paint) | Ev::Bar(_, bar::Ev::Move(..) | bar::Ev::Paint) | Ev::Panel(P::Move(..) | P::Paint | P::Char(_)) => String::new(),
            Ev::Down(x, y) => format!("island: pressed {} on {}", at(x, y), self.hit((x / self.g.scale, y / self.g.scale)).map_or("nothing".into(), |h| trace::kind(&h.act))),
            Ev::Up(x, y) => format!("island: let go {}", at(x, y)),
            Ev::Leave => "island: pointer left".into(),
            Ev::LostCapture => "island: mouse given back".into(),
            Ev::Wheel(d, _) => format!("island: wheel {d:.1}"),
            Ev::Middle => "island: middle button".into(),
            Ev::Right => "island: right button".into(),
            Ev::Menu => "icon: menu".into(),
            Ev::Deadline => "time is up".into(),
            Ev::Display => "display or settings of Windows changed".into(),
            Ev::Monitors => "displays changed".into(),
            Ev::Colour => "colour of Windows changed".into(),
            Ev::Hardware => "hardware changed".into(),
            Ev::Woke => "PC woke up".into(),
            Ev::Lit(on) => format!("display on: {on}"),
            Ev::Taskbar => "taskbar started".into(),
            Ev::Ending => "Windows wants to close".into(),
            Ev::Hotkey(i) => format!("shortcut {i}"),
            Ev::Unfocused => "island: without the keyboard".into(),
            Ev::Offer(_, menu::Ev::Gone) => "menu: a click elsewhere".into(),
            Ev::Offer(..) => "menu: a button or key".into(),
            Ev::Bar(_, bar::Ev::Gone) => "search bar: without the keyboard".into(),
            Ev::Bar(..) => "search bar: a button".into(),
            Ev::Panel(P::Down(x, y)) => format!("settings: pressed {}", at(x, y)),
            Ev::Panel(P::Up(x, y)) => format!("settings: let go {}", at(x, y)),
            Ev::Panel(P::Leave) => "settings: pointer left".into(),
            Ev::Panel(P::LostCapture) => "settings: mouse given back".into(),
            Ev::Panel(P::Wheel(d)) => format!("settings: wheel {d:.1}"),
            Ev::Panel(P::Key(..)) => "settings: a key".into(),
            Ev::Panel(P::Dpi(_)) => "settings: new scaling".into(),
            Ev::Panel(P::Close) => "settings: close".into(),
        });
    }

    /// Every ten seconds, how things stand, and at once if the mouse is held for nothing.
    /// Whether another window lies over the island.
    fn behind(&self) -> bool {
        unsafe {
            let mut me = RECT::default();
            if GetWindowRect(self.hwnd, &mut me).is_err() {
                return true;
            }
            let (x, y, a) = (me.left, me.top, self.region);
            let (mut h, mut left) = (self.hwnd, 200);
            while let Ok(above) = GetWindow(h, GW_HWNDPREV) {
                let mut r = RECT::default();
                if IsWindowVisible(above).as_bool() && GetWindowRect(above, &mut r).is_ok() && r.left < x + a.2 && r.right > x + a.0 && r.top < y + a.3 && r.bottom > y + a.1 {
                    return true;
                }
                (h, left) = (above, left - 1);
                if left == 0 {
                    return true;
                }
            }
            false
        }
    }

    fn check(&mut self, t: f64) {
        unsafe {
            // Tied to one window with no button down, the mouse would be lost to everything else.
            let held = GetCapture();
            let down = [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
            // A quick click is over before its message is looked at, and must not be taken for that.
            let lost = !held.is_invalid() && !down;
            self.held = lost.then(|| self.held.unwrap_or(t));
            if self.held.is_some_and(|h| t - h > 0.7) {
                self.held = None;
                watch::write(&format!("the mouse was held by {} with no button down", if held == self.hwnd { "the island" } else { "the settings" }));
                let _ = ReleaseCapture();
            }
        }
        if trace::on() && t - self.told > 10.0 {
            self.told = t;
            let (m, n) = shell::holds();
            trace::note(|| format!(
                "state: {:?}, page {:?}, size {:.0}x{:.0}, visible {:.2}, pointer {}, pressed {}, settings {}, full screen {}, display on {}, bars {}, {:.0} Hz, scale {:.2}, {} notifications, {} of {} moving frames late, Windows at {:.0} Hz, {} beats passed, memory {m} MB, handles {n}",
                self.mode, self.page, self.w.pos, self.h.pos, self.alpha.pos, self.pointer.is_some(), self.press.is_some(), self.panel.is_some(), self.full, self.lit, self.bars_on, self.hz, self.g.scale, self.st.notices.len(), self.even.0, self.even.1, clock::windows_rate(), clock::PASSED.load(std::sync::atomic::Ordering::Relaxed)
            ));
            self.even = (0, 0);
        }
    }

    fn wake_up(&mut self) {
        self.active_at = now();
        self.dirty = true;
        if let Some(b) = &mut self.bar {
            b.touch();
        }
    }

    fn on(&mut self, e: Ev) {
        self.trace(&e);
        let s = self.g.scale;
        match e {
            Ev::Move(x, y) => {
                let p = (x / s, y / s);
                // While something moves, the window reaches further than the open island. A pointer out there is
                // not on it: taking it for that set the light going, which made the window larger, without end.
                let r = self.rect();
                if self.st.expanded && self.press.is_none() && self.hit(p).is_none() && {
                    let a = reach(r, self.cfg.notch, s);
                    let (x, y) = (x as i32, y as i32);
                    x < a.0 || y < a.1 || x >= a.2 || y >= a.3
                } {
                    if self.pointer.is_some() {
                        self.on(Ev::Leave);
                    }
                    return;
                }
                if self.pointer.is_none() {
                    unsafe {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut t);
                    }
                }
                (self.pointer, self.reach) = (Some(p), 0.0);
                // The window is a little larger than what can be seen. The bubble beside it is no reason to open the island.
                let on = match self.hit(p) {
                    Some(h) => !matches!(h.act, Act::Updates(_)),
                    None => self.st.expanded || Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0).has(p),
                };
                self.aside = !on;
                self.hover.moved(cursor(), on, now());
                // Reaching for the small volume message opens the full card.
                if matches!(self.st.hud(), Some(Hud::Volume { .. })) && self.mode == Mode::Hud {
                    self.st.show_volume(now());
                }
                if let Some(pr) = &mut self.press {
                    let dx = p.0 - pr.at.0;
                    if dx.abs() > 6.0 {
                        pr.moved = true;
                    }
                    let files = match &pr.act {
                        _ if dx.hypot(p.1 - pr.at.1) < 5.0 => None,
                        Some(Act::File(f)) => Some(vec![f.clone()]),
                        Some(Act::Files) => Some(self.cfg.shelf.clone()),
                        _ => None,
                    };
                    if let Some(f) = files {
                        self.press = None;
                        unsafe { let _ = ReleaseCapture(); }
                        watch::at(watch::DRAG);
                        shelf::drag(self.hwnd, &f);
                        watch::at(watch::EVENTS);
                        self.left_at = now();
                        return self.shelf(); // Some may have moved.
                    }
                    let slide = if let Some(Act::Slide(c, x0, w)) = pr.act { Some((c, (p.0 - x0) / w)) } else { None };
                    if pr.moved && pr.swipe.is_some() {
                        self.sliding = pr.swipe.clone();
                        self.slide.snap(dx);
                    }
                    let dial = if let Some(Act::Dial(id, d, x0, w)) = &pr.act { Some((id.clone(), *d, (p.0 - x0) / w)) } else { None };
                    if let Some((c, v)) = slide {
                        self.set_level(c, v);
                    }
                    if let Some((id, d, v)) = dial {
                        self.set_dial(&id, d, v);
                    }
                }
                self.wake_up();
            }
            Ev::Leave => {
                self.pointer = None;
                self.aside = false;
                self.hover.left();
                self.left_at = now();
                // Open, the island can be narrower than it was. Leave some time to follow it.
                if self.st.expanded && self.hover.stays(cursor()) {
                    self.reach = self.reach.max(now() + FOLLOW);
                }
                self.wake_up();
            }
            Ev::Down(x, y) => {
                self.hover.done(); // Whoever clicks has decided.
                let p = (x / s, y / s);
                let h = self.hit(p).map(|h| (h.act.clone(), h.swipe.clone()));
                let (act, swipe) = h.map_or((None, None), |h| (Some(h.0), h.1));
                if let Some(Act::Slide(c, x0, w)) = act {
                    self.set_level(c, (p.0 - x0) / w);
                } else if let Some(Act::Dial(id, d, x0, w)) = &act {
                    self.set_dial(id, *d, (p.0 - x0) / w);
                }
                self.press = Some(Press { at: p, act, swipe, moved: false });
            }
            Ev::Up(x, y) => {
                let p = (x / s, y / s);
                let Some(pr) = self.press.take() else { return };
                self.let_go(&pr.act);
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
                if let Some(pr) = self.press.take() {
                    self.let_go(&pr.act);
                    self.slide.target = 0.0;
                    self.dirty = true;
                }
            }
            Ev::Wheel(d, shift) => {
                self.hover.done();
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
                    self.scroll.target -= d * if self.st.page == Page::Search { 92.0 } else { 58.0 };
                    self.read_at = now();
                    self.clamp_scroll();
                    if self.st.page == Page::Search {
                        self.pictures();
                    }
                    self.wake_up();
                }
            }
            Ev::Middle => {
                if !self.st.expanded {
                    self.act(Act::Mute(Channel::Out));
                }
            }
            Ev::Right => self.right(),
            Ev::Menu => self.menu(),
            Ev::Tick => self.tick(),
            Ev::Deadline => self.dirty = true,
            Ev::Display => self.display(),
            Ev::Monitors => self.tell_screens(display::Cmd::Look(display::Why::Changed)),
            Ev::Colour => {
                self.system_accent = system_accent();
                self.dirty = true;
            }
            Ev::Hardware => self.look_for_devices(),
            Ev::Panel(e) => {
                if let Some(d) = self.panel.as_mut().and_then(|p| p.on(e)) {
                    self.change(d);
                }
                self.bind_keys();
            }
            Ev::Offer(h, e) => self.offered(h, e),
            Ev::Bar(h, e) => self.barred(h, e),
            Ev::Hotkey(i) => {
                if let Some(h) = Hotkey::ALL.get(i) {
                    self.hotkey(*h);
                }
            }
            Ev::Key(k, ctrl) if self.typing.is_some() => self.key(k, ctrl),
            Ev::Char(c) if self.typing.is_some() => if self.st.search.add(c) {
                self.look(true);
            },
            Ev::Key(..) | Ev::Char(_) => {}
            Ev::Unfocused => if self.bar.is_none() && self.typing.take().is_some() {
                self.st.expanded &= self.st.page != Page::Search;
                self.wake_up();
            },
            Ev::Lit(on) => {
                self.lit = on;
                if let Some(t) = &self.devices {
                    let _ = t.send(devices::Cmd::Dark(!on));
                }
                if let Some(t) = &self.notify {
                    let _ = t.send(notify::Cmd::Dark(!on));
                }
                self.dirty = true;
            }
            Ev::Woke => {
                self.look_for_devices();
                self.tell_screens(display::Cmd::Look(display::Why::Changed));
                self.ask_weather(weather::Cmd::Fresh);
                self.ask_agenda(agenda::Cmd::Fresh);
            }
            Ev::Taskbar => shell::tray(self.hwnd, WM_TRAY, true),
            Ev::Ending => {
                if !self.demo {
                    self.save = false;
                    keep::write(self.path.clone(), self.cfg.text());
                }
                if self.cfg.battery_history {
                    self.keep_history();
                }
            }
            Ev::Wake => {
                while let Ok(m) = self.rx.try_recv() {
                    self.msg(m);
                }
            }
        }
    }

    fn msg(&mut self, m: Msg) {
        let t = now();
        // Whether an app covers the display is asked every second.
        trace::note(|| if matches!(m, Msg::Full(_)) { String::new() } else { format!("news: {}", m.name()) });
        // The same answer as before is nothing to draw.
        match &m {
            Msg::Full(c) if self.place(*c) == (self.full, self.st.gaming) => return self.covers_asked = false,
            Msg::Devices(l) if self.cfg.devices && *l == self.told_devices => return,
            _ => {}
        }
        match m {
            Msg::Notices(list) => {
                self.hush();
                let day = unix() / 86_400;
                for r in list.iter().filter(|r| r.id < SAMPLE_ID || self.demo) {
                    self.save |= self.cfg.apps.met(&r.app_id, &r.app, day);
                }
                let fresh = self.st.sync(list, &self.cfg, t);
                let loud = fresh.iter().filter_map(|id| self.st.notice(*id)).any(|n| n.kind != Kind::Promo);
                if loud && self.cfg.sound && !self.full {
                    shell::chime();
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
                self.look_up();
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
            Msg::Card => {
                if let Err(e) = self.g.rebuild() {
                    shell::log(&format!("the graphics card: {e}"));
                }
            }
            Msg::Installed(r) => self.installed(r),
            Msg::Reported => {
                self.reporting = false;
                self.say("Look through the report, then add it to the page in your browser");
            }
            Msg::Mic(_) if self.sliding_volume(Channel::Mic) => {}
            Msg::Typed(what, answer) => {
                self.asking = false;
                if let Some(s) = answer.map(|s| s.trim().chars().take(if matches!(what, Ask::Calendar) { 2000 } else { 60 }).collect::<String>()).filter(|s| !s.is_empty()) {
                    self.typed(what, s);
                }
            }
            Msg::Mic(l) => self.st.audio.mic = Some(l),
            Msg::Audio(mut a) => {
                // While a slider is held it leads, and what Windows reports is a moment old.
                if let Some(Act::Slide(c, ..)) = self.press.as_ref().and_then(|p| p.act.clone()) {
                    if let (Some(l), Some(m)) = (a.level_mut(c), self.st.audio.level(c)) {
                        *l = m;
                    }
                }
                a.recognise(&self.st.devices.list, &self.cfg.kinds);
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
            Msg::Dragged(on) => {
                self.st.dragged = on;
                self.left_at = t;
                if on && !(self.st.expanded && self.st.page == Page::Shelf) {
                    self.open(Page::Shelf);
                }
            }
            Msg::Dropped(files) => {
                self.st.dragged = false;
                self.left_at = t;
                if add(&mut self.cfg.shelf, files) {
                    self.scroll.target = 0.0;
                    self.shelf();
                }
            }
            Msg::Shelf(seen) => self.st.shelf = items(&self.cfg.shelf, &seen),
            Msg::Stats(r) => self.st.stats.push(r, t),
            Msg::Files(all) => {
                let done = self.st.downloads.sync(if self.cfg.downloads { &all } else { &[] }, t);
                let mut jobs: Vec<Job> = self.st.downloads.active(t).into_iter().map(|d| Job { id: d.file.clone(), name: d.title().into(), source: From::Browser, part: None, got: Some(d.got) }).collect();
                jobs.reverse(); // The last is the one to be named, and that is the fastest.
                // Called off, or paused, unless the file is there now.
                let ends: Vec<_> = self.st.progress.list.iter().filter(|j| j.source == From::Browser && !done.iter().any(|d| d.name == j.name)).map(|j| (j.id.clone(), End::Halted)).collect();
                if !jobs.is_empty() || !ends.is_empty() || !done.is_empty() {
                    self.active_at = t;
                }
                self.st.progress.sync(From::Browser, jobs, &ends, t);
            }
            Msg::Quiet(now, asked) => {
                let first = self.quiet_at == f64::MIN;
                self.quiet_at = t;
                if now.as_deref() == Some(quiet::OFF) && self.cfg.popups_before.is_some() && !asked {
                    if first {
                        // Some PCs forget it when they restart.
                        self.popups(true);
                    } else {
                        // Turned off by hand, and that counts.
                        self.cfg.popups_before = None;
                        self.save = true;
                    }
                }
                if asked && now.is_none() {
                    self.say("Windows didn't allow it. Turn on Do not disturb in its settings");
                    shell::open("ms-settings:notifications".into());
                }
                self.quiet = now;
            }
            Msg::Full(full) => {
                self.covers_asked = false;
                self.covered(self.place(full));
            }
            Msg::Installs(from, list, ends) => {
                trace::note(|| format!("installing: {from:?}, {} under way, {} ended otherwise", list.len(), ends.len()));
                if from == From::FlowIsland {
                    self.coming = list.first().map(|j| (j.name.clone(), j.part));
                    if let Some(p) = &mut self.panel {
                        p.refresh();
                    }
                }
                self.st.progress.sync(from, if self.cfg.progress { list } else { vec![] }, &ends, t);
            }
            Msg::Sensors(list) => {
                self.in_use = list;
                if !self.cfg.sensors {
                    return;
                }
                if let Some(u) = self.st.sensors.sync(self.in_use.clone(), t) {
                    self.st.show_hud(Hud::Sensor(u), t);
                }
                self.active_at = t;
            }
            Msg::Devices(list) => {
                // A reading that was under way when the feature was switched off.
                let list = if self.cfg.devices { list } else { vec![] };
                self.told_devices = list.clone();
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
                    News::NoSuchPlace(_) => {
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
            Msg::Agenda(n) => match n {
                agenda::News::Now(all, known) => {
                    self.st.agenda.set(all);
                    self.st.calendars = known;
                    self.plan();
                    self.meetings(t);
                    if let Some(p) = &mut self.panel {
                        p.refresh();
                    }
                }
                agenda::News::Added => self.say("Added. Its meetings are on the calendar page"),
                agenda::News::Refused(why) => self.say(why),
            },
            Msg::Lyrics(s, f) => if self.st.words.song.as_ref().is_some_and(|o| o.same(&s)) {
                trace::note(|| format!("lyrics: {}", match &f { Found::Timed(v) => format!("{} lines with times", v.len()), Found::Plain(v) => format!("{} lines", v.len()), f => format!("{f:?}") }));
                self.st.words.found = f;
                view::lay_words(&self.g, &mut self.st.words);
                if self.st.page == Page::Lyrics {
                    self.scroll.snap(self.sung());
                }
            },
            Msg::Apps(n) => match n {
                apps::News::All(v) => {
                    self.st.search.apps = v;
                    if self.typing.is_some() {
                        self.look(false);
                    }
                }
                apps::News::Icon(id, i) => { self.st.search.icons.insert(id, i.map(std::sync::Arc::new)); }
            },
            Msg::Find(n) => match n {
                find::News::Windows(v) => if self.typing.is_some() {
                    self.st.search.windows = v;
                    self.look(false);
                },
                // Not for a text that has changed since.
                find::News::Files(q, v) => if self.typing.is_some() && q == self.sought {
                    (self.st.search.files, self.st.search.found_for, self.st.search.busy) = (v, q, false);
                    self.look(false);
                },
                find::News::Icon(p, i) => { self.st.search.icons.insert(p, i.map(std::sync::Arc::new)); }
            },
            Msg::Clip(n) => match n {
                clips::News::New(w) => if self.cfg.clips {
                    self.st.clips.add(w, unix());
                    self.clamp_scroll();
                },
                clips::News::Copied(id) => {
                    self.st.clips.first(id, unix());
                    self.st.expanded = false;
                    self.st.show_hud(Hud::Clipped(true), t);
                }
                clips::News::Busy => self.st.show_hud(Hud::Clipped(false), t),
            },
            Msg::Display(n) => self.screen_news(n, t),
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
                self.check = match news {
                    UpdateNews::UpToDate => settings::Check::Latest,
                    UpdateNews::Failed => settings::Check::Failed,
                    _ => settings::Check::Not,
                };
                // With the settings open, the answer is on their Updates page and not on the island too.
                let there = self.panel.as_mut().map(|p| if asked { p.answer(&news.text()) } else { p.refresh() }).is_some();
                if !there && (asked || matches!(news, UpdateNews::Out(_))) {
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

    fn ask_agenda(&self, c: agenda::Cmd) {
        if let Some(t) = &self.agenda {
            let _ = t.send(c);
        }
    }

    /// What the calendar page lists: the day that was clicked, or what comes next.
    fn plan(&mut self) {
        let u = unix();
        let c = &self.st.calendar;
        let (year, month) = c.month();
        let midnight = |d: Date| agenda::here(crate::core::agenda::days(d) * 86_400);
        let begin = |day: u32| midnight(Date { year, month, day });
        // Noon plus a day is the next day also when the clocks change.
        let end = |day: u32| agenda::here((crate::core::agenda::days(Date { year, month, day }) + 1) * 86_400);
        let last = crate::core::calendar::days_in(year, month);
        let a = &self.st.agenda;
        let busy = if a.list.is_empty() { 0 } else { (1..=last).filter(|d| a.between(begin(*d), end(*d)).next().is_some()).fold(0, |b, d| b | 1 << d) };
        let today = crate::core::agenda::days(c.today);
        let (from, to) = c.picked.map_or((u, u + 14 * 86_400), |d| (begin(d), end(d)));
        let mut all: Vec<Planned> = a.between(from, to).map(|e| {
            let day = agenda::wall(e.start).div_euclid(86_400) - today;
            let time = match (e.all_day, c.picked.is_some() || day <= 0) {
                (true, true) => "All day".into(),
                (false, true) => agenda::clock(e.start),
                (true, _) => agenda::day(e.start, w!("ddd d")),
                (false, _) => format!("{} {}", agenda::day(e.start, if day < 7 { w!("ddd") } else { w!("ddd d") }), agenda::clock(e.start)),
            };
            let now = !e.all_day && e.start <= u && e.end > u;
            Planned { time, title: e.title.clone(), place: e.place.clone(), link: e.link.clone().filter(|_| e.end > u && e.start < u + 86_400), now }
        }).collect();
        let more = all.len().saturating_sub(pages::ENTRIES);
        all.truncate(pages::ENTRIES);
        let c = &mut self.st.calendar;
        if (c.busy, &c.list, c.more) != (busy, &all, more) {
            (c.busy, c.list, c.more) = (busy, all, more);
            self.dirty = true;
        }
    }

    /// Keeps the next meeting up to date, and says when one is near.
    fn meetings(&mut self, t: f64) {
        let u = unix();
        let next = self.st.agenda.meeting(u);
        if next != self.st.meeting {
            if next.as_ref().is_some_and(|m| m.close) && self.st.meeting.as_ref().is_none_or(|m| !m.close) {
                self.active_at = t;
            }
            self.st.meeting = next;
            self.dirty = true;
        }
        if matches!(self.st.hud(), Some(Hud::Meeting(..))) {
            self.dirty = true; // It counts down.
            return; // One after the other.
        }
        // Heard also while it is quiet, so that it doesn't come later.
        let Some((e, stage)) = self.st.agenda.due(u, self.cfg.meeting_ahead) else { return };
        if !self.cfg.meetings || self.st.quiet {
            return;
        }
        trace::note(|| format!("a meeting: {stage:?}"));
        self.st.show_hud(Hud::Meeting(e, stage), t);
        self.active_at = t;
        if self.cfg.sound && !self.full {
            shell::chime();
        }
        self.dirty = true;
    }

    fn ask(&mut self, what: Ask) {
        let Some(ui) = self.ui.clone().filter(|_| !self.asking) else { return };
        let (title, question, old) = match what {
            Ask::Place => ("Weather", "Town or city:", self.cfg.place.as_ref().map_or("", |p| &p.name)),
            Ask::Name => ("Greeting", "What should I call you?", self.cfg.name.as_str()),
            Ask::Calendar => ("Calendar", "Its link, or the place of its .ics file:", ""),
            Ask::Person => ("Quiet hours", "Name, as it stands in notifications:", ""),
            Ask::Profile(i) => ("Sound profile", "Name:", self.cfg.profiles.get(i).map_or("", |p| &p.name)),
        };
        let old = old.to_string();
        self.asking = true;
        // On a thread of its own, or the island and its settings would stand still until the answer.
        std::thread::spawn(move || ui.send(Msg::Typed(what, ask::line(title, question, &old))));
    }

    fn typed(&mut self, what: Ask, s: String) {
        let before = self.cfg.clone();
        match what {
            Ask::Place => {
                (self.st.no_weather, self.st.weather) = (None, None);
                self.ask_weather(weather::Cmd::Find(s));
                if !self.cfg.weather() {
                    self.cfg.items.set(Thing::Weather, Thing::Weather.on());
                }
                self.save = true;
                return self.open(Page::Weather);
            }
            Ask::Calendar => {
                self.say("Reading it…");
                return self.ask_agenda(agenda::Cmd::Add(s));
            }
            Ask::Name => self.cfg.name = s,
            Ask::Person => {
                let p = &mut self.cfg.quiet.people;
                if !p.contains(&s) && p.len() < MAX_PEOPLE {
                    p.push(s);
                }
            }
            Ask::Profile(i) => {
                if let Some(p) = self.cfg.profiles.get_mut(i) {
                    p.name = s;
                }
            }
        }
        self.follow(before);
    }

    /// Finds out whether it is time to be quiet.
    fn hush(&mut self) {
        let (day, minute) = weekday();
        let q = self.cfg.quiet.at(day, minute) || self.st.gaming && self.cfg.game_quiet;
        if std::mem::replace(&mut self.st.quiet, q) != q {
            self.dirty = true;
            if let Some(p) = &mut self.panel {
                p.refresh();
            }
        }
    }

    fn toggle_quiet(&mut self) {
        let before = self.cfg.clone();
        let (day, minute) = weekday();
        self.cfg.quiet.toggle(day, minute);
        self.follow(before);
    }

    /// Asks Windows for the shortcuts in use, or gives them back.
    fn bind_keys(&mut self) {
        // While a new one is being typed, the old ones must reach the settings window.
        let want = if self.panel.as_ref().is_some_and(|p| p.recording()) { BTreeMap::new() } else { self.cfg.keys.live() };
        if self.keys == want {
            return;
        }
        self.taken.clear();
        for (i, h) in Hotkey::ALL.iter().enumerate() {
            if self.keys.contains_key(h) {
                unsafe { let _ = UnregisterHotKey(Some(self.hwnd), i as i32); }
            }
        }
        self.keys = want;
        for (i, h) in Hotkey::ALL.iter().enumerate() {
            let Some(c) = self.keys.get(h) else { continue };
            let mut m = MOD_NOREPEAT;
            for (on, k) in [(c.ctrl, MOD_CONTROL), (c.alt, MOD_ALT), (c.shift, MOD_SHIFT), (c.win, MOD_WIN)] {
                if on {
                    m |= k;
                }
            }
            if let Err(e) = unsafe { RegisterHotKey(Some(self.hwnd), i as i32, m, c.key as u32) } {
                shell::log(&format!("shortcut {c} refused: {e}"));
                self.taken.insert(*h);
            }
        }
        if let Some(p) = &mut self.panel {
            p.refresh();
        }
    }

    fn hotkey(&mut self, h: Hotkey) {
        let t = now();
        let shown = self.st.peeked().map(|n| (n.raw.id, n.code.clone()));
        match h {
            Hotkey::Island if !self.full => {
                self.act(Act::Toggle);
                self.foreground = unsafe { GetForegroundWindow() }.0 as isize;
                self.left_at = t + KEY_OPEN; // There is no pointer to keep it open.
            }
            Hotkey::Open => match shown {
                Some((_, Some(code))) => self.act(Act::Copy(code)),
                Some((id, _)) => self.act(Act::Open(id)),
                None => {}
            },
            Hotkey::Clipboard if !self.full => {
                if self.st.expanded && self.st.page == Page::Clips {
                    return self.act(Act::Toggle);
                }
                self.open(Page::Clips);
                self.foreground = unsafe { GetForegroundWindow() }.0 as isize;
                self.left_at = t + KEY_OPEN;
            }
            Hotkey::Search if !self.full => {
                if self.typing.is_some() && self.bar.is_some() {
                    return self.leave_search();
                }
                if self.typing.is_some() {
                    return self.act(Act::Toggle);
                }
                self.act(Act::Search);
            }
            Hotkey::Brighter => self.step_light(0.1),
            Hotkey::Darker => self.step_light(-0.1),
            Hotkey::NightLight => {
                self.night_light();
                if let Some(n) = self.st.screens.night {
                    self.st.show_hud(Hud::NightLight(n.on), t);
                }
            }
            Hotkey::Dismiss => if let Some((id, _)) = shown {
                self.act(Act::Dismiss(vec![id]));
            },
            Hotkey::Mic => {
                self.act(Act::Mute(Channel::Mic));
                if let Some(l) = self.st.audio.mic {
                    self.st.show_hud(Hud::Mic(l.muted), t);
                }
            }
            Hotkey::Output => if let Some(id) = self.st.audio.step_output(1).map(|e| e.id.clone()) {
                self.act(Act::UseSound(id));
            },
            Hotkey::Profile => if let Some(i) = self.st.audio.next_profile(&self.cfg.profiles) {
                self.act(Act::Profile(i));
            },
            Hotkey::Quiet => {
                self.toggle_quiet();
                self.st.show_hud(Hud::Quiet(self.st.quiet), t);
            }
            _ => {}
        }
        self.wake_up();
    }

    /// Says hello or something new when it is time and nothing else goes on. `show` is a look at it now.
    fn greet(&mut self, t: f64, show: bool) {
        if !show && !self.cfg.greet {
            return;
        }
        if self.st.calendar.long.is_empty() {
            self.turn_calendar(0);
        }
        let list: Vec<&Device> = self.st.devices.present().filter(|d| !d.charging).collect();
        let low = list.into_iter().filter(|d| d.battery.is_some()).min_by_key(|d| d.battery);
        let battery = low.map(|d| (d.name.clone(), d.battery.unwrap_or(0), self.st.history.left(d).map(crate::core::history::span)));
        let now = unsafe { GetLocalTime() };
        let midnight = (agenda::wall(unix()).div_euclid(86_400) + 1) * 86_400;
        let meeting = self.st.agenda.next(unix()).filter(|e| agenda::wall(e.start) < midnight).map(|e| (e.title.clone(), format!("{}, {}", agenda::clock(e.start), crate::core::agenda::until(e.start, unix()))));
        let f = Facts {
            now: t, unix: unix(), day: now.wYear as i64 * 400 + now.wMonth as i64 * 31 + now.wDay as i64, minute: now.wHour as u32 * 60 + now.wMinute as u32,
            name: if self.cfg.name.is_empty() { &self.user } else { &self.cfg.name }, date: &self.st.calendar.long,
            fahrenheit: self.fahrenheit(), twelve: self.clock.ends_with('M'), weather: self.st.weather.as_ref(), battery, meeting, waiting: self.st.notices.len(), idle: shell::idle(),
        };
        let lines = if show {
            self.greeter.sample(&f)
        } else {
            let free = self.st.mode(t) == Mode::Idle && !self.st.expanded && !self.full && self.lit && !self.st.quiet && self.pointer.is_none() && self.menu.is_none()
                && self.st.sensors.list.is_empty() && !self.st.progress.busy() && self.st.downloads.active(t).is_empty();
            // The weather may come after the rest, as the network does.
            let late = if free || self.st.brief.is_some() { self.greeter.late(&f) } else { vec![] };
            if let (Some(b), false) = (&mut self.st.brief, late.is_empty()) {
                return b.lines.extend(late);
            }
            if late.is_empty() { self.greeter.next(self.cfg.greet_every, free, &f).unwrap_or_default() } else { late }
        };
        if let Some(b) = Brief::new(lines, t) {
            (self.st.expanded, self.st.brief) = (false, Some(b));
            self.wake_up();
        }
    }

    /// Brings the calendar up to date, or moves it.
    fn turn_calendar(&mut self, away: i32) {
        let t = unsafe { GetLocalTime() };
        let c = &mut self.st.calendar;
        let today = Date { year: t.wYear as i32, month: t.wMonth as u32, day: t.wDay as u32 };
        let away = away.clamp(-2400, 2400);
        if c.today == today && c.away == away && !c.names.is_empty() {
            return self.plan(); // The time has gone on.
        }
        c.picked = None;
        (c.today, c.away) = (today, away);
        c.first = locale_number(LOCALE_IFIRSTDAYOFWEEK).min(6);
        c.long = date_words(today, PCWSTR::null());
        let (year, month) = c.month();
        c.title = date_words(Date { year, month, day: 1 }, w!("MMMM yyyy"));
        // The first of June 2026 was a Monday.
        c.names = (1..=7).map(|day| date_words(Date { year: 2026, month: 6, day }, w!("ddd"))).collect();
        self.dirty = true;
        self.plan();
    }

    fn look_for_devices(&self) {
        if let Some(t) = &self.devices {
            let _ = t.send(devices::Cmd::Changed);
        }
    }

    /// The user says what a sound device is. Saying the same as the guess leaves it to the guess again.
    fn correct(&mut self, name: &str, k: Class) {
        let Some(e) = self.st.audio.outputs.iter().find(|e| e.name == name) else { return };
        if e.guess == k { self.cfg.kinds.remove(&name.to_lowercase()) } else { self.cfg.kinds.insert(name.to_lowercase(), k) };
        self.st.audio.recognise(&self.st.devices.list, &self.cfg.kinds);
        (self.save, self.dirty) = (true, true);
    }

    fn device_news(&mut self, list: Vec<Device>, t: f64) {
        // One message at a time; the last is the most important.
        let mut news = self.st.devices.sync(list, self.cfg.low_battery);
        news.sort_by_key(|e| match e {
            Event::Disconnected(_) => 0,
            Event::Connected(_) => 1,
            Event::Low(_) => 2,
            Event::Empty(_) => 3,
        });
        self.st.audio.recognise(&self.st.devices.list, &self.cfg.kinds);
        for e in news {
            let hud = match e {
                Event::Connected(d) if self.cfg.connect_alerts => Hud::Device(DeviceNews::Connected, d),
                Event::Disconnected(d) if self.cfg.connect_alerts => Hud::Device(DeviceNews::Disconnected, d),
                Event::Low(d) => Hud::Device(DeviceNews::Low, d),
                Event::Empty(d) => Hud::Device(DeviceNews::Empty, d),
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
        trace::note(|| format!("does {}", trace::kind(&a)));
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
            Act::Settings => self.open_settings(),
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
                    self.leave_search();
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
            Act::Nothing | Act::Seek(..) | Act::Slide(..) | Act::Dial(..) => {}
            Act::NightLight => self.night_light(),
            Act::Screen(id) => {
                self.tell_screens(display::Cmd::More(id.clone()));
                self.st.screens.open = id;
                self.go(Page::Screen);
            }
            Act::Rate(id, hz) => self.set_rate(&id, hz),
            Act::KeepRate(keep) => self.keep_rate(keep),
            Act::Choose(id, d, v) => self.choose(id, d, v),
            Act::Hdr(id) => {
                if let Some(d) = self.st.screens.get_mut(&id) {
                    let on = d.hdr != Some(true);
                    d.hdr = d.hdr.map(|_| on);
                    self.tell_screens(display::Cmd::Hdr(id, on));
                }
            }
            Act::Mute(c) => {
                if let Some(l) = self.st.audio.level_mut(c) {
                    l.muted ^= true;
                    let on = l.muted;
                    self.sound(audio::Cmd::Mute(c, on));
                }
            }
            Act::Kind(id) => {
                let Some(e) = self.st.audio.outputs.iter().find(|e| e.id == id) else { return };
                let at = KINDS.iter().position(|k| k.1 == e.kind).map_or(0, |n| (n + 1) % KINDS.len());
                let name = e.name.clone();
                self.correct(&name, KINDS[at].1);
            }
            Act::UseSound(id) => {
                for list in [&mut self.st.audio.outputs, &mut self.st.audio.inputs] {
                    if list.iter().any(|e| e.id == id) {
                        list.iter_mut().for_each(|e| e.default = e.id == id);
                    }
                }
                self.sound(audio::Cmd::Use(id));
            }
            Act::Profile(i) => {
                let Some(p) = self.cfg.profiles.get(i) else { return };
                let (out, mic) = self.st.audio.devices_of(p);
                let (out, mic) = (out.map(|e| e.id.clone()), mic.map(|e| e.id.clone()));
                let name = if (&out, &mic) == (&None, &None) { format!("{} isn't connected", p.name) } else { p.name.clone() };
                if out.is_some() {
                    self.output = out.clone(); // One message is enough, with the profile's name.
                }
                for id in out.into_iter().chain(mic) {
                    self.act(Act::UseSound(id));
                }
                if !self.st.expanded {
                    self.st.show_hud(Hud::Output(name), t);
                }
            }
            Act::Quiet => self.toggle_quiet(),
            Act::Page(p) => self.go(p),
            // Without open on hover, the first click opens the whole island to choose from.
            Act::Show(p) => self.open(if self.cfg.hover { p } else { Page::Home }),
            Act::Month(0) => self.turn_calendar(0),
            Act::Month(n) => self.turn_calendar(self.st.calendar.away + n),
            Act::Day(d) => {
                let c = &mut self.st.calendar;
                c.picked = if c.picked == Some(d) { None } else { Some(d) };
                self.plan();
            }
            Act::Join(u) => {
                self.st.close_hud();
                self.st.expanded = false;
                if crate::core::agenda::joins(&u) {
                    shell::open(u);
                }
            }
            Act::Calendars => {
                self.open_settings();
                if let Some(p) = &mut self.panel {
                    p.turn(Tab::Calendar);
                }
                self.st.expanded = false;
            }
            Act::ChoosePlace => self.ask(Ask::Place),
            Act::Link(u) => shell::open(u.into()),
            Act::OnIsland(id) => {
                if !self.cfg.hidden_devices.remove(&id) {
                    self.cfg.hidden_devices.insert(id);
                }
                self.save = true;
            }
            Act::Headset(id) => self.open_headset(id),
            Act::Battery(id) => {
                self.st.battery = Some(id);
                self.go(Page::Battery);
            }
            Act::Days(n) => self.st.days = n,
            Act::Wish(s) => {
                if let Some((_, Status::Ready(state))) = &mut self.st.headset {
                    state.expect(s); // Shown at once. The headset confirms or corrects it.
                }
                if self.st.headset_device().is_some_and(|d| d.gear.is_some()) {
                    self.tell_gear(gear::Cmd::Set(s));
                } else {
                    self.tell_headset(headset::Cmd::Set(s));
                }
            }
            Act::Timer(m) => {
                self.st.timer_len = m as f64 * 60.0;
                self.st.timer_end = Some(t + self.st.timer_len);
            }
            Act::Updates(from) => match from {
                From::Store => shell::open("ms-windows-store://downloadsandupdates".into()),
                From::Windows => shell::open("ms-settings:windowsupdate".into()),
                From::FlowIsland => {
                    self.open_settings();
                    if let Some(p) = &mut self.panel {
                        p.turn(settings::Tab::About);
                    }
                }
                From::Browser | From::Sample => {}
            },
            Act::CancelTimer => self.st.timer_end = None,
            Act::ClearAll => {
                let ids: Vec<u32> = self.st.notices.iter().map(|n| n.raw.id).collect();
                self.dismiss(&ids);
            }
            Act::Group(id) => self.st.open_group = Some(id),
            Act::FixAccess => shell::open("ms-settings:privacy-notifications".into()),
            Act::File(p) => shell::open(p),
            Act::Files => {} // Only for dragging.
            Act::Unshelve(p) => {
                self.cfg.shelf.retain(|s| *s != p);
                self.shelf();
            }
            Act::ClearShelf => {
                self.cfg.shelf.clear();
                self.shelf();
            }
            Act::Clip(id) => {
                if let (Some(c), Some(k)) = (self.st.clips.get(id), &self.clipboard) {
                    k.send(clips::Cmd::Copy(id, c.what.clone()));
                }
            }
            Act::DropClip(id) => {
                self.st.clips.drop(id);
                self.clamp_scroll();
            }
            Act::Search => self.search(),
            Act::Take(i) => self.take(i, false),
            Act::TakeAlso(i) => self.take(i, true),
            Act::CopyHit => self.key(VK_C, true),
            Act::Unfold => if let Some(b) = &mut self.bar {
                b.unfolded = true;
                self.look(false);
            },
            Act::Only(o) => {
                self.st.search.only = o;
                self.look(true);
            }
            Act::Keys => {
                self.leave_search();
                self.open_settings();
                if let Some(p) = &mut self.panel {
                    p.turn(Tab::Keys);
                }
            }
            Act::SeekTo(p) => {
                if let Some(m) = self.st.media.as_ref().filter(|m| m.duration > 0.0) {
                    let f = (p / m.duration) as f32;
                    self.seek(f);
                    self.read_at = f64::MIN;
                }
            }
            Act::Lyrics => {
                self.change(Do::Lyrics(Show::Island));
                self.look_up();
            }
            Act::ClearClips => self.st.clips = Default::default(),
            Act::Reveal(name) => {
                if let Some(d) = downloads::folder() {
                    if name.is_empty() { shell::open(d.to_string_lossy().into_owned()) } else { shell::reveal(d.join(name)) }
                }
            }
            Act::SetUp => {
                self.popups(true);
                self.act(Act::WelcomeDone);
            }
            Act::WelcomeDone => {
                self.st.welcome = false;
                self.cfg.welcomed = true;
                self.ask_weather(weather::Cmd::Want(self.cfg.weather(), self.cfg.place.clone()));
                self.save = true;
            }
        }
        self.wake_up();
    }

    /// Shows the files on the shelf and looks at them again.
    fn shelf(&mut self) {
        self.save = true;
        self.st.shelf = items(&self.cfg.shelf, &self.st.shelf);
        if let Some(ui) = self.ui.clone().filter(|_| !self.demo && !self.st.shelf.is_empty()) {
            shelf::look(ui, self.st.shelf.clone());
        }
    }

    fn tell_headset(&self, c: headset::Cmd) {
        if let Some(t) = &self.headset {
            let _ = t.send(c);
        }
    }

    fn tell_gear(&self, c: gear::Cmd) {
        if let Some(t) = &self.gear {
            let _ = t.send(c);
        }
    }

    fn tell_screens(&self, c: display::Cmd) {
        if let Some(t) = &self.screens {
            let _ = t.send(c);
        }
    }

    /// Looks at the displays again, as their own buttons and Windows' settings change them too.
    fn look_at_screens(&mut self, why: display::Why) {
        let t = now();
        self.tell_screens(display::Cmd::NightLook);
        if t - self.screens_at > 30.0 {
            self.screens_at = t;
            self.tell_screens(display::Cmd::Look(why));
        }
    }

    /// Starts or ends the thread that talks to them.
    fn start_screens(&mut self) {
        self.screens = self.ui.clone().filter(|_| self.cfg.screens && !self.demo).map(display::start);
        // The clock starts with the program, so nothing was touched long before zero.
        self.st.screens = crate::core::display::Displays { touched: f64::MIN, ..Default::default() };
        self.screens_at = f64::MIN;
        self.look_at_screens(display::Why::Started);
    }

    fn screen_news(&mut self, n: display::News, t: f64) {
        let s = &mut self.st.screens;
        match n {
            display::News::Found(l) => {
                s.take(l, t);
                if self.st.page == Page::Screen && s.opened().is_none() {
                    self.go(Page::Screens);
                }
            }
            display::News::More(d) => {
                let fresh = t - s.touched > 2.0;
                if let Some(o) = s.get_mut(&d.id) {
                    let old = std::mem::replace(o, d);
                    if !fresh {
                        o.levels.extend(old.levels);
                    }
                }
            }
            display::News::Night(n) => if t - s.touched > 1.0 { s.night = n },
            display::News::Refused(id, d, v, now) => {
                s.refused.push((id.clone(), d, v));
                s.trouble = Some("The monitor stayed as it was, so it may not have that one");
                if let Some(l) = s.get_mut(&id).and_then(|o| o.levels.get_mut(&d)) {
                    l.now = now;
                }
            }
            display::News::Rate(ok) => if !ok {
                if let Some(x) = s.trial.take() {
                    if let Some(d) = s.get_mut(&x.id) {
                        d.hz = x.before;
                    }
                }
                s.trouble = Some("Windows didn't accept that refresh rate");
                self.tell_screens(display::Cmd::Look(display::Why::Opened));
            }
        }
        self.clamp_scroll();
    }

    /// Sets a slider of this display, or of those the open island is for.
    fn set_dial(&mut self, id: &str, what: Shine, part: f32) {
        let part = part.clamp(0.0, 1.0);
        self.st.screens.touched = now();
        if what == Shine::Warmth {
            if let Some(n) = &mut self.st.screens.night {
                n.warmth = part;
            }
            return self.tell_screens(display::Cmd::Warmth(part, true));
        }
        let ids: Vec<String> = if id.is_empty() { self.st.screens.lit(self.cfg.light_all, &self.cfg.display).iter().map(|d| d.id.clone()).collect() } else { vec![id.into()] };
        for id in ids {
            let Some(l) = self.st.screens.get_mut(&id).and_then(|d| d.levels.get_mut(&what)) else { continue };
            let to = if what == Shine::White { Lit { now: crate::core::display::white(part), ..*l } } else { l.at(part) };
            if std::mem::replace(l, to) != to {
                self.tell_screens(display::Cmd::Set(id, what, to.now));
            }
        }
    }

    /// The slider for the night light shows its work while it is held, and then has to end that.
    fn let_go(&mut self, a: &Option<Act>) {
        if let (Some(Act::Dial(_, Shine::Warmth, ..)), Some(n)) = (a, self.st.screens.night) {
            self.tell_screens(display::Cmd::Warmth(n.warmth, false));
        }
    }

    /// Makes the displays brighter or darker by this much, and shows it.
    fn step_light(&mut self, by: f32) {
        let Some(p) = self.st.screens.lit(self.cfg.light_all, &self.cfg.display).first().and_then(|d| d.light()) else { return };
        let to = ((p + by) * 20.0).round() / 20.0;
        self.set_dial("", Shine::Brightness, to);
        if !self.st.expanded {
            self.st.show_hud(Hud::Light(to.clamp(0.0, 1.0)), now());
        }
    }

    fn night_light(&mut self) {
        let Some(n) = &mut self.st.screens.night else { return };
        n.on ^= true;
        let on = n.on;
        self.st.screens.touched = now();
        self.tell_screens(display::Cmd::Night(on));
        self.clamp_scroll();
    }

    /// A new refresh rate. One that was never used here goes back by itself unless it is kept.
    fn set_rate(&mut self, id: &str, hz: u32) {
        let s = &mut self.st.screens;
        if s.trial.as_ref().is_some_and(|x| x.id != id) {
            self.keep_rate(false);
        }
        let s = &mut self.st.screens;
        let Some(d) = s.get_mut(id).filter(|d| d.hz != hz) else { return };
        let (gdi, known, before) = (d.gdi.clone(), self.cfg.rates.contains(&d.key(hz)), d.hz);
        d.hz = hz;
        let before = s.trial.as_ref().map_or(before, |x| x.before);
        s.trouble = None;
        s.trial = (!known && hz != before).then(|| Trial { id: id.into(), before, hz, until: now() + TRIAL });
        self.scroll.target = 0.0;
        self.tell_screens(display::Cmd::Rate(gdi, hz, known));
    }

    fn keep_rate(&mut self, keep: bool) {
        let s = &mut self.st.screens;
        let Some(x) = s.trial.take() else { return };
        let Some(d) = s.get_mut(&x.id) else { return };
        let hz = if keep { x.hz } else { x.before };
        d.hz = hz;
        if keep {
            self.cfg.rates.extend([d.key(x.hz), d.key(x.before)]);
            self.save = true;
        }
        let gdi = d.gdi.clone();
        self.tell_screens(display::Cmd::Rate(gdi, hz, keep));
        self.clamp_scroll();
    }

    fn choose(&mut self, id: String, what: Shine, v: u32) {
        let t = now();
        let s = &mut self.st.screens;
        s.trouble = None;
        if what == Shine::Input && !s.sure.take().is_some_and(|x| x.0 == v && t < x.1) {
            // The picture of this PC goes away with it, so once more.
            s.sure = Some((v, t + 4.0));
            return;
        }
        if let Some(l) = s.get_mut(&id).and_then(|d| d.levels.get_mut(&what)) {
            l.now = v;
        }
        self.tell_screens(display::Cmd::Set(id, what, v));
    }

    fn open_headset(&mut self, id: String) {
        let Some(d) = self.st.devices.present().find(|d| d.id == id && d.controls()).cloned() else { return };
        let status = if self.demo { Status::Ready(if d.gear.is_some() { sample_mouse() } else { sample_headset() }) } else { Status::Connecting };
        // Coming straight back to it: keep what is known, since the connection is still there.
        if !matches!(&self.st.headset, Some((old, Status::Ready(_))) if *old == id) {
            self.st.headset = Some((id.clone(), status));
        }
        // One at a time: the other kind lets go of what it had.
        match (d.gear, d.brand) {
            (Some(gear), _) => {
                self.tell_headset(headset::Cmd::Close);
                self.tell_gear(gear::Cmd::Open { id, name: d.name, gear });
            }
            (_, Some(brand)) => {
                self.tell_gear(gear::Cmd::Close);
                self.tell_headset(headset::Cmd::Open { id, name: d.name, brand });
            }
            _ => {}
        }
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
        if matches!(p, Page::Home | Page::Screens) {
            self.st.screens.trouble = None;
            self.look_at_screens(display::Why::Opened);
        }
        if p == Page::Shelf && !self.st.shelf.is_empty() {
            self.shelf();
        }
        self.turn_calendar(0); // The weather page needs the names of the days, too.
        if p == Page::Weather {
            self.ask_weather(weather::Cmd::Fresh);
        }
        if p == Page::Calendar {
            self.st.calendar.picked = None;
            self.plan();
            self.ask_agenda(agenda::Cmd::Fresh);
        }
        self.scroll.snap(0.0);
        if p == Page::Lyrics {
            self.read_at = f64::MIN;
            self.look_up();
            self.scroll.snap(self.sung());
        }
    }

    /// Opens the search and takes the keyboard.
    fn search(&mut self) {
        if self.full || self.st.welcome {
            return;
        }
        let s = &mut self.st.search;
        s.clear();
        s.windows.clear();
        s.without.clear();
        if self.st.screens.list.is_empty() {
            s.without.extend([Todo::Displays, Todo::Brighter, Todo::Darker]);
        }
        if self.st.screens.night.is_none() {
            s.without.push(Todo::NightLight);
        }
        s.clips = self.st.clips.list.iter().filter(|c| matches!(c.what, What::Text(_))).map(|c| (c.id, c.what.line())).collect();
        if s.icons.len() > 160 {
            s.icons.clear();
        }
        self.sought.clear();
        self.pick.snap(0.0);
        if self.cfg.search_in == Spot::Middle {
            self.open_bar();
        } else {
            self.bar = None;
        }
        if self.bar.is_none() {
            self.open(Page::Search);
        }
        if let (None, Some(ui)) = (&self.apps, &self.ui) {
            self.apps = Some(apps::start(ui.clone()));
        }
        if let (None, Some(ui)) = (&self.finder, &self.ui) {
            self.finder = Some(find::start(ui.clone()));
        }
        if let Some(t) = &self.apps {
            let _ = t.send(apps::Cmd::List);
        }
        if let Some(t) = &self.finder {
            let _ = t.send(find::Cmd::Windows);
        }
        let (before, to) = (unsafe { GetForegroundWindow() }, self.typist());
        let ours = before == to || unsafe { SetForegroundWindow(to) }.as_bool();
        trace::note(|| format!("search: {}", if ours { "has the keyboard" } else { "without the keyboard" }));
        self.foreground = unsafe { GetForegroundWindow() }.0 as isize;
        self.typing = Some(if before == self.hwnd || before == to { HWND::default() } else { before });
        self.look(true);
    }

    /// The search bar, new or the one that was just leaving. Without one the search opens on the island.
    fn open_bar(&mut self) {
        self.st.expanded = false;
        if let Some(b) = &mut self.bar {
            return b.again(now());
        }
        let from = now();
        match Bar::open(self.g.direct(), self.cfg.scale_percent as f32 / 100.0, from) {
            Ok(b) => self.bar = Some(Box::new(b)),
            Err(e) => shell::log(&format!("no search bar, so the search is on the island: {e}")),
        }
        trace::note(|| format!("search bar: made in {:.0} ms", 1000.0 * (now() - from)));
    }

    /// The window the search is typed into.
    fn typist(&self) -> HWND {
        self.bar.as_ref().map_or(self.hwnd, |b| b.hwnd)
    }

    /// Something can be typed.
    fn searching(&self) -> bool {
        self.bar.as_ref().map_or(self.st.expanded && self.st.page == Page::Search, |b| b.is_open())
    }

    /// Closes the search, wherever it is.
    fn leave_search(&mut self) {
        match &mut self.bar {
            Some(b) => b.close(),
            None => self.st.expanded &= self.st.page != Page::Search,
        }
        self.wake_up();
    }

    fn barred(&mut self, h: isize, e: bar::Ev) {
        let Some(b) = self.bar.as_mut().filter(|b| b.is(h)) else { return };
        if matches!(e, bar::Ev::Gone) {
            if b.is_open() {
                self.typing = None; // Who has the keyboard now keeps it.
                self.leave_search();
            }
            return;
        }
        let wheel = matches!(e, bar::Ev::Wheel(_));
        let act = b.on(e, &self.st);
        if !b.is_open() {
            self.dirty = true; // For the keyboard to go back.
        }
        if let Some(a) = act {
            self.act(a);
        }
        if wheel {
            self.pictures();
        }
    }

    fn draw_bar(&mut self, dt: f32) {
        let look = Style { pal: self.palette(), feel: self.cfg.motion.feel(), animate: self.animate };
        let Some(b) = &mut self.bar else { return };
        b.draw(&self.st, &self.cfg, &look, dt, now());
        if b.gone() {
            self.bar = None;
            self.dirty = true;
        }
    }

    /// Where the list of results is, and the mark on the chosen one.
    fn marks(&mut self) -> (&mut Spring, &mut Spring) {
        match &mut self.bar {
            Some(b) => (&mut b.scroll, &mut b.pick),
            None => (&mut self.scroll, &mut self.pick),
        }
    }

    /// Looks for what is typed, and for the files and pictures that go with it. Not `typed`: only
    /// more was found for the same text.
    fn look(&mut self, typed: bool) {
        let t = now();
        if typed {
            self.st.search.since = t;
            self.marks().0.target = 0.0;
            let want = self.st.search.wants_files().map(String::from);
            match want {
                None => {
                    self.st.search.files.clear();
                    (self.st.search.busy, self.sought) = (false, String::new());
                }
                Some(q) if q != self.sought => if let Some(t) = &self.finder {
                    self.st.search.busy = t.send(find::Cmd::Files(q.clone())).is_ok();
                    self.sought = q;
                },
                _ => {}
            }
        }
        self.st.search.look(&self.cfg.used, typed, t);
        self.pictures();
        self.marks().1.target = self.st.search.at as f32;
        self.wake_up();
    }

    /// Asks for the pictures of the results in view.
    fn pictures(&mut self) {
        let top = (self.marks().0.target / pages::HIT_H) as usize;
        let s = &mut self.st.search;
        let mut others = vec![];
        for h in s.hits.iter().skip(top).take(pages::IN_VIEW + 1) {
            match h {
                search::Hit::App(a) => if let Some(t) = &self.apps {
                    if !s.icons.contains_key(&a.id) {
                        s.icons.insert(a.id.clone(), None);
                        let _ = t.send(apps::Cmd::Icon(a.id.clone()));
                    }
                },
                search::Hit::File(File { path: p, .. }) | search::Hit::Window(search::Window { icon: p, .. }) if !p.is_empty() && !s.icons.contains_key(p) => others.push(p.clone()),
                _ => {}
            }
        }
        if let (Some(t), false) = (&self.finder, others.is_empty()) {
            let _ = t.send(find::Cmd::Icons(others));
        }
    }

    fn key(&mut self, k: VIRTUAL_KEY, ctrl: bool) {
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        if k == VK_ESCAPE {
            return self.leave_search();
        }
        if let Some(b) = &mut self.bar {
            // Nothing shows below the field yet, so nothing can be chosen or opened either.
            if b.folded(&self.st) && (matches!(k, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_RETURN | VK_TAB) || ctrl && k == VK_C) {
                b.unfolded = true;
                if k != VK_TAB {
                    return self.look(false);
                }
            }
        }
        let s = &mut self.st.search;
        let mut typed = true;
        match k {
            VK_BACK => s.back(ctrl),
            VK_DELETE => s.delete(ctrl),
            VK_V if ctrl => shell::paste(self.hwnd).unwrap_or_default().chars().for_each(|c| { s.add(c); }),
            VK_TAB => s.turn(if shift { -1 } else { 1 }),
            VK_RIGHT if !ctrl && s.complete() => {}
            _ => typed = false,
        }
        if typed {
            return self.look(true);
        }
        match k {
            VK_LEFT => s.left(ctrl),
            VK_RIGHT => s.right(ctrl),
            VK_HOME => s.jump(false),
            VK_END => s.jump(true),
            VK_A if ctrl => s.mark(),
            VK_C if ctrl => {
                let c = if s.marked { Some(s.text.clone()) } else { s.hits.get(s.at).and_then(|h| h.copies()).map(String::from) };
                if let Some(c) = c {
                    self.act(Act::Copy(c));
                }
            }
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT => {
                let (at, last) = (s.at as isize, s.hits.len() as isize - 1);
                let page = pages::IN_VIEW as isize - 1;
                s.step(match k {
                    VK_UP => -1,
                    VK_DOWN => 1,
                    // Ends at the ends, where the arrows go round.
                    VK_PRIOR => -page.min(at),
                    _ => page.min((last - at).max(0)),
                });
                let at = s.at as f32;
                let (y, seen) = (at * pages::HIT_H, pages::found_height(&self.st).1);
                let (scroll, pick) = self.marks();
                pick.target = at;
                scroll.target = scroll.target.clamp((y + pages::HIT_H - seen).max(0.0), y);
                self.look(false); // For the pictures of those that come into view.
            }
            VK_RETURN => return self.take(self.st.search.at, ctrl),
            _ => return,
        }
        self.st.search.since = now();
        self.wake_up();
    }

    /// Does what was found, or the other thing that can be done with it.
    fn take(&mut self, i: usize, also: bool) {
        let Some(h) = self.st.search.hits.get(i).cloned() else { return };
        if also && h.also().is_none() {
            return;
        }
        let t = now();
        // The keyboard goes to what opens.
        let leave = |me: &mut Self| {
            me.typing = None;
            me.leave_search();
        };
        match h {
            search::Hit::App(a) => {
                leave(self);
                if also { orders::run(format!("shell:AppsFolder\\{}", a.id), String::new(), true) } else { shell::open_app(&a.id) }
                search::count(&mut self.cfg.used, &a.id);
                self.save = true;
            }
            search::Hit::File(f) => {
                leave(self);
                if also { shell::reveal(f.path.into()) } else { orders::run(f.path, String::new(), false) }
            }
            search::Hit::Window(w) => if also {
                find::close(w.id);
                self.st.search.windows.retain(|o| o.id != w.id);
                self.look(false);
            } else {
                leave(self);
                find::switch(w.id);
            },
            search::Hit::Pane(i) => {
                leave(self);
                shell::open(format!("ms-settings:{}", search::pane(i).0));
            }
            search::Hit::Link(s) => {
                leave(self);
                orders::run(s, String::new(), false);
            }
            search::Hit::Web(q) => {
                leave(self);
                orders::run(self.cfg.engine.address(&q), String::new(), false);
            }
            search::Hit::Run(c) => {
                leave(self);
                orders::command(c, also);
            }
            search::Hit::Clip(id, _) => {
                self.leave_search();
                self.act(Act::Clip(id));
            }
            search::Hit::Sum(_, s) => self.act(Act::Copy(s)),
            search::Hit::Timer(s) => {
                (self.st.timer_len, self.st.timer_end) = (s, Some(t + s));
                self.leave_search();
            }
            search::Hit::Do(d) if d.grave() && !self.st.search.agree(i, t) => self.marks().1.target = i as f32,
            search::Hit::Do(d) => match d {
                Todo::Settings => {
                    leave(self);
                    self.open_settings();
                }
                Todo::Clipboard | Todo::Calendar | Todo::Weather | Todo::Shelf | Todo::Pc | Todo::Lyrics | Todo::Displays => {
                    if self.bar.is_some() {
                        self.leave_search();
                    }
                    self.open(match d { Todo::Clipboard => Page::Clips, Todo::Calendar => Page::Calendar, Todo::Weather => Page::Weather, Todo::Shelf => Page::Shelf, Todo::Pc => Page::Pc, Todo::Displays => Page::Screens, _ => Page::Lyrics });
                    self.left_at = t + KEY_OPEN;
                }
                _ => {
                    self.leave_search();
                    match d {
                        Todo::Quiet => self.hotkey(Hotkey::Quiet),
                        Todo::Mic => self.hotkey(Hotkey::Mic),
                        Todo::Brighter => self.hotkey(Hotkey::Brighter),
                        Todo::Darker => self.hotkey(Hotkey::Darker),
                        Todo::NightLight => self.hotkey(Hotkey::NightLight),
                        Todo::StopTimer => self.st.timer_end = None,
                        Todo::Lock => if let Err(e) = unsafe { LockWorkStation() } {
                            shell::log(&format!("could not lock: {e}"));
                        },
                        d => orders::carry_out(d),
                    }
                }
            },
        }
        self.wake_up();
    }

    /// Asks for the words of what plays, if they are wanted and not there yet.
    fn look_up(&mut self) {
        if self.cfg.lyrics == Show::Off {
            return self.st.words = Default::default();
        }
        let song = self.st.media.as_ref().and_then(|m| Song::new(&m.title, &m.artist, m.duration));
        let w = &mut self.st.words;
        if !match (&w.song, &song) { (Some(a), Some(b)) => a.same(b), (a, b) => a.is_none() && b.is_none() } {
            *w = Words { song, ..Default::default() };
        }
        let wanted = self.cfg.lyrics == Show::Island && self.st.media.as_ref().is_some_and(|m| m.playing) || self.st.expanded && self.st.page == Page::Lyrics;
        if let (Some(s), Some(t), true) = (&w.song, &self.lyrics, wanted && w.found == Found::Nothing) {
            w.found = Found::Looking;
            let _ = t.send(s.clone());
        }
    }

    /// Where the page with the lyrics has to stand for the line that is sung.
    fn sung(&self) -> f32 {
        self.st.media.as_ref().map_or(0.0, |m| self.st.words.middle(m.now_at(now())))
    }

    /// An app covers the whole display, or no longer does.
    fn covered(&mut self, (full, gaming): (bool, bool)) {
        if (full, gaming) != (self.full, self.st.gaming) {
            (self.full, self.st.gaming) = (full, gaming);
            trace::note(|| format!("full screen: out of the way {full}, small view {gaming}"));
            self.st.expanded &= !full && !gaming;
            self.hush();
            self.wake_up();
        }
    }

    /// Whether to get out of the way of what covers the display, or to show the small view over it.
    fn place(&self, c: Cover) -> (bool, bool) {
        let plays = c.plays(self.cfg.gaming());
        (c != Cover::Nothing && self.cfg.minimise_fullscreen && !plays, plays)
    }

    /// Lets clicks through to the game while there is nothing to click.
    fn pass(&mut self, on: bool) {
        if std::mem::replace(&mut self.through, on) == on {
            return;
        }
        unsafe {
            // Windows passes clicks on only for windows of this kind. One that draws through memory already is.
            let kind = WS_EX_TRANSPARENT.0 | if self.g.direct() { WS_EX_LAYERED.0 } else { 0 };
            let old = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, (if on { old | kind } else { old & !kind }) as isize);
            if on && self.g.direct() {
                let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), 255, LWA_ALPHA);
            }
        }
        if on {
            (self.pointer, self.aside) = (None, false);
            self.hover.left();
        }
    }

    fn tick(&mut self) {
        let t = now();
        self.hush();
        if let Some(b) = &mut self.bar {
            b.touch(); // The caret blinks.
            // Windows doesn't always let the bar have the keyboard, and then says nothing of a click elsewhere.
            if b.is_open() && b.left(t) {
                self.typing = None;
                self.leave_search();
            }
        }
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
        // Another topmost window may have covered the island.
        let f = unsafe { GetForegroundWindow() }.0 as isize;
        if !self.cfg.minimise_fullscreen && self.cfg.gaming() == Gaming::Off {
            self.covered((false, false));
        } else if let Some(c) = self.covers.as_ref().filter(|_| !self.covers_asked && self.lit && (self.cfg.minimise_fullscreen || self.st.gaming || f != self.foreground || t - self.covers_at > 4.0)) {
            // For games alone it is enough to look now and then, and when another window comes to the front.
            self.covers_at = t;
            self.covers_asked = c.send((self.hwnd.0 as isize, self.monitor.0 as isize)).is_ok();
        }
        if f != self.foreground {
            self.foreground = f;
            self.left_at = self.left_at.min(t); // Opened by key, and now something else is in use.
            // Windows can take many milliseconds for this while an app opens, so only where it is of use.
            if self.behind() {
                unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            }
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
        if t - self.active_at > self.cfg.idle_after as f64 && self.alpha.target > 0.9 && matches!(self.mode, Mode::Idle | Mode::Activity) {
            self.dirty = true;
        }
        // Nothing is on screen and nobody is using it, so a restart goes unnoticed.
        let quiet = self.mode == Mode::Idle && self.panel.is_none() && !self.full && self.pointer.is_none() && self.press.is_none() && self.menu.is_none() && !self.st.progress.busy() && t - self.active_at > UPDATE_AFTER;
        if quiet && self.cfg.auto_update && matches!(self.update, Some(UpdateNews::Ready(_))) {
            self.quit(Leave::Restart);
        }
        if self.st.screens.trial.as_ref().is_some_and(|x| t > x.until) {
            self.keep_rate(false);
            self.dirty = true;
        }
        self.check(t);
        self.look_for_card(t);
        // Follows what is chosen in Windows itself.
        if (self.panel.is_some() || self.cfg.popups_before.is_some()) && t - self.quiet_look > if self.panel.is_some() { 2.0 } else { 60.0 } {
            self.quiet_look = t;
            if let Some(q) = &self.quieter {
                let _ = q.send(quiet::Cmd::Look);
            }
        }
        self.note_batteries(t);
        self.meetings(t);
        self.greet(t, false);
        if std::mem::take(&mut self.save) {
            keep::write(self.path.clone(), self.cfg.text());
        }
    }

    /// Drawing went on without the graphics card, as it was being reset perhaps. Goes back to it when it answers.
    fn look_for_card(&mut self, t: f64) {
        if !self.g.direct() || !screen::soft() || self.card_tries >= 20 || t < self.card_at {
            return;
        }
        // Soon at first. Some PCs have no card that can do this, so not for ever.
        self.card_at = t + if self.card_tries < 3 { 5.0 } else { 60.0 };
        self.card_tries += 1;
        if let Some(ui) = self.ui.clone() {
            std::thread::spawn(move || if screen::card_answers() { ui.send(Msg::Card); });
        }
    }

    /// Notes the battery levels. Every 15 seconds is exact enough and costs nothing.
    fn note_batteries(&mut self, t: f64) {
        if self.demo || !self.cfg.battery_history || t - self.noted < 15.0 {
            return;
        }
        self.noted = t;
        let st = &mut self.st;
        st.history.note(st.pc.iter().chain(&st.devices.list), unix());
        if t - self.kept > 600.0 {
            self.keep_history();
        }
    }

    fn keep_history(&mut self) {
        self.kept = now();
        if self.demo {
            return;
        }
        keep::write(self.path.with_file_name("batteries.json"), self.st.history.text());
    }

    /// `place`: true to stay in this folder, false for Program Files. Asks where there is a choice.
    fn install(&mut self, place: Option<bool>) {
        if self.demo {
            return self.say("Not in the demo");
        }
        let Some(p) = &mut self.panel else { return };
        if let Some(stay) = place {
            p.install(false);
            if stay {
                return self.installed(install::stay());
            }
        } else if let Some(d) = install::may_stay() {
            return p.ask_where(d.to_string_lossy().into_owned());
        }
        // Windows asks for permission now. The island goes on meanwhile.
        if let (Some(p), Some(ui)) = (&mut self.panel, self.ui.clone()) {
            p.install(true);
            std::thread::spawn(move || ui.send(Msg::Installed(install::to_program_files())));
        }
    }

    fn installed(&mut self, r: std::result::Result<(), install::Trouble>) {
        if let Some(p) = &mut self.panel {
            p.install(false);
            p.set_startup(shell::startup());
        }
        match r {
            Ok(()) if install::here().is_some() => self.say("Installed. You find FlowIsland in Start"),
            Ok(()) => self.quit(Leave::Move),
            Err(install::Trouble::Refused) => self.say("Not installed, as Windows did not get your permission"),
            Err(install::Trouble::Other(e)) => {
                shell::log(&format!("install: {e}"));
                self.say("It could not be installed. The log says why");
            }
        }
    }

    fn quit(&mut self, how: Leave) {
        self.leave = how;
        unsafe { PostQuitMessage(0) };
    }

    fn display(&mut self) {
        let (m, r, dpi) = display_for(&self.cfg.display);
        let scale = dpi * self.cfg.scale_percent as f32 / 100.0;
        (self.monitor, self.screen) = (m, r);
        if (scale - self.g.scale).abs() > 0.001 {
            if let Err(e) = self.g.resize(scale) {
                shell::log(&format!("could not resize: {e}"));
            }
            self.region = Default::default();
        }
        self.hz = refresh_rate(m);
        self.card_tries = 0; // A new driver is announced like this.
        self.pace.refresh(self.hz);
        self.windows_light = shell::windows_is_light();
        self.animate = shell::animations();
        if let Some(p) = &mut self.panel {
            p.set_displays(displays());
        }
        self.dirty = true;
    }

    fn clamp_scroll(&mut self) {
        self.scroll.target = self.scroll.target.clamp(0.0, self.most_scroll());
    }

    fn most_scroll(&self) -> f32 {
        if self.st.page == Page::Sound {
            let (all, seen) = view::sound_height(&self.st, &self.cfg);
            all - seen
        } else if self.st.page == Page::Headset {
            let (all, seen) = view::headset_height(&self.st);
            all - seen
        } else if self.st.page == Page::Shelf {
            let (all, seen) = pages::shelf_height(&self.st);
            all - seen
        } else if self.st.page == Page::Clips {
            let (all, seen) = pages::clips_height(&self.st);
            all - seen
        } else if self.st.page == Page::Search {
            let (all, seen) = pages::found_height(&self.st);
            all - seen
        } else if matches!(self.st.page, Page::Screens | Page::Screen) {
            let (all, seen) = screens::height(&self.st);
            all - seen
        } else if self.st.page == Page::Lyrics {
            pages::lyrics_scroll(&self.st)
        } else if self.st.page == Page::Devices {
            let (all, seen) = pages::devices_height(&self.st);
            all - seen
        } else if self.st.page == Page::Home {
            (self.rows.len() as f32 * 58.0 - view::list_height(self.rows.len())).max(0.0)
        } else {
            0.0
        }
    }

    /// Lets the island come in once the desktop is there. Returns whether it is about to or does.
    fn opening(&mut self, t: f64) -> bool {
        let Some(at) = self.st.opening else { return false };
        if self.full {
            self.st.opening = None;
        } else if at == f64::INFINITY {
            if self.demo || t > PATIENCE || shell::desktop() {
                if t > 2.0 {
                    shell::log(&format!("waited {t:.1} s for the desktop"));
                }
                self.st.opening = Some(t + 0.3);
            }
        } else if t >= at && !std::mem::replace(&mut self.came, true) {
            self.w.snap(20.0);
            self.h.snap(20.0);
            self.top.snap(-26.0);
            self.alpha.snap(1.0);
            self.st.opening = Some(t);
        }
        true
    }

    /// Moves everything forward. Returns true while something is still moving.
    fn step(&mut self, dt: f32) -> bool {
        let t = now();
        if let Some(before) = self.typing.filter(|_| !self.searching()) {
            self.typing = None;
            // Hands the keyboard back to whatever the user was working in.
            if !before.is_invalid() && unsafe { GetForegroundWindow() } == self.typist() {
                unsafe { let _ = SetForegroundWindow(before); }
                self.foreground = before.0 as isize;
            }
        }
        let asks = self.st.screens.trial.is_some() && matches!(self.st.page, Page::Screens | Page::Screen);
        let hold = asks || self.typing.is_some() && self.bar.is_none() || self.st.dragged || self.pointer.is_some() || self.press.is_some() || self.menu.is_some();
        let opening = self.opening(t);
        if !self.full {
            self.st.tick(t, hold);
        }
        if opening && self.st.opening.is_none() {
            self.greet(t, false); // Right out of it.
        }
        if self.st.expanded && !hold && t > self.reach && t - self.left_at > secs(self.cfg.close_after) {
            self.st.expanded = false;
        }
        self.st.progress.tidy(t);
        if let Some(from) = self.sample {
            let part = ((t - from) / 9.0) as f32;
            let job = Job { id: "sample".into(), name: "Sample app".into(), source: From::Sample, part: Some(part), got: None };
            self.st.progress.sync(From::Sample, if part < 1.0 { vec![job] } else { vec![] }, &[], t);
            self.sample = self.sample.filter(|_| part < 1.0);
        }
        // A resting pointer opens the whole island, to choose from.
        if self.cfg.hover && !self.full && self.press.is_none() && self.hover.since().is_some_and(|r| t - r >= secs(self.cfg.hover_delay)) {
            self.hover.opens(cursor());
            if !self.st.expanded && matches!(self.mode, Mode::Idle | Mode::Activity | Mode::Brief) {
                self.st.open_group = None;
                self.open(Page::Home);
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
        self.st.music = self.cfg.music;
        let mode = self.st.mode(t);
        let before = self.rect();
        let mut changed = mode != self.mode;
        let lineup = view::lineup(&self.g, &self.st, &self.cfg, (&self.clock, &self.date, self.fahrenheit()), mode, t);
        if std::mem::replace(&mut self.lineup, lineup) != lineup && !changed {
            // Something joined or left: the old picture fades into the new one while the island grows.
            changed = true;
            self.content.snap(0.0);
            self.content.target = 1.0;
        }
        if self.st.page == Page::Headset && self.st.headset_device().is_none() {
            self.go(Page::Home); // It was switched off or put away.
        }
        // Nobody looking, nothing to read.
        let want = match self.st.page {
            _ if self.full || !self.lit => stats::Want::NOTHING,
            _ if self.st.gaming && !self.st.expanded => stats::Want::every(2, true),
            Page::Pc if self.st.expanded => stats::Want::every(1, true),
            // So that the page has something to show at once.
            _ if self.st.expanded => stats::Want::every(1, self.cfg.items.shows(Thing::Graphics)),
            _ if self.cfg.items.iter().any(|i| i.what.read() && i.when != When::Off) => stats::Want::every(2, self.cfg.items.shows(Thing::Graphics)),
            _ => stats::Want::NOTHING,
        };
        if want != self.want {
            self.want = want;
            if let Some(t) = &self.stats {
                let _ = t.send(want);
            }
        }
        if self.st.page == Page::Battery && self.st.battery_device().is_none() {
            self.go(Page::Devices);
        }
        let page = if mode == Mode::Expanded { self.st.page } else { Page::Home };
        if page != self.page {
            if self.page == Page::Headset {
                self.tell_headset(headset::Cmd::Close);
                self.tell_gear(gear::Cmd::Close);
            }
            self.page = page;
            // Pages slide past each other; opening and closing do not.
            self.side = match (changed, page) {
                (true, _) => 0.0,
                (_, Page::Home) => -1.0,
                (_, Page::Devices) if self.page == Page::Battery => -1.0,
                (_, Page::Screens) if self.page == Page::Screen => -1.0,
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
        if mode == Mode::Expanded && self.st.page == Page::Lyrics && matches!(self.st.words.found, Found::Timed(_)) && t > self.read_at + READING {
            self.scroll.target = self.sung();
        }
        self.clamp_scroll();
        self.st.words.still = !self.animate;
        if mode != self.mode {
            let growing = matches!(mode, Mode::Expanded | Mode::Peek(_) | Mode::Welcome | Mode::Volume | Mode::Brief | Mode::Opening);
            self.side = 0.0;
            let (k, b) = self.cfg.motion.feel();
            self.w.tune(k * if growing { 0.42 } else { 0.36 }, b * if growing { 0.26 } else { 0.12 });
            self.h.tune(k * if growing { 0.44 } else { 0.34 }, b * if growing { 0.24 } else { 0.08 });
            self.content.snap(0.0);
            self.content.target = 1.0;
            self.slide.snap(0.0);
            self.sliding = None;
            self.active_at = t;
            trace::note(|| format!("now {mode:?}, page {:?}", self.page));
            self.mode = mode;
            self.hover.changed(cursor());
        }
        self.pass(self.st.gaming && matches!(mode, Mode::Gaming | Mode::Hud));
        self.content.target = 1.0;
        let (mut w, h) = view::measure(&self.g, &self.st, &self.cfg, mode, &self.rows, (&self.clock, &self.date, self.fahrenheit()), t);
        if self.pointer.is_some() && !self.aside && matches!(mode, Mode::Idle | Mode::Activity | Mode::Hud | Mode::Brief) {
            w += 8.0;
        }
        // Gives a little under a press.
        let h = if self.press.as_ref().is_some_and(|p| matches!(p.act, Some(Act::Toggle))) && mode != Mode::Expanded {
            w -= 9.0;
            h - 2.0
        } else {
            h
        };
        self.top.target = if self.cfg.notch { 0.0 } else { self.cfg.gap as f32 };
        let dim = self.cfg.idle_light as f32 / 100.0;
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
        self.pod.target = (self.st.progress.busy() && !self.full && !self.st.gaming && !matches!(mode, Mode::Welcome | Mode::Opening)) as u8 as f32;
        if self.pod.target > 0.0 {
            let room = CANVAS_W - 11.0 - (CANVAS_W + w) / 2.0 - self.bubble.target * 40.0;
            let least = view::pod_width(&self.g, &self.st, h, false);
            self.pod_w.target = if self.aside { view::pod_width(&self.g, &self.st, h, true).min(room).max(least) } else { least };
            if self.pod.pos < 0.02 {
                self.pod_w.snap(self.pod_w.target);
            }
        }
        self.light.target = (self.pointer.is_some() && !self.aside) as u8 as f32;
        // Paused music that stays is no reason to stay bright.
        let still = mode == Mode::Idle || mode == Mode::Activity && self.st.timer_end.is_none() && self.st.media.as_ref().is_none_or(|m| !m.playing);
        let idle = still && self.pointer.is_none() && !self.st.progress.busy() && t - self.active_at > self.cfg.idle_after as f64;
        // What should always show and a microphone in use keep the island dimly visible.
        let pinned = view::pinned(&self.st, &self.cfg);
        self.alpha.target = match self.cfg.idle {
            _ if self.full || mode == Mode::Opening && !self.came => 0.0,
            _ if mode == Mode::Gaming => 0.85,
            IdleMode::Dim if idle => dim,
            // Not quite zero, so the pointer can still find it.
            IdleMode::Hide if idle && !pinned => 0.012,
            IdleMode::Hide if idle => dim,
            _ => 1.0,
        };

        let back = back_of(&self.cfg, self.windows_light);
        self.tone.target = back.is_light() as u8 as f32;
        self.vol.target = self.st.audio.out.map_or(0.0, |l| l.at);
        if self.sliding_volume(Channel::Out) {
            self.vol.snap(self.vol.target); // Stays under the finger.
        }
        let p = self.peak.get();
        self.beat = if self.metering == audio::Follow::Nothing || self.peak.bars().is_some() || p.is_nan() {
            f32::NAN
        } else {
            let from = if self.beat.is_nan() { 0.0 } else { self.beat };
            from + (p - from) * (1.0 - (-dt * if p > from { 28.0 } else { 9.0 }).exp())
        };
        self.accent_to = self.pick_accent(mode, t);
        let second = match self.cfg.theme {
            Some(m) if self.cfg.source() == Source::Theme => m.second.rgb(),
            _ => self.accent_to,
        };
        let k = if self.animate { 1.0 - (-dt * 7.0).exp() } else { 1.0 };
        let mut recolour = false;
        for (c, to) in [(&mut self.accent, self.accent_to), (&mut self.second, second), (&mut self.back, back)] {
            let far = (c.0 - to.0).abs() + (c.1 - to.1).abs() + (c.2 - to.2).abs() > 0.01;
            recolour |= far;
            *c = if far { c.mix(to, k) } else { to };
        }

        let mut moving = recolour;
        if self.ghost.0 > 0.0 {
            self.ghost.0 = (self.ghost.0 - dt / GHOST).max(0.0);
            moving = true;
            if self.ghost.0 == 0.0 || !self.animate {
                self.ghost.0 = 0.0;
                self.g.forget();
            }
        }
        for s in [&mut self.w, &mut self.h, &mut self.top, &mut self.bubble, &mut self.pod, &mut self.pod_w, &mut self.content, &mut self.light, &mut self.alpha, &mut self.scroll, &mut self.tone, &mut self.vol, &mut self.pick] {
            if !self.animate {
                s.snap(s.target);
            }
            moving |= s.step(dt);
        }
        // It hangs on until it is far enough away, and joins again when it comes back.
        let gap = view::pod_rect(self.rect(), self.cfg.notch, self.bubble.pos, (self.pod.pos, self.pod_w.pos)).1;
        self.hangs = gap < view::SNAP && (self.hangs || self.pod.target == 0.0) || self.pod.pos < 0.02;
        moving |= self.st.progress.busy() && self.st.progress.ease(if self.animate { dt } else { 9.0 });
        if self.press.is_none() {
            moving |= self.slide.step(dt);
        }
        // One line of a song makes way for the next.
        moving |= self.line(mode, t).is_some_and(|l| l.0);
        // Words on their way in. After that the sign lives on at the pace of the music bars.
        moving |= self.age(t).is_some_and(|a| a < 2.0) || mode == Mode::Opening && self.came;
        if mode == Mode::Expanded && self.st.page == Page::Pc {
            self.st.stats.ease(dt);
        }
        moving |= self.animate && mode == Mode::Expanded && self.bar.is_none() && self.st.page == Page::Search && (self.st.search.moving(t) || self.st.search.slow(t));
        self.timers(mode, t);
        moving
    }

    /// While lyrics follow a song: whether a line is on its way in, and the seconds until the next.
    fn line(&self, mode: Mode, t: f64) -> Option<(bool, Option<f64>)> {
        let page = mode == Mode::Expanded && self.st.page == Page::Lyrics;
        let m = self.st.media.as_ref().filter(|m| m.playing && (page || mode == Mode::Activity && self.cfg.lyrics == Show::Island))?;
        let at = m.now_at(t);
        Some((self.st.words.sung(at).is_some_and(|s| s.1 < 1.0), self.st.words.next(at).map(|n| n / m.rate.max(0.1))))
    }

    /// How long the line of a greeting is on, where things may move.
    fn age(&self, t: f64) -> Option<f32> {
        self.st.brief.as_ref().filter(|_| self.animate && self.mode == Mode::Brief).map(|b| (t - b.since) as f32)
    }

    fn fahrenheit(&self) -> bool {
        self.cfg.fahrenheit.unwrap_or(self.fahrenheit)
    }

    fn pick_accent(&self, mode: Mode, _t: f64) -> Rgb {
        let usual = self.cfg.theme.map_or(self.system_accent, |m| m.accent.rgb());
        match self.cfg.source() {
            // A plain grey that suits both ends.
            Source::None => return Rgb(0.88, 0.88, 0.9),
            Source::Theme => return usual,
            Source::Windows => return self.system_accent,
            Source::Media => {}
        }
        let from = match mode {
            Mode::Peek(id) => self.st.notice(id).and_then(|n| n.raw.icon.as_ref()),
            Mode::Activity | Mode::Expanded | Mode::Hud => self.st.media.as_ref().and_then(|m| m.art.as_ref()),
            _ => None,
        };
        from.and_then(|i| {
            let mut last = self.tint.borrow_mut();
            match &*last {
                Some((old, c)) if std::sync::Arc::ptr_eq(old, i) => *c,
                _ => {
                    let c = dominant(&i.bgra);
                    *last = Some((i.clone(), c));
                    c
                }
            }
        }).unwrap_or(usual)
    }

    fn timers(&mut self, mode: Mode, t: f64) {
        unsafe {
            let visible = self.alpha.target > 0.0 && self.lit;
            let fast = visible && (self.st.timer_end.is_some() || mode == Mode::Expanded) || self.bar.is_some();
            let ms = if fast { 250 } else { 1000 };
            if ms != self.tick_ms {
                self.tick_ms = ms;
                SetCoalescableTimer(Some(self.hwnd), TICK, ms, None, if fast { 0 } else { 250 });
            }
            let bars = visible && (mode == Mode::Volume || mode == Mode::Activity && self.st.media.as_ref().is_some_and(|m| m.playing));
            let follow = match mode {
                _ if !bars => audio::Follow::Nothing,
                Mode::Volume => audio::Follow::Loudness,
                _ => audio::Follow::Bars,
            };
            if follow != self.metering {
                self.metering = follow;
                self.sound(audio::Cmd::Meter(follow));
            }
            // The arrow of a download moves as well.
            // Lines that glide with the time look even at 60 pictures a second too.
            let glides = mode == Mode::Expanded && self.st.page == Page::Pc;
            let more = visible && (glides || mode == Mode::Brief && self.animate || matches!(mode, Mode::Activity | Mode::Expanded) && !self.st.downloads.active(t).is_empty() || self.pod.target > 0.0 && (self.sample.is_some() || !self.st.progress.list.is_empty() && self.st.progress.part().is_none()));
            self.only_bars = bars && !more && mode != Mode::Volume;
            self.bars_on = bars || more;
            let mut next = if self.full { None } else { self.st.next_deadline(t) };
            if self.st.expanded && self.pointer.is_none() {
                let c = self.reach.max(self.left_at + secs(self.cfg.close_after));
                next = Some(next.map_or(c, |n| n.min(c)));
            }
            if let Some(r) = self.hover.since().filter(|_| self.cfg.hover && matches!(mode, Mode::Idle | Mode::Activity | Mode::Brief)) {
                let r = r + secs(self.cfg.hover_delay);
                next = Some(next.map_or(r, |n| n.min(r)));
            }
            if let Some(n) = self.line(mode, t).and_then(|l| l.1).filter(|_| visible) {
                next = Some(next.map_or(t + n, |o| o.min(t + n)));
            }
            if mode == Mode::Opening && !self.came {
                next = Some(t + 0.05);
            }
            match next {
                Some(d) => { SetTimer(Some(self.hwnd), DEADLINE, (((d - t) * 1000.0).ceil() as i64 + 1).clamp(1, 3_600_000) as u32, None); }
                None => { let _ = KillTimer(Some(self.hwnd), DEADLINE); }
            }
        }
    }

    fn palette(&self) -> Palette {
        Palette::over(self.back, self.accent, self.second, self.tone.pos)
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
            st: &self.st, cfg: &self.cfg, mode: self.mode, rows: &self.rows, r, bubble: self.bubble.pos, pod: (self.pod.pos, self.pod_w.pos, self.hangs), pal: self.palette(),
            content: self.content.pos, age: self.age(now()), ghost: (self.ghost.0 * self.ghost.0, self.ghost.1), side: self.side, vol: self.vol.pos, beat: self.beat, bars: self.peak.bars().filter(|_| self.metering == audio::Follow::Bars), pointer: self.pointer, light: self.light.pos,
            swipe: self.sliding.as_ref().map(|i| (i[0], self.slide.pos)), scroll: self.scroll.pos, pick: self.pick.pos, still: !self.animate,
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
        watch::at(watch::WINDOW);
        if self.g.direct() {
            self.settle_window(x, y, r);
        }
        watch::at(watch::SHOW);
        if self.g.present(self.hwnd, x, y, rows, self.alpha.pos.clamp(0.004, 1.0)).is_err() {
            self.dirty = true;
        }
        if !std::mem::replace(&mut self.met, true) {
            shell::log(&format!("first picture {:.2} s after the program was opened", shell::own_age()));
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
        if self.pod.pos > 0.02 || self.pod.target > 0.0 {
            let wide = self.pod_w.pos.max(self.pod_w.target);
            let mut b = view::pod_rect(all, self.cfg.notch, 0.0, (1.0, wide)).0;
            b.w += if self.g.still { 0.0 } else { 26.0 };
            all = around(all, b);
        }
        let need = reach(all, self.cfg.notch, s);
        let has = self.region;
        let holds = has.0 <= need.0 && has.1 <= need.1 && has.2 >= need.2 && has.3 >= need.3;
        if if self.g.still { has != need } else { !holds } {
            self.region = need;
            // Windows owns the region from here on.
            unsafe { SetWindowRgn(self.hwnd, Some(CreateRectRgn(need.0, need.1, need.2, need.3)), false); }
        }
    }

    /// What is on the taskbar icon's menu: what to do now, switches, places to go, then the program itself.
    fn entries(&self) -> (Vec<Entry>, Offer) {
        let c = &self.cfg;
        // Headsets whose settings can be changed.
        let sets: Vec<&Device> = self.st.devices.present().filter(|d| d.controls()).take(2).collect();
        let mut m: Vec<Entry> = vec![];
        let main = |id, text| Entry::Item { id, sign: Some(Sgn::Update), text, kind: menu::Kind::Main };
        match &self.update {
            Some(UpdateNews::Ready(v)) => m.push(main(82, format!("Restart to update to {v}"))),
            Some(UpdateNews::Out(v)) => m.push(main(83, format!("Get version {v}"))),
            _ => {}
        }
        let how = |on, yes, no| if on { yes } else { no };
        m.push(Entry::Tiles(vec![
            (19, Sgn::Quiet, "Quiet", how(self.st.quiet, "No pop-ups", "Off"), self.st.quiet),
            (22, Sgn::Hello, "Greetings", how(c.greet, "On", "Off"), c.greet),
            (18, Sgn::Hover, "Hover", how(c.hover, "Opens it", "Click to open"), c.hover),
            (7, Sgn::Full, "Full screen", how(c.minimise_fullscreen, "Minimises", "Stays in sight"), c.minimise_fullscreen),
        ]));
        m.push(Entry::Head("Open".into()));
        m.push(item(13, Sgn::Sound, "Sound"));
        if c.weather() {
            m.push(item(23, Sgn::Weather, "Weather"));
        }
        if !self.st.screens.list.is_empty() {
            m.push(item(28, Sgn::Screens, "Displays"));
        }
        m.push(item(27, Sgn::Search, "Search"));
        m.push(item(14, Sgn::Pc, "This PC"));
        m.push(item(21, Sgn::Shelf, "File shelf"));
        if c.clips {
            m.push(item(25, Sgn::Clips, "Clipboard"));
        }
        if self.st.media.is_some() {
            m.push(item(26, Sgn::Lyrics, "Lyrics"));
        }
        if self.st.devices.present().next().is_some() {
            m.push(item(24, Sgn::Devices, "Batteries"));
        }
        m.extend(sets.iter().enumerate().map(|(i, d)| item(140 + i, Sgn::Device(d.class), d.name.clone())));
        m.push(Entry::Line);
        let one = |id, text: &str, kind| Entry::Item { id, sign: None, text: text.into(), kind };
        m.push(Entry::More(Sgn::Island, "Show on the island".into(), c.items.iter().map(|i| one(210 + i.what as usize, i.what.name(), menu::Kind::Switch(i.when != When::Off))).collect()));
        if !c.profiles.is_empty() {
            m.push(Entry::More(Sgn::Device(Class::Headset), "Sound profile".into(), c.profiles.iter().take(10).enumerate().map(|(i, p)| one(160 + i, &p.name, menu::Kind::Tick(self.st.audio.uses(p)))).collect()));
        }
        m.push(Entry::Line);
        m.push(item(2, Sgn::Settings, "Settings"));
        if !matches!(self.update, Some(UpdateNews::Ready(_) | UpdateNews::Out(_))) {
            m.push(item(81, Sgn::Update, "Check for updates"));
        }
        m.push(item(12, Sgn::Quit, "Quit"));
        (m, Offer { sets: sets.iter().map(|d| d.id.clone()).collect(), app: None })
    }

    fn menu(&mut self) {
        // The press that closed it was on the icon.
        if self.menu.is_none() && now() - self.menu_gone > 0.3 {
            let (m, o) = self.entries();
            self.offer(m, o);
        }
    }

    /// The right button: on a notification, how its app should be treated. Anywhere else, the settings.
    fn right(&mut self) {
        let id = self.pointer.and_then(|p| self.hit(p)).and_then(|h| match &h.act {
            Act::Open(id) => Some(*id),
            Act::Dismiss(ids) => ids.first().copied(),
            Act::Group(app) => self.st.notices.iter().find(|n| n.raw.app_id == *app).map(|n| n.raw.id),
            _ => None,
        });
        let app = id.and_then(|id| self.st.notice(id)).map(|n| (n.raw.app_id.clone(), n.raw.app.clone()));
        let Some((id, name)) = app else { return self.open_settings() };
        if self.menu.is_some() {
            return;
        }
        let mut m = vec![Entry::Head(format!("From {name}"))];
        m.extend(Rule::ALL.iter().enumerate().map(|(i, (s, r))| Entry::Item { id: 200 + i, sign: None, text: s.to_string(), kind: menu::Kind::Tick(self.cfg.apps.rule(&id) == *r) }));
        m.extend([Entry::Line, item(204, Sgn::Settings, "All apps")]);
        self.offer(m, Offer { sets: vec![], app: Some((id, name)) });
    }

    fn offer(&mut self, m: Vec<Entry>, o: Offer) {
        match Menu::open(self.g.direct(), m) {
            Ok(w) => self.menu = Some((Box::new(w), o)),
            Err(e) => shell::log(&format!("could not open the menu: {e}")),
        }
    }

    /// Something happened in the menu.
    fn offered(&mut self, h: isize, e: menu::Ev) {
        let gone = matches!(e, menu::Ev::Gone);
        let Some((m, _)) = self.menu.as_mut().filter(|m| m.0.is(h)) else { return };
        match m.on(e) {
            menu::Answer::Nothing => {}
            menu::Answer::Close => {
                self.menu = None;
                self.left_at = now();
                if gone {
                    self.menu_gone = now();
                }
                self.dirty = true;
            }
            menu::Answer::Chosen(n, true) => {
                let Some((m, o)) = self.menu.take() else { return };
                self.picked(n, &o);
                self.menu = Some((m, o));
                let all = self.entries().0;
                if let Some((m, _)) = &mut self.menu {
                    m.set(all);
                }
            }
            menu::Answer::Chosen(n, false) => {
                let Some((_, o)) = self.menu.take() else { return };
                self.left_at = now();
                self.picked(n, &o);
                if matches!(n, 13 | 14 | 21 | 23 | 24 | 25 | 26 | 28 | 140..=149) && self.st.expanded {
                    self.reach = now() + REACH;
                }
                self.dirty = true;
            }
        }
    }

    fn draw_menu(&mut self, dt: f32) {
        let look = (self.back, self.accent, self.second, self.tone.pos);
        let animate = self.animate;
        if let Some((m, _)) = &mut self.menu {
            m.draw(look, animate, dt);
        }
    }

    /// Does what was chosen in the menu.
    fn picked(&mut self, n: usize, offer: &Offer) {
        let set = |f| Do::Flag(f);
        self.change(match n {
            2 => return self.open_settings(),
            204 => {
                self.open_settings();
                if let Some(p) = &mut self.panel {
                    p.turn(settings::Tab::Apps);
                }
                return;
            }
            7 => set(Flag::Fullscreen),
            12 => {
                let how = if self.cfg.auto_update { Leave::Install } else { Leave::Nothing };
                return self.quit(how);
            }
            13 => return self.open(Page::Sound),
            18 => set(Flag::Hover),
            22 => set(Flag::Greet),
            23 => return self.open(Page::Weather),
            24 => return self.open(Page::Devices),
            19 => set(Flag::QuietNow),
            n @ 160..=169 => return self.act(Act::Profile(n - 160)),
            n @ 200..=203 => {
                let Some((id, name)) = offer.app.clone() else { return };
                Do::Rule(id, name, Rule::ALL[n - 200].1)
            }
            14 => return self.open(Page::Pc),
            n @ 210..=220 => {
                let t = Thing::ALL[n - 210];
                Do::When(t, if self.cfg.items.shows(t) { When::Off } else { t.on() })
            }
            21 => return self.open(Page::Shelf),
            25 => return self.open(Page::Clips),
            26 => return self.open(Page::Lyrics),
            27 => return self.search(),
            28 => return self.open(Page::Screens),
            81 => Do::Check,
            82 => Do::Update,
            83 => return shell::open(format!("{RELEASES}latest")),
            n @ 140..=149 => {
                if let Some(id) = offer.sets.get(n - 140) {
                    self.open_headset(id.clone());
                }
                return;
            }
            _ => return,
        });
    }

    fn open_settings(&mut self) {
        if self.panel.is_none() {
            watch::at(watch::OPEN);
            let dpi = display_for(&self.cfg.display).2;
            let made = Panel::open(self.monitor, dpi, self.g.direct(), preview_island(), shell::startup(), displays());
            watch::at(watch::EVENTS);
            match made {
                Ok(p) => self.panel = Some(Box::new(p)),
                Err(e) => shell::log(&format!("could not open the settings: {e}")),
            }
        }
        if let Some(p) = &mut self.panel {
            p.show();
        }
    }

    fn draw_panel(&mut self, dt: f32) {
        let Some(mut p) = self.panel.take() else { return };
        p.draw(&self.info(), dt);
        self.panel = Some(p);
    }

    fn info(&self) -> Info<'_> {
        Info {
            cfg: &self.cfg, st: &self.st, back: self.back, accent: self.accent, second: self.second, tone: self.tone.pos, system_accent: self.system_accent,
            windows_light: self.windows_light, clock: &self.clock, date: &self.date, fahrenheit: self.fahrenheit(), animate: self.animate, update: self.update.as_ref(), check: self.check, coming: self.coming.as_ref(), quiet: self.quiet.as_deref(), taken: &self.taken,
        }
    }

    /// Stops Windows' own pop-ups, or puts back what was there before.
    fn popups(&mut self, on: bool) {
        let to = if on {
            if self.cfg.popups_before.is_none() {
                self.cfg.popups_before = Some(self.quiet.clone().unwrap_or(quiet::OFF.into()));
            }
            quiet::ON.into()
        } else {
            self.cfg.popups_before.take().unwrap_or(quiet::OFF.into())
        };
        self.save = true;
        if let Some(t) = &self.quieter {
            let _ = t.send(quiet::Cmd::Use(to));
        } else if self.demo {
            self.quiet = Some(to);
        }
    }

    fn say(&mut self, s: &str) {
        if let Some(p) = &mut self.panel {
            p.say(s);
        }
    }

    /// Does what the menu or the settings window asked for.
    fn change(&mut self, d: Do) {
        trace::note(|| match &d {
            Do::Flag(_) | Do::Turn(..) | Do::Notch(_) | Do::Motion(_) | Do::Idle(_) | Do::When(..) | Do::Move(..) | Do::Music(_) | Do::Items(_) | Do::Solid(_) | Do::Source(_) | Do::Look(_) => format!("setting {d:?}"),
            _ => format!("setting {}", trace::kind(&d)),
        });
        let before = self.cfg.clone();
        let fahrenheit = self.fahrenheit();
        let mix = settings::mix_now(&self.cfg, self.back, self.accent);
        let c = &mut self.cfg;
        match d {
            Do::Flag(Flag::Startup) => {
                shell::set_startup(!matches!(shell::startup(), shell::Startup::On | shell::Startup::Admin));
                if let Some(p) = &mut self.panel {
                    p.set_startup(shell::startup());
                }
            }
            Do::Flag(Flag::QuietNow) => return self.toggle_quiet(),
            Do::Flag(f) => {
                let on = match f {
                    Flag::Hover => &mut c.hover,
                    Flag::Fullscreen => &mut c.minimise_fullscreen,
                    Flag::GameQuiet => &mut c.game_quiet,
                    Flag::PixelShift => &mut c.pixel_shift,
                    Flag::Glow => &mut c.glow,
                    Flag::Sound => &mut c.sound,
                    Flag::Volume => &mut c.volume,
                    Flag::Devices => &mut c.devices,
                    Flag::Connect => &mut c.connect_alerts,
                    Flag::History => &mut c.battery_history,
                    Flag::Sensors => &mut c.sensors,
                    Flag::Shelf => &mut c.shelf_on,
                    Flag::Clips => &mut c.clips,
                    Flag::Screens => &mut c.screens,
                    Flag::LightAll => &mut c.light_all,
                    Flag::Downloads => &mut c.downloads,
                    Flag::Progress => &mut c.progress,
                    Flag::AutoUpdate => &mut c.auto_update,
                    Flag::Greet => &mut c.greet,
                    Flag::Meetings => &mut c.meetings,
                    Flag::Detailed => &mut c.detailed_log,
                    Flag::Schedule => &mut c.quiet.schedule,
                    Flag::QuietCalls => &mut c.quiet.calls,
                    Flag::QuietCodes => &mut c.quiet.codes,
                    Flag::QuietAlarms => &mut c.quiet.alarms,
                    Flag::Keys => &mut c.keys.on,
                    Flag::Search => &mut c.keys.search,
                    Flag::Startup | Flag::QuietNow => return,
                };
                *on ^= true;
            }
            Do::Turn(d, v) => c.turn(d, v),
            Do::Notch(on) => c.notch = on,
            Do::Look(l) => (c.look, c.theme) = (l, None),
            Do::Theme(m) => {
                c.theme = Some(m);
                c.take_from(Source::Theme);
            }
            Do::Colour(p, h) => {
                let mut m = mix;
                // Until it is chosen on its own, the second colour goes with the first.
                if p == settings::Part::Accent && m.second == m.accent {
                    m.second = h;
                }
                *p.of(&mut m) = h;
                c.theme = Some(m);
                c.take_from(Source::Theme);
            }
            Do::Surprise => {
                c.theme = Some(Mix::surprise((now() * 1e6) as u64 ^ (unix() as u64) << 20));
                c.take_from(Source::Theme);
            }
            Do::Source(s) => c.take_from(s),
            Do::Solid(on) => c.true_black = on,
            Do::Idle(i) => c.idle = i,
            Do::Gaming(g) => c.gaming = Some(g),
            Do::Motion(m) => c.motion = m,
            Do::When(t, w) => c.items.set(t, w),
            Do::Move(t, to) => c.items.place(t, to),
            Do::Items(s) => c.items.choose(s),
            Do::Music(w) => c.music = w,
            Do::Lyrics(s) => c.lyrics = s,
            Do::Engine(e) => c.engine = e,
            Do::Spot(s) => c.search_in = s,
            Do::Fahrenheit(f) if f != fahrenheit => c.fahrenheit = Some(f),
            Do::Display(name) => c.display = name,
            Do::Device(id) => {
                if !c.hidden_devices.remove(&id) {
                    c.hidden_devices.insert(id);
                }
            }
            Do::Kind(name, k) => return self.correct(&name, k),
            Do::Rule(id, name, r) => c.apps.set(&id, &name, r),
            Do::Day(d) => c.quiet.days[d] ^= true,
            Do::Name => return self.ask(Ask::Name),
            Do::Greet => return self.greet(now(), true),
            Do::AddPerson => return self.ask(Ask::Person),
            Do::AddCalendar => return self.ask(Ask::Calendar),
            Do::DropCalendar(n) => return self.ask_agenda(agenda::Cmd::Drop(n)),
            Do::DropPerson(n) if n < c.quiet.people.len() => { c.quiet.people.remove(n); }
            Do::Combo(h, k) => c.keys.set(h, k),
            Do::SaveProfile => {
                let s = match self.st.audio.profile() {
                    None => "No sound device is in use",
                    Some(p) if c.profiles.iter().any(|q: &Profile| (&q.out, &q.mic) == (&p.out, &p.mic)) => "You already have this one",
                    Some(_) if c.profiles.len() >= MAX_PROFILES => "Remove one first",
                    Some(p) => {
                        c.profiles.push(p);
                        "Saved"
                    }
                };
                self.say(s);
            }
            Do::UseProfile(i) => return self.act(Act::Profile(i)),
            Do::RenameProfile(i) => return self.ask(Ask::Profile(i)),
            Do::DropProfile(i) if i < c.profiles.len() => { c.profiles.remove(i); }
            Do::Keep => {
                let s = if c.mixes.contains(&mix) {
                    "You already saved this one"
                } else if c.mixes.len() >= MAX_MIXES {
                    "Remove a saved one first"
                } else {
                    c.mixes.push(mix);
                    "Saved below"
                };
                self.say(s);
            }
            Do::Drop(n) if n < c.mixes.len() => { c.mixes.remove(n); }
            Do::Copy => {
                let ok = shell::copy(self.hwnd, &mix.code());
                self.say(if ok { "Copied. Send it to a friend" } else { "The clipboard is busy" });
            }
            Do::Paste => match shell::paste(self.hwnd).as_deref().map(|s| (Mix::read(s), Hex::read(s))) {
                Some((Some(m), _)) => return self.change(Do::Theme(m)),
                Some((_, Some(h))) => {
                    if let Some(p) = self.panel.as_ref().map(|p| p.part()) {
                        return self.change(Do::Colour(p, h));
                    }
                }
                _ => self.say("There is no colour on the clipboard"),
            },
            Do::Place => return self.ask(Ask::Place),
            Do::Here => c.place = None,
            Do::SetUp(on) => return self.popups(on),
            Do::Access => shell::open("ms-settings:privacy-notifications".into()),
            Do::Popups => shell::open("ms-settings:notifications".into()),
            Do::Samples => self.test_notifications(),
            Do::Forget => {
                c.habits.clear();
                c.apps.forget();
                self.say("Forgotten");
            }
            Do::ForgetBatteries => {
                self.st.history = History::default();
                self.keep_history();
                self.say("The battery history is deleted");
            }
            Do::Reset => {
                c.reset();
                self.say("Everything is as it was at first");
            }
            Do::Report => {
                if let Some(ui) = self.ui.clone().filter(|_| !std::mem::replace(&mut self.reporting, true)) {
                    let c = c.clone();
                    self.say("Writing the report\u{2026}");
                    std::thread::spawn(move || {
                        for_sending(&c);
                        ui.send(Msg::Reported);
                    });
                }
                return;
            }
            Do::Folder => return shell::open(shell::data_dir().to_string_lossy().into_owned()),
            Do::Check => {
                if let Some(t) = &self.updates {
                    let _ = t.send(update::Cmd::CheckNow);
                    self.check = settings::Check::Looking;
                }
            }
            Do::Update => return self.quit(Leave::Restart),
            Do::Install(place) => return self.install(place),
            Do::Show => if let Some(p) = install::program() { shell::reveal(p) },
            Do::Remove if !self.demo => return install::ask_to_remove(),
            Do::Link(u) => shell::open(u.into()),
            Do::Close => {
                watch::at(watch::CLOSE);
                self.panel = None;
                watch::at(watch::EVENTS);
                self.save = true;
            }
            _ => {}
        }
        self.follow(before);
    }

    /// Tells everyone concerned what is different now.
    fn follow(&mut self, before: Config) {
        let c = &self.cfg;
        if *c == before {
            return;
        }
        if c.devices != before.devices {
            if let Some(t) = &self.devices {
                let _ = t.send(devices::Cmd::Enable(c.devices));
            }
            if !c.devices {
                self.st.devices = Default::default();
            }
        }
        if let Some(ui) = self.ui.clone().filter(|_| c.shelf_on != before.shelf_on) {
            shelf::accept(self.hwnd, ui, c.shelf_on);
        }
        let screens = c.screens != before.screens;
        let lyrics = c.lyrics != before.lyrics;
        if c.clips != before.clips {
            if let Some(k) = &self.clipboard {
                k.send(clips::Cmd::On(c.clips));
            }
            self.st.clips = Default::default();
        }
        if c.sensors != before.sensors {
            self.st.sensors = Default::default();
            if c.sensors {
                self.st.sensors.sync(self.in_use.clone(), now());
            }
        }
        trace::set(c.detailed_log);
        if c.progress != before.progress {
            if let Some(t) = &self.installs {
                let _ = t.send(installs::Cmd::On(c.progress));
            }
            if !c.progress {
                self.st.progress = Default::default();
                self.sample = None;
            }
        }
        if c.auto_update != before.auto_update {
            if let Some(t) = &self.updates {
                let _ = t.send(update::Cmd::Auto(c.auto_update));
            }
        }
        if (c.weather(), &c.place) != (before.weather(), &before.place) {
            self.ask_weather(weather::Cmd::Want(c.weather(), c.place.clone()));
            (self.st.weather, self.st.no_weather) = (None, None);
        }
        if (&self.cfg.apps, &self.cfg.quiet) != (&before.apps, &before.quiet) {
            self.hush();
            self.st.sort_again(&self.cfg, now());
        }
        self.bind_keys();
        if !self.cfg.pixel_shift {
            self.shift = (0, 0);
        }
        if self.cfg.motion != before.motion {
            self.feel();
        }
        if (self.cfg.scale_percent, &self.cfg.display) != (before.scale_percent, &before.display) {
            self.display();
        }
        if lyrics {
            self.look_up();
        }
        if screens {
            self.keep_rate(false);
            self.start_screens();
            if self.demo && self.cfg.screens {
                self.st.screens = sample_screens();
            }
        }
        self.save = true;
        self.left_at = now();
        self.wake_up();
    }

    /// Local samples only; they never enter Notification Center.
    fn test_notifications(&mut self) {
        self.sample = self.cfg.progress.then(now);
        let mut list: Vec<Raw> = self.st.notices.iter().map(|n| n.raw.clone()).collect();
        list.retain(|r| r.id < SAMPLE_ID);
        self.st.dismiss(&(SAMPLE_ID..SAMPLE_ID + 8).collect::<Vec<_>>());
        self.st.sync(list.clone(), &self.cfg, now());
        list.extend(samples());
        self.st.expanded = false;
        self.msg(Msg::Notices(list));
    }
}

/// Where the pointer is on the screen.
fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    (p.x, p.y)
}

const SAMPLE_ID: u32 = 0xF100_0000;
/// Seconds to wait for the desktop.
const PATIENCE: f64 = 10.0;
/// Seconds after scrolling through lyrics until they follow the song again.
const READING: f64 = 5.0;
/// Seconds the island stays open after a shortcut opened it.
const KEY_OPEN: f64 = 8.0;
/// Seconds it stays open for a pointer that is beside it once it is open.
const FOLLOW: f64 = 2.0;
/// The same after the taskbar's menu, unless the pointer arrives.
const REACH: f64 = 5.0;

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

fn sample_words() -> Vec<(f64, String)> {
    let lines = ["City lights are falling asleep", "Only the road is awake", "One more turn and the sea comes in sight, silver under the last of the moon", "", "Keep the window open", "Let the night drive us home", "Nobody is waiting", "Nobody minds", "Keep the window open", "Let the night drive us home"];
    lines.iter().enumerate().map(|(i, s)| (62.0 + 4.0 * i as f64, s.to_string())).collect()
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
    Device { id: "e".into(), name: "Ear (2)".into(), class: Class::Earbuds, battery: Some(79), parts, link: Link::On, brand: Some(Brand::Nothing), gear: None, charging: false }
}

/// A week in which the sample devices were used and charged in turn.
fn sample_history(t: i64) -> History {
    let mut h = History::default();
    let mut all: Vec<Device> = sample_devices().into_iter().chain([sample_buds()]).collect();
    // Percent an hour of use takes, and hours since the charger, which each time fills 12% to 100% in two hours.
    let use_of: Vec<(f32, f32)> = all.iter().zip([2.6, 0.7, 1.6, 9.0]).map(|(d, rate)| {
        let level = d.battery.unwrap_or(0) as f32;
        (rate, if d.charging { 88.0 / rate + (level - 12.0) / 44.0 } else { (100.0 - level) / rate })
    }).collect();
    for k in (0..7 * 24 * 30).rev() {
        for (d, (rate, since)) in all.iter_mut().zip(&use_of) {
            let empty = 88.0 / rate;
            let x = (since - k as f32 / 30.0).rem_euclid(empty + 2.0);
            d.charging = x > empty;
            d.battery = Some(if d.charging { 12.0 + (x - empty) * 44.0 } else { 100.0 - x * rate }.round() as u8);
        }
        h.note(all.iter(), t - k as i64 * 120);
    }
    h
}

/// A minute of readings with the moment of each.
fn sample_stats() -> impl Iterator<Item = (f64, Reading)> {
    let t0 = now() - 62.0;
    (0..62).map(move |i| {
        let t = i as f32;
        let wave = |a: f32, b: f32| 0.5 + 0.3 * (t * a).sin() + 0.2 * (t * b + 1.0).sin();
        (t0 + i as f64, Reading {
            cpu: 0.08 + 0.35 * wave(0.21, 0.83), gpu: Some(0.2 + 0.5 * wave(0.11, 0.47)), memory: (((14.2 + 1.2 * wave(0.05, 0.13)) * 1.074e9) as u64, 34_270_000_000),
            disk: (412_000_000_000, 999_000_000_000), net: (4.0e6 * wave(0.31, 1.1).powi(3), 6.0e5 * wave(0.4, 0.9)), up: 275_000,
        })
    })
}

fn sample_meetings(app: &mut App) {
    use crate::core::agenda::Event;
    let u = unix() / 60 * 60;
    let e = |title: &str, at: i64, long: i64, place: &str, link: bool| Event { title: title.into(), start: u + at * 60, end: u + (at + long) * 60, place: place.into(), link: link.then(|| "https://meet.google.com/abc-defg-hij".into()), all_day: false };
    app.st.agenda.set(vec![e("Weekly planning", 9, 45, "Room 4", true), e("Lunch with Ana", 160, 60, "Harbour", false), e("Design review", 1500, 30, "", true), e("Dentist", 4400, 30, "", false), e("Call with Lee", 9000, 30, "", false)]);
    app.st.calendars = vec![crate::core::agenda::Known { name: "Work".into(), state: Ok(5) }];
    app.cfg.meetings = false; // No card and no sound here.
    app.meetings(now());
    app.cfg.meetings = true;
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

fn sample_mouse() -> State {
    let o = |topic, names: &[&'static str], now| Choice { topic, options: names.iter().enumerate().map(|(i, n)| (i as u8, (*n).into())).collect(), now };
    State {
        choices: vec![
            o(Topic::Profile, &["1", "2", "3", "4"], Some(1)),
            o(Topic::Rate, &["125", "250", "500", "1K", "2K", "4K", "8K"], Some(5)),
            o(Topic::Dpi, &["800", "1600", "3200"], Some(1)),
            o(Topic::DpiStep, &["–100", "–50", "+50", "+100"], None),
        ],
        ..Default::default()
    }
}

fn preview_island() -> Island {
    let mut i = Island::default();
    i.set_media(Some(sample_media()), now());
    i.audio = Audio { outputs: vec![], ..sample_audio() };
    i
}

fn sample_screens() -> Displays {
    let d = |id: &str, name: &str, size, main, hz, rates: &[u32], levels: &[(Shine, u32, u32)]| Shown {
        id: id.into(), gdi: format!(r"\\.\DISPLAY{id}"), name: name.into(), size, main, hz, rates: rates.into(), levels: levels.iter().map(|l| (l.0, Lit { now: l.1, most: l.2 })).collect(), ..Default::default()
    };
    let all = [(Shine::Brightness, 70, 100), (Shine::Contrast, 75, 100), (Shine::Volume, 30, 100), (Shine::Preset, 5, 11), (Shine::Picture, 0, 5), (Shine::Red, 50, 100), (Shine::Green, 48, 100), (Shine::Blue, 52, 100), (Shine::Input, 15, 18)];
    Displays {
        list: vec![
            Shown { hdr: Some(false), asked: true, ..d("1", "ROG PG32UCDM", (3840, 2160), true, 240, &[60, 100, 120, 144, 165, 240], &all) },
            Shown { asked: true, ..d("2", "DELL U2723QE", (3840, 2160), false, 60, &[50, 60], &all[..2]) },
        ],
        night: Some(Night { on: false, warmth: 0.48 }),
        ..Default::default()
    }
}

fn sample_audio() -> Audio {
    use crate::core::audio::{AppSound, Endpoint};
    let e = |id: &str, name: &str, kind, default| Endpoint { id: id.into(), name: name.into(), full: name.into(), form: kind, guess: kind, kind, default };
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
    now(); // The clock starts here.
    let opened = shell::own_age();
    let args: Vec<String> = std::env::args().collect();
    // Before anything else: this runs with Windows' own rights, and must not listen to other words.
    if let Some(code) = install::job(&args) {
        std::process::exit(code);
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Ole::OleInitialize(None); // Files can only be dragged with this.
    }
    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        return snapshot(args.get(i + 1).map_or(".", |s| s.as_str()));
    }
    if let Some(i) = args.iter().position(|a| a == "--film") {
        return record(args.get(i + 1).map_or(".", |s| s.as_str()));
    }
    if args.iter().any(|a| a == "--report") {
        return report();
    }
    if let Some(i) = args.iter().position(|a| a == "--check") {
        // Asked by the version before this one: does this start, and is it the right one?
        std::process::exit((args.get(i + 1).map(String::as_str) != Some(update::VERSION)) as i32);
    }
    install::name_itself();
    guard::arm();
    if let Some(code) = install::asked(&args) {
        std::process::exit(code);
    }
    // One copy at a time.
    let again = args.iter().any(|a| a == shell::AGAIN || a == guard::CRASHED);
    let mut tries = if again { 50 } else { 1 };
    let lock = loop {
        let lock = unsafe { CreateMutexW(None, false, install::LOCK)? };
        if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            break lock;
        }
        let _ = unsafe { CloseHandle(lock) };
        tries -= 1;
        if tries == 0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100)); // The one that crashed is on its way out.
    };
    let demo = args.iter().any(|a| a == "--demo");
    let signed_in = args.iter().any(|a| a == shell::SIGN_IN);
    if signed_in && matches!(shell::startup(), shell::Startup::Off | shell::Startup::Barred) {
        return Ok(()); // Switched off since, in Task Manager or elsewhere.
    }
    let path = shell::data_dir().join("settings.json");
    let mut cfg = Config::load(&path);
    trace::set(cfg.detailed_log);
    if !demo {
        match guard::begin(&args) {
            guard::Next::Go => {}
            guard::Next::Stop => return Ok(()),
            guard::Next::Back => {
                shell::log(&format!("update: {} does not run here, going back to the version before", update::VERSION));
                cfg.failed_update = update::VERSION.into();
                let _ = cfg.save(&path);
                keep::finish();
                let _ = unsafe { CloseHandle(lock) }; // Lets that one start.
                update::restart(false, false);
                return Ok(());
            }
        }
    }
    super::gfx::warm();
    let scale = display_for(&cfg.display).2 * cfg.scale_percent as f32 / 100.0;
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
    install::refresh();
    shell::mend_startup();
    trace::note(|| format!("starts with Windows {:?}", shell::startup()));
    let updated = args.iter().any(|a| a == "--updated");
    if !again && !updated && !demo {
        shell::log(&format!("started {}, {}", if signed_in { "at sign-in" } else { "by hand or Windows' list" }, shell::desktop_age().map_or("before the desktop".into(), |s| format!("{s:.0} s after the desktop"))));
        trace::note(|| format!("loaded in {opened:.2} s, ready to draw {:.2} s later", now()));
        app.greeter.from = 0.0;
        app.st.opening = app.animate.then_some(f64::INFINITY);
    }
    let ui = Ui { tx, hwnd: hwnd.0 as isize };
    app.ui = Some(ui.clone());
    app.bind_keys();
    app.hush();
    shelf::accept(hwnd, ui.clone(), app.cfg.shelf_on);
    app.shelf();
    app.clipboard = clips::start(ui.clone(), app.cfg.clips);
    let words = args.iter().position(|a| a == "--lyrics").and_then(|i| args.get(i + 1).cloned());
    if !demo || words.is_some() {
        app.lyrics = Some(lyrics::start(ui.clone(), words));
    }
    if demo {
        app.quiet = Some(quiet::OFF.into());
        app.st.sync(vec![], &app.cfg, now());
        app.st.set_media(Some(sample_media()), now());
        app.look_up();
        app.st.audio = sample_audio();
        app.st.screens = sample_screens();
        app.device_news(sample_devices().into_iter().take(2).chain([sample_buds()]).collect(), now());
        app.st.weather = Some(sample_weather());
        app.st.history = sample_history(unix());
        sample_stats().for_each(|r| app.st.stats.push(r.1, r.0));
        if !args.iter().any(|a| a == "--calm") {
            app.test_notifications();
        }
        if args.iter().any(|a| a == "--listen") {
            // The made-up music with the bars of what really plays, to measure them.
            let (sound, peak) = audio::start(ui.clone());
            (app.audio, app.peak) = (Some(sound), peak);
        }
        if args.iter().any(|a| a == "--installing") {
            app.sample = Some(now());
        }
    } else {
        app.start_screens();
        app.st.history = History::load(&app.path.with_file_name("batteries.json"));
        app.notify = Some(notify::start(ui.clone()));
        app.media = Some(media::start(ui.clone()));
        let (sound, peak) = audio::start(ui.clone());
        (app.audio, app.peak) = (Some(sound), peak);
        sensors::start(ui.clone());
        downloads::start(ui.clone());
        app.installs = Some(installs::start(ui.clone(), app.cfg.progress));
        let quiet = quiet::start(ui.clone());
        let _ = quiet.send(quiet::Cmd::Look);
        app.quieter = Some(quiet);
        app.covers = Some(shell::fullscreen(ui.clone()));
        app.stats = Some(stats::start(ui.clone()));
        app.devices = Some(devices::start(ui.clone(), app.cfg.devices));
        // Windows may ask whether it can share the place: not on top of the first card.
        let ready = app.cfg.weather() && !app.st.welcome;
        app.weather = Some(weather::start(ui.clone(), ready, app.cfg.place.clone()));
        app.agenda = Some(agenda::start(ui.clone(), args.iter().position(|a| a == "--calendar").and_then(|i| args.get(i + 1).cloned())));
        let from = args.iter().position(|a| a == "--update-from").and_then(|i| args.get(i + 1).cloned());
        app.headset = Some(headset::start(ui.clone()));
        app.gear = Some(gear::start(ui.clone()));
        app.updates = Some(update::start(ui.clone(), app.cfg.auto_update, app.cfg.failed_update.clone(), from));
        if args.iter().any(|a| a == "--updated") {
            app.st.show_hud(Hud::Update(UpdateNews::Updated(update::VERSION.into())), now());
        }
    }
    let _ = unsafe { RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) };
    shell::tray(hwnd, WM_TRAY, true);
    if args.iter().any(|a| a == "--settings") {
        app.open_settings();
        if let Some(p) = app.panel.as_mut().filter(|_| args.iter().any(|a| a == "--updated")) {
            p.turn(settings::Tab::About);
        }
    }
    let number = |w: &str| args.iter().position(|a| a == w).and_then(|i| args.get(i + 1)?.parse::<f64>().ok());
    let r = main_loop(&mut app, number("--seconds"), number("--fault"));
    shell::tray(hwnd, WM_TRAY, false);
    if let Some((x, d)) = app.st.screens.trial.take().and_then(|x| Some((x.before, app.st.screens.get(&x.id)?.gdi.clone()))).filter(|_| !demo) {
        display::rate(&d, x, false); // Nobody is there to ask any more.
    }
    guard::ends_well();
    // Nobody answers its clicks from here on, and after an update this copy stays a while to see
    // whether the new one runs.
    let settings = app.panel.take().is_some();
    watch::at(watch::ASLEEP);
    if app.save {
        keep::write(app.path.clone(), app.cfg.text());
    }
    if app.cfg.battery_history {
        app.keep_history();
    }
    keep::finish();
    if app.leave == Leave::Move {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = CloseHandle(lock); // Lets the installed copy start.
        }
        let started = install::program().is_some_and(|p| {
            let mut c = std::process::Command::new(p);
            if settings {
                c.arg("--settings"); // They were open, and now say where it lives.
            }
            c.arg(shell::AGAIN).spawn().is_ok()
        });
        if !started {
            shell::log("install: the installed program does not start");
            update::restart(false, settings);
        }
    } else if let (true, Some(UpdateNews::Ready(v))) = (app.leave != Leave::Nothing, app.update.clone()) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = CloseHandle(lock); // Lets the next copy start.
        }
        finish_update(&mut app, &v, settings);
    }
    r
}

fn finish_update(app: &mut App, v: &str, settings: bool) {
    let changed = update::swap();
    match &changed {
        Ok(()) => shell::log(&format!("update: {} replaced by {v}", update::VERSION)),
        Err(e) => shell::log(&format!("update: could not replace the program: {e}")),
    }
    let restart = app.leave == Leave::Restart;
    if changed.is_ok() && (!restart || update::restart(true, settings)) {
        return;
    }
    // Carry on with this version and leave that one alone.
    shell::log(&format!("update: staying on {}", update::VERSION));
    app.cfg.failed_update = v.into();
    let _ = app.cfg.save(&app.path);
    if restart {
        update::restart(false, settings);
    }
}

fn main_loop(app: &mut App, end: Option<f64>, fault: Option<f64>) -> Result<()> {
    let mut m = MSG::default();
    let mut moving = true;
    let mut film = Film::default();
    let (mut drawn, mut previewed) = (0.0, 0.0);
    watch::start();
    // Pictures are due every few milliseconds, also while a game keeps the processor busy.
    unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
    app.pace.start(now());
    loop {
        let panel = |app: &App| app.panel.as_ref().is_some_and(|p| p.busy());
        let offer = |app: &App| app.menu.as_ref().is_some_and(|m| m.0.busy());
        let bar = |app: &App| app.bar.as_ref().is_some_and(|b| b.busy());
        if !moving && !app.dirty && !panel(app) && !offer(app) && !bar(app) {
            watch::at(watch::ASLEEP);
            film.cut(app);
            if app.bars_on {
                // Follows the music at about 60 pictures a second.
                unsafe { MsgWaitForMultipleObjectsEx(None, 15, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
                // A quiet moment needs no new picture.
                let code = app.peak.code();
                app.dirty |= !(app.only_bars && app.peak.bars().is_some() && code == app.bars_were);
                app.bars_were = code;
            } else {
                // Sleeps here, using no processor time, until something happens.
                if !unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
                    return Ok(());
                }
                watch::at(watch::MESSAGES);
                unsafe {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                app.pace.start(now());
            }
        }
        // One picture for each refresh. Waits first, so that what follows uses the newest input
        // and is shown at the very next one, whatever the monitor's rate.
        watch::at(watch::WAIT);
        drawn = clock::follow(drawn, app.hz);
        watch::at(watch::MESSAGES);
        // A mouse can send thousands of messages a second. They must not hold up the picture.
        let from = now();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            if m.message == WM_QUIT {
                return Ok(());
            }
            unsafe {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if now() - from > 0.002 {
                break;
            }
        }
        watch::at(watch::EVENTS);
        while let Some(e) = next_event() {
            let (from, what) = (now(), if trace::on() { e.name() } else { "" });
            app.on(e);
            if !what.is_empty() && now() - from > 0.012 {
                trace::note(|| format!("slow: {what} took {:.0} ms", 1000.0 * (now() - from)));
            }
        }
        if fault.is_some_and(|f| now() > f) {
            if std::env::args().any(|a| a == "--hard") {
                unsafe { (std::hint::black_box(8usize) as *mut u8).write_volatile(1) } // As a driver would.
            }
            panic!("asked for, as a test");
        }
        if end.is_some_and(|e| now() > e) {
            film.tell(app, true);
            return Ok(());
        }
        let (island, settings, menu, search) = (moving || app.dirty, panel(app), offer(app), bar(app));
        if !island && !settings && !menu && !search {
            continue;
        }
        let t = now();
        let dt = app.pace.step(t);
        if island {
            app.dirty = false;
            watch::at(watch::STEP);
            moving = app.step(dt);
            app.g.still = !moving;
            watch::at(watch::DRAW);
            app.draw();
            let late = film.shot(t, now() - t, moving, app.hz);
            app.even = (app.even.0 + late as u32, app.even.1 + moving as u32);
            // Its preview follows the island, but not the beat of the music.
            if let Some(p) = app.panel.as_mut().filter(|p| if moving { t - previewed > p.pace() } else { !app.bars_on }) {
                previewed = t;
                p.refresh();
            }
        }
        if menu {
            app.draw_menu(dt);
        }
        if search {
            app.draw_bar(dt);
        }
        if settings {
            watch::at(watch::SETTINGS);
            let from = now();
            app.draw_panel(dt);
            film.side = (film.side.0 + 1, film.side.1 + now() - from);
        }
    }
}

/// The next thing that happened. Of several moves in a row only the last one counts.
fn next_event() -> Option<Ev> {
    let moves = |e: &Ev| match e {
        Ev::Move(..) => 1,
        Ev::Panel(settings::Ev::Move(..)) => 2,
        Ev::Offer(_, menu::Ev::Move(..)) => 3,
        Ev::Bar(_, bar::Ev::Move(..)) => 4,
        _ => 0,
    };
    EVENTS.with(|q| {
        let mut q = q.borrow_mut();
        let mut e = q.pop_front()?;
        while moves(&e) != 0 && q.front().is_some_and(|n| moves(n) == moves(&e)) {
            e = q.pop_front()?;
        }
        Some(e)
    })
}

/// How evenly motion was shown, for the log.
#[derive(Default)]
struct Film {
    last: Option<f64>,
    gaps: Vec<f32>,
    frames: u64,
    work: f64,
    told: Option<f64>,
    /// Pictures of the settings window, and how long they took.
    side: (u64, f64),
}

impl Film {
    /// Returns whether this picture came late.
    fn shot(&mut self, t: f64, work: f64, moving: bool, hz: f64) -> bool {
        self.frames += 1;
        self.work += work;
        if let Some(l) = self.last.filter(|_| self.gaps.len() < 20_000) {
            self.gaps.push((t - l) as f32);
        }
        let late = self.last.is_some_and(|l| t - l > 1.5 / hz.max(20.0));
        self.last = moving.then_some(t);
        late
    }

    /// Everything stands still. Writes a line now and then.
    fn cut(&mut self, app: &App) {
        self.last = None;
        if self.gaps.len() > 400 && self.told.is_none_or(|t| now() - t > 1800.0) {
            self.tell(app, false);
        }
    }

    fn tell(&mut self, app: &App, end: bool) {
        self.told = Some(now());
        let (p, n) = (1.0 / app.hz.max(20.0) as f32, self.gaps.len());
        let count = |f: &dyn Fn(f32) -> bool| self.gaps.iter().filter(|g| f(**g)).count();
        let (late, early) = (count(&|g| g > 1.5 * p), count(&|g| g < 0.6 * p));
        let worst = self.gaps.iter().fold(0.0f32, |a, b| a.max(*b)) * 1000.0;
        // The usual distance between two pictures tells how often the screen really shows a new one.
        let mut all = self.gaps.clone();
        all.sort_by(f32::total_cmp);
        let usual = all.get(all.len() / 2).map_or(0.0, |g| 1.0 / g.max(0.0005));
        shell::log(&format!(
            "{}{} frames, {:.2} ms each, {}x{} {} at {:.0} Hz, {late} late and {early} early of {n} moving frames, longest {worst:.0} ms, {} beats missed, usually {usual:.0} a second, Windows at {:.0} Hz, {} beats passed{}",
            if end { format!("ran {:.0}s, ", now()) } else { "motion: ".into() },
            self.frames, self.work * 1000.0 / self.frames.max(1) as f64, app.g.px.0, app.g.px.1, if app.g.direct() { "direct" } else { "through memory" }, app.hz, clock::MISSED.swap(0, std::sync::atomic::Ordering::Relaxed), clock::windows_rate(), clock::PASSED.swap(0, std::sync::atomic::Ordering::Relaxed),
            if self.side.0 > 0 { format!(", settings {} times, {:.2} ms each", self.side.0, self.side.1 * 1000.0 / self.side.0 as f64) } else { String::new() }
        ));
        *self = Film { told: self.told, ..Film::default() };
    }
}

/// A report without personal details, shown to the user beside a page where it can be sent. Nothing leaves this PC by itself.
fn for_sending(cfg: &Config) {
    let who: Vec<String> = ["USERNAME", "COMPUTERNAME"].iter().filter_map(|n| std::env::var(n).ok()).collect();
    let mut s = String::from("This is for the public page of FlowIsland problems. Towns, people, files and app names are left out. Look through it before you send it.\n\n");
    s += &report_text(cfg);
    s += &format!("\nSettings\n{}\n", crate::core::privacy::settings(cfg));
    for (title, p) in [("Log", shell::data_dir().join("log.txt"))].into_iter().chain(keep::trace_files().map(|p| ("Detailed log", p))) {
        let b = std::fs::read(p).unwrap_or_default();
        s += &format!("\n{title}\n{}\n", String::from_utf8_lossy(&b[b.len().saturating_sub(1 << 20)..]));
    }
    let p = shell::data_dir().join("FlowIsland report.txt");
    match crate::core::files::write(&p, &crate::core::privacy::clean(&s, &crate::core::privacy::secrets(cfg, &who))) {
        Ok(()) => {
            shell::reveal(p);
            shell::open(format!("https://github.com/ox1d3x3/flowisland/issues/new?body=What%20happened%3A%0A%0A%0AWhat%20I%20did%20just%20before%3A%0A%0A%0ADrag%20%22FlowIsland%20report.txt%22%20here%3A%0A%0A%0AVersion%20{}", update::VERSION));
        }
        Err(e) => shell::log(&format!("could not write the report: {e}")),
    }
}

/// Writes what the app can see to `report.txt` beside the settings, for bug reports.
fn report() -> Result<()> {
    let s = report_text(&Config::load(&shell::data_dir().join("settings.json")));
    let p = shell::data_dir().join("report.txt");
    let _ = std::fs::create_dir_all(shell::data_dir());
    if let Err(e) = std::fs::write(&p, s) {
        shell::log(&format!("could not write the report: {e}"));
    }
    Ok(())
}

fn report_text(cfg: &Config) -> String {
    let (tx, rx) = channel();
    let (sound, peak) = audio::start(Ui { tx, hwnd: 0 });
    let mut s = format!(
        "FlowIsland {}\nThis PC's battery {:?}\nOn the island {:?}, read wireless devices {}, left off {}\n{}",
        env!("CARGO_PKG_VERSION"), system::battery(), cfg.items.when(Thing::Batteries), cfg.devices, cfg.hidden_devices.len(), devices::report()
    );
    s += &format!("\nStarts with Windows {:?}, installed {}", shell::startup(), install::here().is_some());
    s += &format!("\nHow busy {:?}", stats::once());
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
    let _ = sound.send(audio::Cmd::Meter(audio::Follow::Bars));
    let mut most: Option<[f32; 4]> = None;
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        if let Some(b) = peak.bars() {
            let m = most.get_or_insert_default();
            m.iter_mut().zip(b).for_each(|(m, b)| *m = m.max(b));
        }
    }
    let _ = sound.send(audio::Cmd::Meter(audio::Follow::Nothing));
    s += &match most {
        Some(m) => format!("  music bars, highest within a second: {:.2} {:.2} {:.2} {:.2}\n", m[0], m[1], m[2], m[3]),
        None => "  music bars: only the loudness is known\n".into(),
    };
    s += &display::report();
    s += &format!("Do not disturb\n  {}\n", quiet::probe());
    s += &format!("Installed\n  {}\n", install::probe());
    s += &format!("Updates\n  {}\n", update::probe());
    if cfg.weather() {
        s += &format!("Weather service {}\n", weather::check());
    }
    if cfg.lyrics != Show::Off {
        s += &format!("Lyrics {}\n", lyrics::check());
    }
    s
}

/// Development aid: plays a short story on the real island and writes every picture, for the
/// demo in the readme. `tools/demo.py` puts them together.
fn record(dir: &str) -> Result<()> {
    const FPS: f64 = 100.0 / 3.0;
    film(1.0);
    let hwnd = window(w!("FlowIslandFilm"), false)?;
    let (_tx, rx) = channel();
    let mut app = App::new(hwnd, Gfx::new(CANVAS_W, CANVAS_H, 2.0, false)?, rx, Config { notch: std::env::args().any(|a| a == "--notch"), ..Default::default() }, PathBuf::new(), true)?;
    (app.animate, app.fahrenheit, app.clock, app.date) = (true, false, "9:41".into(), "Thu 31 Dec".into());
    app.battery = None;
    app.st.sync(vec![], &app.cfg, now());
    app.st.audio = Audio { outputs: vec![], mic: None, ..sample_audio() };
    let mut near = sample_devices();
    near.truncate(2);
    let late = near.remove(0);
    app.st.devices.sync(near.clone(), 20);
    app.st.weather = Some(sample_weather());
    let mut panel = settings::Panel::picture(1.6, preview_island())?;
    let mut list = String::new();
    let (mut t, mut n) = (1.0, 0u32);
    let mut hand = (760.0f32, 420.0f32);
    // Moves the pointer to a place on a desktop of 1000 by 620, then lets time pass.
    // `open` is how far the settings window has come in.
    let mut play = |app: &mut App, panel: &mut settings::Panel, to: (f32, f32), secs: f64, open: Option<(f32, f32)>, press: bool| {
        let from = hand;
        let frames = (secs * FPS).round() as u32;
        let travel = if to == from { 0.0 } else { 0.45 * FPS as f32 };
        for i in 0..frames {
            let k = if travel > 0.0 { ((i + 1) as f32 / travel).min(1.0) } else { 1.0 };
            let k = k * k * (3.0 - 2.0 * k);
            hand = (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
            t += 1.0 / FPS;
            film(t);
            // The island is in the middle of the desktop, at its top.
            let p = (hand.0 - (1000.0 - CANVAS_W) / 2.0, hand.1);
            let r = app.rect();
            let over = Rect::new(r.x - 4.0, 0.0, r.w + 8.0, r.y + r.h + 4.0).has(p);
            if over && app.pointer.is_none() {
                app.hover.left();
                app.hover.moved((i32::MAX / 2, 0), true, t);
            }
            if !over && app.pointer.is_some() {
                app.hover.left();
                app.left_at = t;
            }
            app.pointer = over.then_some(p);
            app.active_at = t;
            app.g.still = !app.step((1.0 / FPS) as f32);
            app.draw();
            let r = app.rect();
            let rows = (((r.y + r.h + 4.0) * 2.0) as usize).min(app.g.px.1 as usize);
            let all = app.g.pixels();
            let _ = std::fs::write(format!("{dir}/i{n:04}"), &all[..rows * app.g.px.0 as usize * 4]);
            let mut window = -1.0;
            if let Some((a, b)) = open {
                window = a + (b - a) * ((i + 1) as f32 / (0.4 * FPS as f32)).min(1.0);
                // The window is drawn at 0.8 of its size, 90 down and 148 in.
                let q = ((hand.0 - 148.0) / 0.8, (hand.1 - 90.0) / 0.8);
                panel.point(Some(q));
                panel.draw(&app.info(), (1.0 / FPS) as f32);
                let _ = std::fs::write(format!("{dir}/w{n:04}"), panel.pixels().1);
            }
            let c = view::radius(&r, &app.cfg);
            list += &format!("{} {} {} {} {c} {} {} {} {window}\n", r.x, r.y, r.w, r.h, hand.0, hand.1, (press && k >= 1.0 && i < frames / 2 + 6) as u8);
            n += 1;
        }
    };
    let away = (700.0, 470.0);
    // It comes in and says hello.
    (app.user, app.greeter.from) = ("Sam".into(), 0.0);
    app.st.opening = Some(1.3);
    play(&mut app, &mut panel, away, 9.3, None, false);
    app.st.brief = None;
    play(&mut app, &mut panel, away, 1.0, None, false);
    // Rest on the island and it opens. Then choose the weather.
    play(&mut app, &mut panel, (500.0, 24.0), 1.5, None, false);
    if let Some(r) = app.hits.iter().find(|h| h.act == Act::Page(Page::Weather)).map(|h| h.r) {
        let at = (r.x + r.w / 2.0 + (1000.0 - CANVAS_W) / 2.0, r.y + r.h / 2.0);
        play(&mut app, &mut panel, at, 0.7, None, true);
        app.act(Act::Page(Page::Weather));
        play(&mut app, &mut panel, at, 2.2, None, false);
    }
    play(&mut app, &mut panel, away, 1.7, None, false);
    // A headset connects.
    near.insert(0, late.clone());
    app.device_news(near.clone(), now());
    app.st.show_hud(Hud::Device(DeviceNews::Connected, late), now());
    play(&mut app, &mut panel, away, 2.4, None, false);
    // A code arrives.
    app.st.sync(samples().into_iter().filter(|r| r.title == "Security code").collect(), &app.cfg, now());
    play(&mut app, &mut panel, away, 2.4, None, false);
    app.st.end_peek();
    app.st.dismiss(&(SAMPLE_ID..SAMPLE_ID + 8).collect::<Vec<_>>());
    // Music, and the whole panel.
    app.st.set_media(Some(Media { at: now(), ..sample_media() }), now());
    play(&mut app, &mut panel, away, 1.2, None, false);
    play(&mut app, &mut panel, (470.0, 26.0), 3.0, None, false);
    play(&mut app, &mut panel, away, 1.5, None, false);
    // The wheel.
    play(&mut app, &mut panel, (500.0, 24.0), 0.55, None, false);
    for _ in 0..12 {
        app.hover.left();
        if let Some(l) = &mut app.st.audio.out {
            l.at = (l.at + 0.02).min(1.0);
        }
        app.st.show_volume(now());
        play(&mut app, &mut panel, (500.0, 24.0), 0.09, None, false);
    }
    play(&mut app, &mut panel, away, 1.6, None, false);
    // Themes.
    play(&mut app, &mut panel, away, 0.9, Some((0.0, 1.0)), false);
    for (theme, at) in [("Neon", (640.0, 385.0)), ("Aurora", (386.0, 385.0)), ("Lavender", (512.0, 460.0)), ("Ember", (640.0, 460.0)), ("Midnight", (770.0, 305.0))] {
        play(&mut app, &mut panel, at, 0.5, Some((1.0, 1.0)), true);
        app.cfg.theme = THEMES.iter().find(|t| t.0 == theme).map(|t| t.1);
        play(&mut app, &mut panel, at, 0.75, Some((1.0, 1.0)), false);
    }
    app.st.media = None;
    app.cfg.theme = None;
    play(&mut app, &mut panel, (760.0, 420.0), 1.0, Some((1.0, 0.0)), false);
    let _ = std::fs::write(format!("{dir}/list.txt"), list);
    Ok(())
}

/// Development aid: writes each state as raw BGRA so the design can be reviewed.
fn snapshot(dir: &str) -> Result<()> {
    let hwnd = window(w!("FlowIslandSnapshot"), false)?;
    let (_tx, rx) = channel();
    let mut app = App::new(hwnd, Gfx::new(CANVAS_W, CANVAS_H, 2.0, false)?, rx, Config::default(), PathBuf::new(), true)?;
    app.cfg.items.set(Thing::Batteries, When::Off);
    app.animate = true;
    app.clock = "6:19".into();
    app.date = "Thu 31 Dec".into();
    app.battery = Some((82, false));
    app.st.sync(vec![], &app.cfg, now());
    // `--only 46,8` draws just the states whose names begin like that.
    let only = std::env::args().skip_while(|a| a != "--only").nth(1).unwrap_or_default();
    let shot = |app: &mut App, name: &str| {
        if !only.split(',').any(|o| name.starts_with(o)) {
            return;
        }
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
    app.cfg.items.set(Thing::Batteries, When::Always);
    for (i, k) in kinds.chunks(4).enumerate() {
        app.st.devices = Default::default();
        app.st.devices.sync(k.iter().enumerate().map(|(n, k)| Device { id: k.1.into(), name: k.1.into(), class: k.0, battery: Some(92 - 27 * n as u8), charging: n == 1, link: Link::On, ..Default::default() }).collect(), 20);
        shot(&mut app, &format!("{}-icons", 34 + i));
    }
    app.st.devices = Default::default();
    app.cfg.items.set(Thing::Batteries, When::Off);
    shot(&mut app, "01-idle");
    app.cfg.notch = true;
    shot(&mut app, "02-notch-idle");
    app.cfg.notch = false;
    app.st.welcome = true;
    shot(&mut app, "03-welcome");
    app.st.welcome = false;
    app.st.sync(samples(), &app.cfg, now());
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
    app.st.sync(vec![], &app.cfg, now());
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
    app.st.sync(samples(), &app.cfg, now());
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
    app.st.show_hud(Hud::Device(DeviceNews::Empty, Device { battery: Some(7), ..d[1].clone() }), now() + 60.0);
    shot(&mut app, "231-device-empty");
    app.st.tick(now() + 100.0, false);
    app.st.show_hud(Hud::Output("Arctis Nova 7".into()), now() + 60.0);
    shot(&mut app, "24-output");
    app.st.tick(now() + 100.0, false);
    app.st.show_hud(Hud::Update(UpdateNews::Updated("1.0.1".into())), now() + 60.0);
    shot(&mut app, "32-updated");
    app.st.show_hud(Hud::Update(UpdateNews::Ready("1.0.1".into())), now() + 60.0);
    shot(&mut app, "33-update-ready");
    app.st.tick(now() + 100.0, false);
    app.cfg.items.set(Thing::Batteries, When::Always);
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
    app.metering = audio::Follow::Loudness;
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
    app.st.sync(vec![], &app.cfg, now());
    app.st.sync(samples(), &app.cfg, now());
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
    let mut mouse = sample_devices().remove(1);
    mouse.name = "ATK A9 Air".into();
    mouse.gear = Some(crate::core::gear::Gear::Logitech { device: 1 });
    app.st.devices.sync(vec![mouse], 5);
    app.st.headset = Some(("b".into(), Status::Ready(sample_mouse())));
    app.pointer = Some((250.0, 200.0));
    shot(&mut app, "441-mouse");
    app.st.headset = Some(("b".into(), Status::Failed));
    shot(&mut app, "442-mouse-asleep");
    app.st.devices.sync(sample_devices().into_iter().take(2).chain([sample_buds()]).collect(), 20);
    app.st.page = Page::Home;
    app.pointer = Some((390.0, 270.0));
    shot(&mut app, "45-panel-headset");
    app.st.page = Page::Devices;
    app.st.history = sample_history(unix());
    app.pointer = Some((390.0, 80.0));
    shot(&mut app, "46-devices");
    app.act(Act::Battery("b".into()));
    shot(&mut app, "461-battery");
    app.act(Act::Battery("e".into()));
    app.st.days = 1;
    shot(&mut app, "462-battery-day");
    app.st.weather = Some(sample_weather());
    app.fahrenheit = false;
    app.go(Page::Weather);
    app.pointer = None;
    shot(&mut app, "47-weather");
    app.go(Page::Calendar);
    shot(&mut app, "48-calendar");
    sample_meetings(&mut app);
    app.go(Page::Calendar);
    shot(&mut app, "481-meetings");
    app.go(Page::Home);
    shot(&mut app, "482-panel-meeting");
    app.st.expanded = false;
    shot(&mut app, "483-idle-meeting");
    let music = app.st.media.take();
    shot(&mut app, "486-idle-meeting-alone");
    app.st.media = music;
    let mut e = app.st.agenda.list[0].clone();
    app.st.show_hud(Hud::Meeting(e.clone(), crate::core::agenda::Stage::Soon), now() + 60.0);
    shot(&mut app, "484-meeting-soon");
    e.start = unix();
    (e.link, e.title) = (None, "A meeting with a rather long name that has no room".into());
    app.st.close_hud();
    app.st.show_hud(Hud::Meeting(e, crate::core::agenda::Stage::Now), now() + 60.0);
    shot(&mut app, "485-meeting-now");
    app.st.close_hud();
    (app.st.agenda, app.st.meeting, app.st.expanded) = (Default::default(), None, true);
    app.st.calendars.clear();
    app.go(Page::Home);
    shot(&mut app, "49-panel-weather");
    app.st.expanded = false;
    app.st.media = None;
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    app.pointer = Some((270.0, 20.0));
    shot(&mut app, "50-idle-everything");
    let code = |app: &mut App, n| if let Some(w) = &mut app.st.weather { w.code = n };
    for (i, (p, n)) in [(Part::Morning, 2), (Part::Afternoon, 63), (Part::Evening, 95)].into_iter().enumerate() {
        code(&mut app, n);
        app.pointer = None;
        app.user = "Sam".into();
        let lines = [
            Line { sign: Sign::Part(p), title: format!("Good {}, Sam", trace::kind(&p).to_lowercase()), about: "Thursday, 31 December 2026".into() },
            Line { sign: Sign::Sky(n, true), title: "18° and partly cloudy".into(), about: "Feels like 16°, 12° to 24° today".into() },
            [Line { sign: Sign::Bell, title: "3 notifications waiting".into(), about: "Open the island to see them".into() }, Line { sign: Sign::Battery(30), title: "Ear (2) is at 30%".into(), about: "About 2 h left".into() }, Line { sign: Sign::Battery(18), title: "ATK mouse is at 18%".into(), about: "Time to think of charging it".into() }][i].clone(),
        ];
        for (k, l) in lines.into_iter().enumerate() {
            app.st.brief = Brief::new(vec![l], now() - if k == 1 { 0.38 } else { 2.0 });
            shot(&mut app, &format!("50{i}{k}-brief"));
        }
    }
    app.st.brief = None;
    code(&mut app, 2);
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
    app.st.sync(vec![], &app.cfg, now());
    app.st.sync(samples(), &app.cfg, now());
    app.st.devices.sync(sample_devices(), 20);
    app.cfg.look = Look::White;
    app.st.page = Page::Home;
    app.pointer = None;
    shot(&mut app, "31-white-panel");
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    app.st.sync(vec![], &app.cfg, now());
    app.st.media = None;
    app.st.audio = Audio::default();
    app.st.devices = Default::default();
    app.cfg.items.set(Thing::Batteries, When::Off);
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
    app.st.sync(vec![], &app.cfg, now());
    app.st.sync(samples(), &app.cfg, now());
    shot(&mut app, "19-white-peek");
    app.st.expanded = true;
    app.pointer = Some((200.0, 330.0));
    shot(&mut app, "20-white-expanded");
    app.cfg.look = Look::Black;
    app.cfg.mono = true;
    shot(&mut app, "21-black-no-colour");
    // Themes, and the settings window in some of them.
    app.cfg = Config { theme: THEMES.iter().find(|t| t.0 == "Sunset").map(|t| t.1), ..Default::default() };
    app.pointer = None;
    app.st.devices.sync(sample_devices().into_iter().take(2).chain([sample_buds()]).collect(), 20);
    app.st.audio = sample_audio();
    app.st.weather = Some(sample_weather());
    shot(&mut app, "60-theme-sunset");
    app.cfg.theme = THEMES.iter().find(|t| t.0 == "Rose").map(|t| t.1);
    shot(&mut app, "61-theme-rose");
    app.st.expanded = false;
    app.st.media = None;
    app.st.timer_end = None;
    app.st.dismiss(&(p..p + 8).collect::<Vec<_>>());
    app.cfg = Config::default();
    app.cfg.mixes = vec![Mix::surprise(1), Mix::surprise(2)];
    app.st.show_hud(Hud::Mic(true), now() + 60.0);
    shot(&mut app, "71-mic");
    app.st.show_hud(Hud::Quiet(true), now() + 60.0);
    shot(&mut app, "72-quiet");
    app.st.tick(now() + 100.0, false);
    let u = |app: &str, mic, camera| Use { app: app.into(), mic, camera };
    app.st.sensors.sync(vec![u("Windows Camera", false, true), u("Zoom Meetings", true, true)], 0.0);
    app.st.show_hud(Hud::Sensor(u("Zoom Meetings", true, true)), now() + 60.0);
    shot(&mut app, "80-camera");
    app.st.show_hud(Hud::Sensor(u("Voice Recorder", true, false)), now() + 60.0);
    shot(&mut app, "81-microphone");
    app.st.tick(now() + 100.0, false);
    shot(&mut app, "82-dots");
    app.st.set_media(Some(sample_media()), now());
    shot(&mut app, "83-dots-music");
    app.st.expanded = true;
    shot(&mut app, "84-panel-sensors");
    app.st.sensors = Default::default();
    app.st.page = Page::Pc;
    shot(&mut app, "85-pc-empty");
    sample_stats().for_each(|r| app.st.stats.push(r.1, r.0));
    shot(&mut app, "86-pc");
    app.st.page = Page::Home;
    app.pointer = Some((390.0, 40.0));
    shot(&mut app, "87-panel-pc");
    app.pointer = None;
    app.st.expanded = false;
    app.st.media = None;
    app.cfg.items.set(Thing::Processor, When::Always);
    shot(&mut app, "88-load");
    for t in [Thing::Graphics, Thing::Memory, Thing::Network] {
        app.cfg.items.set(t, When::Always);
    }
    shot(&mut app, "89-loads");
    app.cfg.items.choose(Set::All);
    app.st.audio = sample_audio();
    shot(&mut app, "891-everything");
    app.st.set_media(Some(sample_media()), now());
    app.cfg.items.choose(Set::Usual);
    for t in [Thing::Time, Thing::Processor, Thing::Disk, Thing::Volume] {
        app.cfg.items.set(t, When::Always);
    }
    app.cfg.items.place(Thing::Volume, 0);
    shot(&mut app, "892-beside-music");
    app.cfg.items = Default::default();
    app.cfg.items.set(Thing::Batteries, When::Off);
    app.st.audio = Audio::default();
    app.st.media = None;
    let t = now();
    let file = |n: u64| [("FlowIsland setup.exe.crdownload".to_string(), n), ("Holiday photos.zip.crdownload".to_string(), 3 * n)];
    app.st.downloads.sync(&[], t);
    app.st.downloads.sync(&file(40_000_000), t + 1.0);
    app.st.downloads.sync(&file(48_000_000), t + 2000.0);
    app.st.expanded = true;
    shot(&mut app, "91-panel-downloads");
    app.st.expanded = false;
    let saving = |n| vec![Job { id: "a".into(), name: "Holiday photos.zip".into(), source: From::Browser, part: None, got: Some(n) }];
    app.st.media = Some(sample_media());
    app.st.progress.sync(From::Browser, saving(214_000_000), &[], now());
    shot(&mut app, "92-download-music");
    app.aside = true;
    shot(&mut app, "921-download-name");
    app.aside = false;
    app.st.progress.sync(From::Browser, vec![], &[], now());
    shot(&mut app, "922-downloaded");
    app.st.media = None;
    app.st.progress = Default::default();
    app.st.downloads = Default::default();
    app.st.tick(now() + 100.0, false);
    app.st.expanded = true;
    app.st.page = Page::Shelf;
    shot(&mut app, "93-shelf-empty");
    {
        use crate::core::clips::What;
        app.st.page = Page::Clips;
        shot(&mut app, "931-clips-empty");
        let u = unix();
        let small = sample_media().art.unwrap();
        for (s, ago) in [("Thanks, see you on Monday at ten. Bring the plans for the second floor, please, and the list.", 7300), ("fn main() {\n    println!(\"hi\");\n}", 3700), ("sam@mail.example", 600), ("#2F9E8F", 300), ("https://github.com/ox1d3x3/flowisland", 100)] {
            app.st.clips.add(What::Text(s.into()), u - ago);
        }
        app.st.clips.add(What::Picture { png: std::sync::Arc::new(vec![1]), size: (1920, 1080), small }, u);
        app.pointer = Some((CANVAS_W / 2.0, 150.0));
        shot(&mut app, "932-clips");
        app.pointer = None;
        app.st.page = Page::Home;
        shot(&mut app, "933-panel-clips");
        app.st.expanded = false;
        app.st.show_hud(Hud::Clipped(true), now() + 60.0);
        shot(&mut app, "934-clipped");
        app.st.close_hud();
        app.st.expanded = true;
        app.st.page = Page::Lyrics;
        app.st.media = Some(sample_media());
        shot(&mut app, "940-lyrics-off");
        app.cfg.lyrics = Show::Island;
        app.look_up();
        shot(&mut app, "941-lyrics-none");
        app.msg(Msg::Lyrics(Song::new("Night Drive", "Sample Artist", 212.0).unwrap(), Found::Timed(sample_words())));
        app.go(Page::Lyrics);
        app.pointer = Some((CANVAS_W / 2.0, 300.0));
        shot(&mut app, "942-lyrics");
        app.pointer = None;
        app.st.page = Page::Home;
        shot(&mut app, "943-panel-lyrics");
        app.st.expanded = false;
        shot(&mut app, "944-lyrics-closed");
        app.st.media.as_mut().unwrap().position = 78.0 - 0.06;
        app.st.media.as_mut().unwrap().at = now();
        shot(&mut app, "945-lyrics-next");
        (app.cfg.lyrics, app.st.words) = Default::default();
        app.st.expanded = true;
        app.st.page = Page::Search;
        app.cfg.used = [("calc".to_string(), 3u32), ("note".into(), 2)].into();
        app.st.search.apps = [("Calculator", "calc"), ("Calendar", "cal"), ("Notepad", "note"), ("Visual Studio Code", "code")].map(|(n, i)| search::App { name: n.into(), id: i.into() }).to_vec();
        app.st.search.windows = [("Inbox - Mail", "Outlook"), ("Holiday plan.docx", "Word")].map(|(t, a)| search::Window { id: t.len() as isize, title: t.into(), app: a.into(), ..Default::default() }).to_vec();
        app.look(true);
        app.st.search.settle();
        shot(&mut app, "946-search");
        app.st.search.files = ["C:\\Users\\me\\Documents\\Work\\Calendar 2026.xlsx", "D:\\Photos\\Calgary.jpg", "C:\\Users\\me\\Desktop\\Calls"].map(|p| File { path: p.into(), folder: !p.contains('.') }).to_vec();
        app.st.search.clips = vec![(1, "Calories: 2100".into())];
        for (n, s) in [("947-search-app", "cal"), ("9471-search-restart", "restart"), ("9472-search-link", "github.com/ox1d3x3/flowisland"), ("9473-search-run", "> notepad"), ("9474-search-unit", "10 km in miles"), ("9475-search-pane", "display"), ("9476-search-light", "bright"), ("948-search-sum", "1,250 * 12 + 15%"), ("949-search-timer", "1h 30"), ("9491-search-do", "mi"), ("9492-search-nothing", "qwxz with a text that is so long that it does not fit any more")] {
            app.st.search.set(s);
            app.look(true);
            app.pick.snap(0.0);
            app.st.search.settle();
            app.st.search.sure = s == "restart";
            shot(&mut app, n);
        }
        // The bar in the middle of the screen: as it opens, folded, with suggestions and with results.
        let bars = [("9493", "", false, Some(0.05)), ("9494", "", false, Some(0.11)), ("9495", "", false, None), ("9496", "", true, None), ("9497", "cal", false, None), ("9498", "restart", false, None)];
        for (n, s, unfolded, t) in bars {
            app.st.search.set(s);
            app.look(true);
            app.st.search.settle();
            app.st.search.sure = s == "restart";
            let look = Style { pal: app.palette(), feel: app.cfg.motion.feel(), animate: true };
            let (px, all) = Bar::picture(&app.st, &app.cfg, &look, unfolded, t, now())?.pixels();
            let _ = std::fs::write(format!("{dir}/{n}-bar-{}x{}.bgra", px.0, px.1), all);
        }
        app.cfg.used.clear();
        app.st.expanded = false;
        app.st.gaming = true;
        app.st.audio.mic = Some(Level { at: 0.7, muted: false });
        sample_stats().for_each(|r| app.st.stats.push(r.1, r.0));
        shot(&mut app, "950-gaming");
        app.st.audio.mic = Some(Level { at: 0.7, muted: true });
        app.cfg.notch = true;
        shot(&mut app, "951-gaming-notch");
        (app.cfg.notch, app.st.gaming, app.st.expanded) = (false, false, true);
        app.st.audio.mic = None;
        app.st.expanded = true;
        app.st.page = Page::Shelf;
    }
    let f = |path: &str, size, folder| Item { path: path.into(), size, folder, ..Default::default() };
    app.st.shelf = vec![f("C:\\Users\\me\\Holiday photos.zip", Some(214_000_000), false), f("C:\\Users\\me\\Invoices", None, true), Item { gone: true, ..f("D:\\Report 2026.docx", None, false) }];
    app.st.shelf[0].icon = sample_media().art;
    app.pointer = Some((200.0, 80.0));
    shot(&mut app, "94-shelf");
    app.st.dragged = true;
    app.pointer = None;
    shot(&mut app, "95-shelf-drag");
    app.st.dragged = false;
    app.st.page = Page::Home;
    shot(&mut app, "96-panel-shelf");
    {
        app.st.screens = sample_screens();
        shot(&mut app, "960-panel-displays");
        app.st.page = Page::Screens;
        shot(&mut app, "961-displays");
        app.act(Act::NightLight);
        app.st.screens.list[0].hdr = Some(true);
        app.st.screens.list[0].levels.insert(Shine::White, Lit { now: 2500, most: 6000 });
        app.act(Act::Rate("1".into(), 144));
        app.pointer = Some((CANVAS_W / 2.0, 190.0));
        shot(&mut app, "962-displays-trial");
        app.pointer = None;
        app.act(Act::KeepRate(true));
        app.act(Act::Screen("1".into()));
        shot(&mut app, "963-display");
        app.scroll.snap(999.0);
        app.act(Act::Choose("1".into(), Shine::Input, 17));
        shot(&mut app, "964-display-end");
        app.st.screens.list[1].levels.clear();
        app.act(Act::Screen("2".into()));
        shot(&mut app, "965-display-nothing");
        app.st.page = Page::Screens;
        app.cfg.look = Look::White;
        shot(&mut app, "966-displays-white");
        app.cfg.look = Look::Black;
        app.st.expanded = false;
        app.hotkey(Hotkey::Darker);
        shot(&mut app, "967-light");
        app.hotkey(Hotkey::NightLight);
        shot(&mut app, "968-night");
        app.st.close_hud();
        app.st.screens = Default::default();
    }
    app.st.expanded = false;
    app.st.page = Page::Home;
    app.st.shelf.clear();
    app.st.media = None;
    app.st.tick(now() + 100.0, false);
    // The bubble for installations: pulling away, apart, named, unknown, done and failed.
    let job = |part| vec![Job { id: "a".into(), name: "Spotify".into(), source: From::Store, part, got: None }];
    app.st.progress.sync(From::Store, job(Some(0.47)), &[], now());
    for i in 0..60 {
        app.step(1.0 / 60.0);
        if i % 4 == 1 && only.contains("pod") {
            app.draw();
            let _ = std::fs::write(format!("{dir}/pod{i:02}-{}x{}.bgra", app.g.px.0, app.g.px.1), app.g.pixels());
        }
    }
    shot(&mut app, "98-installing");
    app.pointer = Some((490.0, 20.0));
    app.aside = true;
    shot(&mut app, "981-installing-name");
    (app.pointer, app.aside) = (None, false);
    app.st.progress.sync(From::Store, job(None), &[], now());
    shot(&mut app, "982-installing-unknown");
    app.st.progress.sync(From::Store, vec![], &[], now());
    shot(&mut app, "983-installed");
    app.st.progress.sync(From::Store, job(None), &[], now());
    app.st.progress.sync(From::Store, vec![], &[("a".into(), End::Failed)], now());
    shot(&mut app, "984-install-failed");
    app.st.progress = Default::default();
    app.st.shelf.clear();
    app.st.expanded = false;
    // Rules, quiet hours, profiles and shortcuts.
    let two = |id: &str, name: &str| Some((id.to_string(), name.to_string()));
    app.cfg.profiles = vec![
        Profile { name: "Headset".into(), out: two("2", "Arctis Nova 7"), mic: two("4", "Arctis Nova 7") },
        Profile { name: "Speakers and webcam".into(), out: two("1", "Speakers"), mic: two("5", "Webcam") },
        Profile { name: "Earbuds".into(), out: two("9", "Ear (2)"), mic: None },
    ];
    for (i, r) in samples().iter().enumerate() {
        app.cfg.apps.set(&r.app_id, &r.app, [Rule::Block, Rule::Always, Rule::Smart, Rule::Always, Rule::Smart, Rule::Silent, Rule::Smart, Rule::Always][i]);
    }
    (app.cfg.quiet.now, app.cfg.quiet.schedule, app.cfg.keys.on) = (true, true, true);
    app.cfg.quiet.people = vec!["Ana".into(), "Priya".into()];
    app.taken.insert(Hotkey::Quiet);
    app.hush();
    shot(&mut app, "73-quiet-idle");
    app.st.sync(samples(), &app.cfg, now());
    app.st.expanded = true;
    shot(&mut app, "74-quiet-panel");
    app.st.page = Page::Sound;
    shot(&mut app, "75-profiles");
    app.st.page = Page::Home;
    app.st.expanded = false;
    for (n, page, update) in [(551, None, true), (552, None, false), (553, Some(()), false)] {
        app.update = update.then(|| UpdateNews::Ready("1.21.0".into()));
        app.cfg.theme = THEMES.iter().find(|t| n == 551 && t.0 == "Sunset").map(|t| t.1);
        app.cfg.look = if n == 553 { Look::White } else { Look::Black };
        for _ in 0..200 {
            app.step(1.0 / 60.0);
        }
        let all = app.entries().0;
        let page = page.and_then(|_| all.iter().position(|e| matches!(e, Entry::More(..))));
        let mut m = Menu::picture(all, page, Some((60.0, 170.0)))?;
        m.draw((app.back, app.accent, app.second, app.tone.pos), true, 0.01);
        let (px, all) = m.pixels();
        let _ = std::fs::write(format!("{dir}/{n}-menu-{}x{}.bgra", px.0, px.1), all);
    }
    (app.update, app.cfg.look) = (None, Look::Black);
    let mut window = settings::Panel::picture(2.0, preview_island())?;
    app.quiet = Some(quiet::OFF.into());
    let shots = [
        (621, "", Tab::General, 0.0, None), (622, "Aurora", Tab::General, 0.0, None), (62, "", Tab::Themes, 0.0, None), (63, "Neon", Tab::Themes, 420.0, Some((300.0, 520.0))), (64, "Aurora", Tab::Island, 0.0, None), (641, "", Tab::Island, 999.0, None), (65, "Lavender", Tab::Behaviour, 0.0, None),
        (66, "Sky", Tab::Alerts, 0.0, None), (661, "Sky", Tab::Calendar, 0.0, None), (67, "Graphite", Tab::Devices, 0.0, None), (68, "Gold", Tab::Advanced, 0.0, None), (69, "Rose", Tab::Themes, 0.0, None), (70, "Ember", Tab::About, 0.0, None), (701, "Ember", Tab::About, 0.0, None), (702, "Ember", Tab::Sound, 0.0, None),
        (76, "", Tab::Apps, 0.0, None), (77, "Lavender", Tab::Quiet, 0.0, None), (78, "", Tab::Quiet, 999.0, None), (79, "Graphite", Tab::Sound, 0.0, None), (80, "Aurora", Tab::Keys, 0.0, None), (97, "Gold", Tab::Advanced, 999.0, None),
    ];
    for (n, theme, tab, scroll, pointer) in shots {
        app.cfg.theme = THEMES.iter().find(|t| t.0 == theme).map(|t| t.1);
        for _ in 0..200 {
            app.step(1.0 / 60.0);
        }
        window.look_at(tab, scroll, pointer);
        window.sample(n == 622);
        app.check = settings::Check::Latest;
        if n == 702 {
            app.st.audio = sample_audio();
        }
        app.coming = (n == 701).then(|| ("FlowIsland 9.9.9".into(), Some(0.62)));
        for _ in 0..60 {
            window.draw(&app.info(), 1.0 / 60.0);
        }
        let (px, all) = window.pixels();
        let _ = std::fs::write(format!("{dir}/{n}-settings-{}x{}.bgra", px.0, px.1), all);
    }
    Ok(())
}
