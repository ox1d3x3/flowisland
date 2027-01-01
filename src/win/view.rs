//! What each state of the island looks like, and where it can be clicked.
use super::gfx::{Align, Font, Gfx, Rect};
use super::{pages, screens};
use crate::core::agenda::{until, Meeting};
use crate::core::audio::{same_device, Channel, Endpoint, Level, Line};
use crate::core::config::Config;
use crate::core::device::{Class, Device, Link};
use crate::core::display::Dial;
use crate::core::greet::{Line as Said, Part, Sign};
use crate::core::headset::{self, Set, State, Status};
use crate::core::items::{Thing, When};
use crate::core::lyrics::{Found, Show, Words};
use crate::core::progress::Source;
use crate::core::shelf::count;
use crate::core::stats::{bytes, part, Load};
use crate::core::state::{DeviceNews, Group, Hud, Island, Media, Mode, Notice, Page};
use crate::core::update::UpdateNews;
use crate::core::theme::{Palette, Rgb};
use crate::core::weather::degrees;
use windows::core::Result;

pub const CANVAS_W: f32 = 700.0;
pub const CANVAS_H: f32 = 704.0;
pub const PAD: f32 = 18.0;
const ROW: f32 = 58.0;
const MAX_ROWS: f32 = 3.0;
const MEDIA_H: f32 = 154.0;
const DEVICES_H: f32 = 68.0;
const MAX_CHIPS: usize = 4;
/// Most device levels on the closed island.
const MAX_TAGS: usize = 4;
/// Outputs offered on the volume card. The Sound page has them all.
const MAX_OUTPUTS: usize = 4;
const CARD_W: f32 = 380.0;
/// Tallest scrolling part of the Sound and headset pages.
pub const SOUND_H: f32 = 430.0;
const WIDE: f32 = 404.0;
const GREEN: Rgb = Rgb(0.30, 0.85, 0.45);
const ORANGE: Rgb = Rgb(1.0, 0.62, 0.18);
const RED: Rgb = Rgb(1.0, 0.38, 0.36);
pub const TIMERS: [u32; 4] = [5, 15, 25, 45];

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Swallows a click, so that a near miss does not close the panel.
    Nothing,
    Toggle,
    Settings,
    Open(u32),
    Dismiss(Vec<u32>),
    Copy(String),
    PlayPause,
    Next,
    Prev,
    /// Left edge and width of the bar, for turning x into a position.
    Seek(f32, f32),
    /// A volume slider, with its left edge and width.
    Slide(Channel, f32, f32),
    Mute(Channel),
    UseSound(String),
    /// The next kind for this output, where the picture is wrong.
    Kind(String),
    /// Switches to this sound profile.
    Profile(usize),
    /// Quiet now, or not any more.
    Quiet,
    Page(Page),
    /// Opens the panel on this page.
    Show(Page),
    /// Moves the calendar by months. 0 goes back to this one.
    Month(i32),
    ChoosePlace,
    /// Shows what there is on this day of the month, or what comes next again.
    Day(u32),
    /// Joins a meeting by its link.
    Join(String),
    /// Opens the settings of the calendars.
    Calendars,
    Link(&'static str),
    /// Keeps a device on the closed island, or takes it off.
    OnIsland(String),
    /// Opens the controls of this device.
    Headset(String),
    /// Opens the battery page of this device.
    Battery(String),
    /// Days on the battery page.
    Days(i64),
    /// Changes a setting of the headset shown.
    Wish(Set),
    Timer(u32),
    CancelTimer,
    /// Shows what is being installed, where that is done.
    Updates(Source),
    ClearAll,
    Group(String),
    FixAccess,
    /// Turns Windows' own pop-ups off.
    SetUp,
    /// A file on the shelf: a click opens it, and it can be dragged away.
    File(String),
    /// Drags everything on the shelf away.
    Files,
    Unshelve(String),
    ClearShelf,
    /// Copies this again, by its number.
    Clip(u64),
    DropClip(u64),
    ClearClips,
    /// Plays from here, in seconds.
    SeekTo(f64),
    /// Opens the search.
    Search,
    /// Opens or does what it found, by its place.
    Take(usize),
    /// The other thing that can be done with it.
    TakeAlso(usize),
    CopyHit,
    /// Shows what the search bar has before anything is typed.
    Unfold,
    /// One kind of result.
    Only(crate::core::search::Only),
    /// A slider for a display, by its id, with its left edge and width. No id is for all.
    Dial(String, Dial, f32, f32),
    NightLight,
    /// Opens the page of this display.
    Screen(String),
    /// How often this display shows a picture.
    Rate(String, u32),
    /// Keeps the new refresh rate, or goes back.
    KeepRate(bool),
    /// One of the values a display knows.
    Choose(String, Dial, u32),
    Hdr(String),
    /// The settings of the shortcuts.
    Keys,
    /// Switches the lyrics on.
    Lyrics,
    /// Shows a file of the Downloads folder in Explorer, or the folder for an empty name.
    Reveal(String),
    WelcomeDone,
}

pub struct Hit {
    pub r: Rect,
    pub act: Act,
    /// Set when the area can be swiped away: which notifications go with it.
    pub swipe: Option<Vec<u32>>,
}

/// One visible line in the expanded list.
pub struct Row {
    pub id: u32,
    pub more: usize,
    pub all: Vec<u32>,
}

pub fn rows(groups: &[Group]) -> Vec<Row> {
    let mut out = Vec::new();
    for g in groups {
        if g.open {
            out.extend(g.ids.iter().map(|id| Row { id: *id, more: 0, all: vec![*id] }));
        } else if let Some(id) = g.ids.first() {
            out.push(Row { id: *id, more: g.ids.len() - 1, all: g.ids.clone() });
        }
    }
    out
}

pub struct View<'a> {
    pub st: &'a Island,
    pub cfg: &'a Config,
    pub mode: Mode,
    pub rows: &'a [Row],
    pub r: Rect,
    pub bubble: f32,
    /// How far the bubble for installations is out, its width, and whether it still hangs on the island.
    pub pod: (f32, f32, bool),
    pub pal: Palette,
    pub content: f32,
    /// Seconds since the line on show began. None without animations.
    pub age: Option<f32>,
    /// Opacity of the picture before the last change, and the area it covered.
    pub ghost: (f32, Rect),
    /// Where a new page comes in from: -1 left, 1 right, 0 in place.
    pub side: f32,
    /// Output volume, eased.
    pub vol: f32,
    /// Loudness right now, or NaN.
    pub beat: f32,
    /// How strong the sound is from bass to treble, where that is known.
    pub bars: Option<[f32; 4]>,
    pub pointer: Option<(f32, f32)>,
    pub light: f32,
    pub swipe: Option<(u32, f32)>,
    pub scroll: f32,
    /// Where the mark in the search is, in rows.
    pub pick: f32,
    /// Without animations.
    pub still: bool,
    pub now: f64,
    pub unix: i64,
    pub clock: &'a str,
    pub date: &'a str,
    pub fahrenheit: bool,
    pub battery: Option<(u8, bool)>,
}

pub fn radius(r: &Rect, cfg: &Config) -> f32 {
    (r.h / 2.0).min(cfg.corners as f32)
}

pub fn list_height(n: usize) -> f32 {
    (n as f32).min(MAX_ROWS) * ROW
}

/// Target size for a mode.
pub fn measure(g: &Gfx, st: &Island, cfg: &Config, mode: Mode, rows: &[Row], (clock, date, fahrenheit): (&str, &str, bool), now: f64) -> (f32, f32) {
    let words = (clock, date, fahrenheit);
    let (w, h) = match mode {
        Mode::Idle => {
            let items = items(g, st, cfg, words, false, now);
            let count = if st.notices.is_empty() { 0.0 } else { COUNT_W };
            (idle_width(&items) + count + if items.is_empty() && count > 0.0 { 10.0 } else { 28.0 }, 30.0)
        }
        Mode::Activity => {
            let items = idle_width(&items(g, st, cfg, words, true, now));
            (if st.live_media(now) { if on_island(st, cfg) { (st.words.wide + 78.0).clamp(196.0, 372.0) } else { 196.0 } } else { 112.0 } + if items > 0.0 { items + 12.0 } else { 0.0 }, 34.0)
        }
        Mode::Gaming => (gaming_parts(g, st, cfg).iter().map(|p| p.1).sum::<f32>() + 20.0, 26.0),
        Mode::Hud if matches!(st.hud(), Some(Hud::Device(..))) => (292.0, 58.0),
        Mode::Hud if matches!(st.hud(), Some(Hud::Meeting(..))) => (372.0, 62.0),
        Mode::Hud if matches!(st.hud(), Some(Hud::Sensor(_))) => (260.0, 58.0),
        Mode::Hud if matches!(st.hud(), Some(Hud::Output(_))) => (252.0, 34.0),
        Mode::Hud if matches!(st.hud(), Some(Hud::Update(_))) => (252.0, 34.0),
        Mode::Hud => (212.0, 34.0),
        Mode::Peek(id) => {
            let n = st.notice(id);
            let lines = n.map_or(0, |n| body_lines(g, n));
            (384.0, 66.0 + 17.0 * lines as f32)
        }
        Mode::Brief => {
            let w = st.brief.as_ref().map_or(0.0, |b| g.text_width(&b.line().title, Font::Lead).max(g.text_width(&b.line().about, Font::Small)));
            ((w + 62.0 + 26.0).clamp(210.0, WIDEST), 58.0)
        }
        Mode::Volume => {
            let n = st.audio.few_outputs(MAX_OUTPUTS).len();
            (CARD_W, 66.0 + if n > 1 { n as f32 * 34.0 + 6.0 } else { 0.0 })
        }
        Mode::Welcome => (WIDE, 158.0),
        // A drop, that becomes our own sign, and then makes room for what comes next.
        Mode::Opening => match now - st.opening.unwrap_or(now) {
            t if t < 0.34 => return (24.0, 24.0),
            t if t < 1.0 => return (96.0, 36.0),
            _ => return (168.0, 40.0),
        },
        Mode::Expanded if st.page == Page::Sound => (WIDE, 52.0 + sound_height(st, cfg).1 + 14.0),
        Mode::Expanded if matches!(st.page, Page::Calendar | Page::Weather | Page::Devices | Page::Battery | Page::Pc | Page::Shelf | Page::Clips | Page::Lyrics) => (WIDE, 50.0 + pages::height(st) + 14.0),
        Mode::Expanded if st.page == Page::Search => (pages::SEARCH_W, pages::search_height(st)),
        Mode::Expanded if matches!(st.page, Page::Screens | Page::Screen) => (WIDE, 50.0 + screens::height(st).1 + 14.0),
        Mode::Expanded if st.page == Page::Headset => (WIDE, 52.0 + headset_height(st).1 + 14.0),
        Mode::Expanded => {
            let mut h = 52.0 + sensors_height(st) + st.downloads.active(now).len().min(3) as f32 * SENSOR_H + if meeting(st).is_some() { SENSOR_H } else { 0.0 } + if st.shelf.is_empty() && st.clips.list.is_empty() { 0.0 } else { SENSOR_H };
            if st.media.is_some() {
                h += MEDIA_H;
            }
            if st.audio.out.is_some() {
                h += 42.0;
            }
            if !st.screens.list.is_empty() {
                h += 42.0;
            }
            if st.devices.present().next().is_some() {
                h += DEVICES_H;
            }
            h += 44.0 + 28.0;
            h += if st.access_denied { 52.0 } else if rows.is_empty() { 44.0 } else { list_height(rows.len()) };
            (WIDE, h + 14.0)
        }
    };
    if cfg.notch { (w.max(184.0), h) } else { (w, h) }
}

const SENSOR_H: f32 = 30.0;

/// The next meeting, once it is near.
fn meeting(st: &Island) -> Option<&Meeting> {
    st.meeting.as_ref().filter(|m| m.close)
}

/// A page of a calendar. `k` 1 is 14 units wide.
pub fn calendar_sign(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    let w = 1.5 * k.max(0.9);
    g.frame_line(Rect::new(x - 7.0 * k, y - 5.6 * k, 14.0 * k, 12.4 * k), 3.0 * k, w, c, a);
    g.line(&[(x - 6.4 * k, y - 1.8 * k), (x + 6.4 * k, y - 1.8 * k)], w * 0.8, c, a);
    for dx in [-3.2, 3.2] {
        g.line(&[(x + dx * k, y - 7.6 * k), (x + dx * k, y - 4.6 * k)], w, c, a);
    }
    g.dot(x + 2.8 * k, y + 2.8 * k, 1.5 * k, c, a);
}

fn sensors_height(st: &Island) -> f32 {
    st.sensors.list.len().min(3) as f32 * SENSOR_H
}

/// Room for the number of waiting notifications.
const COUNT_W: f32 = 26.0;
const GAP: f32 = 11.0;
/// The most of a meeting's title on the closed island.
const TITLE_W: f32 = 110.0;

/// What the closed island can show.
#[derive(Clone, Copy, PartialEq)]
enum Item {
    Of(Thing),
    /// Pop-ups are held back.
    Quiet,
    /// Dots for the camera and the microphone in use.
    Sensors,
}

impl Item {
    fn page(self) -> Page {
        match self {
            Item::Of(Thing::Time | Thing::Date | Thing::Meeting) => Page::Calendar,
            Item::Of(Thing::Weather) => Page::Weather,
            Item::Of(Thing::Batteries) => Page::Devices,
            Item::Of(Thing::Volume) => Page::Sound,
            Item::Of(_) => Page::Pc,
            Item::Quiet | Item::Sensors => Page::Home,
        }
    }
}

/// What the user chose and is there to be shown, with the width each needs. `beside` music or a
/// timer there is room for less.
fn items(g: &Gfx, st: &Island, cfg: &Config, (clock, date, f): (&str, &str, bool), beside: bool, now: f64) -> Vec<(Item, f32)> {
    let mut last = vec![];
    if st.quiet && !beside {
        last.push((Item::Quiet, 12.0));
    }
    if dots(st) > 0.0 {
        last.push((Item::Sensors, dots(st) - 5.0));
    }
    // The island can only grow so wide.
    let mut room = CANVAS_W - if st.progress.busy() { 180.0 } else { 80.0 } - if beside { 196.0 } else { 0.0 } - last.iter().map(|l| l.1 + GAP).sum::<f32>();
    let mut v = Vec::new();
    for i in cfg.items.iter() {
        let shown = match i.when {
            When::Always => true,
            When::Off => false,
            When::Needed => match i.what {
                Thing::Time | Thing::Date | Thing::Weather => !beside,
                Thing::Meeting => meeting(st).is_some(),
                Thing::Batteries => true, // `tags` leaves out those that are fine.
                Thing::Volume => st.audio.out.is_some_and(|o| o.muted || o.at < 0.005),
                t => t.pressing(&st.stats, now),
            },
        };
        if !shown {
            continue;
        }
        // Room for the longest value, so that nothing moves when a value changes.
        let w = match i.what {
            Thing::Time => g.text_width(clock, Font::Pill),
            Thing::Date => g.text_width(date, Font::Small),
            Thing::Weather => match &st.weather {
                Some(w) => 20.0 + g.text_width(&degrees(w.temp, f), Font::Pill),
                None => continue,
            },
            Thing::Batteries => match tags(st, cfg).iter().map(|d| tag_width(g, d)).sum::<f32>() {
                w if w > 0.0 => w - 4.0, // Each has a gap before it.
                _ => continue,
            },
            Thing::Meeting => match &st.meeting {
                // Beside music only how long there is left.
                Some(m) => 20.0 + g.text_width(&m.left, Font::Pill).max(g.text_width("59 min", Font::Pill)) + if beside { 0.0 } else { g.text_width(&m.title, Font::Small).min(TITLE_W) + 6.0 },
                None => continue,
            },
            Thing::Volume if st.audio.out.is_none() => continue,
            Thing::Volume => 22.0 + g.text_width("100%", Font::Small),
            Thing::Network => 20.0 + g.text_width("999 KB/s", Font::Small),
            Thing::Disk => 20.0 + g.text_width("999 GB", Font::Small),
            Thing::Processor | Thing::Graphics | Thing::Memory => 20.0 + g.text_width("100%", Font::Small),
        };
        if w <= room {
            room -= w + GAP;
            v.push((Item::Of(i.what), w));
        }
    }
    v.extend(last);
    v
}

/// A number that is different when other things are shown, or in another order.
pub fn lineup(g: &Gfx, st: &Island, cfg: &Config, words: (&str, &str, bool), mode: Mode, now: f64) -> u64 {
    if mode == Mode::Brief {
        return st.brief.as_ref().map_or(0, |b| b.at as u64 + 1);
    }
    if mode == Mode::Gaming {
        return gaming_parts(g, st, cfg).len() as u64;
    }
    if !matches!(mode, Mode::Idle | Mode::Activity) {
        return 0;
    }
    items(g, st, cfg, words, mode == Mode::Activity, now).iter().fold(1, |n, i| {
        n.wrapping_mul(31).wrapping_add(match i.0 {
            Item::Of(t) => t as u64 + 1,
            Item::Quiet => 21,
            Item::Sensors => 22,
        })
    })
}

/// Whether something is there that should stay in sight.
pub fn pinned(st: &Island, cfg: &Config) -> bool {
    !st.sensors.list.is_empty() || cfg.items.iter().any(|i| i.when == When::Always && (i.what != Thing::Batteries || !tags(st, cfg).is_empty()) && (i.what != Thing::Meeting || st.meeting.is_some())) || cfg.items.shows(Thing::Meeting) && meeting(st).is_some()
}

/// Room for the dots of the camera and the microphone, with a gap.
fn dots(st: &Island) -> f32 {
    match st.sensors.camera() as u8 + st.sensors.mic() as u8 {
        0 => 0.0,
        n => 5.0 + 11.0 * n as f32 - 4.0,
    }
}

/// Green for the camera and orange for the microphone, as on phones.
fn draw_dots(g: &Gfx, v: &View, mut x: f32, cy: f32) {
    for c in [(v.st.sensors.camera(), GREEN), (v.st.sensors.mic(), ORANGE)].into_iter().filter(|c| c.0) {
        g.dot(x + 3.5, cy, 3.5, v.pal.fix(c.1), 1.0);
        x += 11.0;
    }
}

fn idle_width(v: &[(Item, f32)]) -> f32 {
    v.iter().map(|i| i.1).sum::<f32>() + GAP * v.len().saturating_sub(1) as f32
}

/// Devices whose level stays on the closed island, this PC last unless it is low.
pub fn tags<'a>(st: &'a Island, cfg: &Config) -> Vec<&'a Device> {
    let when = cfg.items.when(Thing::Batteries);
    if when == When::Off {
        return vec![];
    }
    let low = cfg.low_battery.max(10);
    let mut v = if cfg.devices { st.devices.shown(&cfg.hidden_devices, low) } else { vec![] };
    if let Some(pc) = st.pc.as_ref().filter(|p| !cfg.hidden_devices.contains(&p.id)) {
        let first = !pc.charging && pc.battery.is_some_and(|b| b <= low);
        v.insert(if first { 0 } else { v.len() }, pc);
    }
    if when == When::Needed {
        v.retain(|d| d.charging || d.battery.is_some_and(|b| b <= low));
    }
    v.truncate(MAX_TAGS);
    v
}

fn tag_width(g: &Gfx, d: &Device) -> f32 {
    30.0 + g.text_width(&d.battery.unwrap_or(0).to_string(), Font::Small) + if d.charging { 8.0 } else { 0.0 }
}

/// Full and visible height of the Sound page's list.
pub fn sound_height(st: &Island, cfg: &Config) -> (f32, f32) {
    let all: f32 = st.audio.lines(&cfg.profiles).iter().map(Line::height).sum();
    (all, all.min(SOUND_H))
}

const RINGS_H: f32 = 74.0;
const NOTE_H: f32 = 64.0;

/// What to say when there is nothing to change.
fn headset_note(st: &Island) -> Option<&'static str> {
    let gear = st.headset_device().is_some_and(|d| d.gear.is_some());
    match &st.headset.as_ref()?.1 {
        Status::Connecting if gear => Some("Reading its settings…"),
        Status::Failed if gear => Some("It doesn't answer. Wake it up, and close its own software if that is open."),
        Status::Connecting => Some("Connecting to its controls…"),
        Status::Failed => Some("Another app is using its controls, most likely on your phone. Close that app, and this page connects by itself."),
        Status::Ready(s) if !s.has_controls() => Some("It shares its battery, but no settings."),
        _ => None,
    }
}

/// Full and visible height of what is under the headset page's title.
pub fn headset_height(st: &Island) -> (f32, f32) {
    let all = RINGS_H + match st.headset.as_ref().map(|h| &h.1) {
        Some(Status::Ready(s)) if s.has_controls() => s.lines().iter().map(headset::Line::height).sum(),
        _ => NOTE_H,
    };
    (all, all.min(SOUND_H))
}

fn body_lines(g: &Gfx, n: &Notice) -> usize {
    if n.raw.body.trim().is_empty() {
        0
    } else if g.text_width(&n.raw.body, Font::Body) > body_width(n) {
        2
    } else {
        1
    }
}

fn body_width(n: &Notice) -> f32 {
    if n.code.is_some() { 190.0 } else { 384.0 - 72.0 - PAD }
}

pub fn age(secs: i64) -> String {
    match secs {
        ..=59 => "now".into(),
        60..=3599 => format!("{}m", secs / 60),
        3600..=86_399 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86_400),
    }
}

pub fn hms(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Second bubble shown beside music while a timer runs.
pub fn bubble_rect(v: &View) -> Rect {
    let d = v.r.h;
    let x = v.r.x + v.r.w - d + (d + 6.0 + if v.cfg.notch { 9.0 } else { 0.0 }) * v.bubble;
    Rect::new(x, v.r.y + if v.cfg.notch { 5.0 * v.bubble } else { 0.0 }, d, d)
}

/// Room between the island and the bubble for installations.
const APART: f32 = 8.0;
/// The two let go of each other when they are this far apart.
pub const SNAP: f32 = 7.0;

/// Where the bubble for installations is when it is `out` (0 to 1) and `w` wide, and how far from its neighbour.
pub fn pod_rect(r: Rect, notch: bool, bubble: f32, (out, w): (f32, f32)) -> (Rect, f32) {
    let h = r.h.min(34.0);
    let side = if notch { 9.0 } else { 0.0 };
    // To the right of the timer, where there is one.
    let from = r.x + r.w + (r.h + 6.0 + side) * bubble;
    let gap = (w + APART + side * (1.0 - bubble)) * out - w;
    let x = (from + gap).min(CANVAS_W - w - 3.0);
    (Rect::new(x, r.y + if notch { 5.0 * out.min(1.0) } else { 0.0 }, w, h), gap)
}

/// Its width for what it says now.
pub fn pod_width(g: &Gfx, st: &Island, h: f32, named: bool) -> f32 {
    let mut w = h.min(34.0);
    if let Some(j) = st.progress.arrived() {
        return w + g.text_width(&j.name, Font::Small).min(150.0) + 12.0;
    }
    if st.progress.list.is_empty() {
        return w;
    }
    if let Some((_, most)) = pod_number(st) {
        w += g.text_width(most, Font::Pill) + 6.0;
    }
    if let Some(n) = pod_name(st).filter(|_| named) {
        w += g.text_width(&n, Font::Small).min(130.0) + 9.0;
    }
    w
}

/// How far it is, and the widest that this gets, so that the bubble keeps its width while it counts.
fn pod_number(st: &Island) -> Option<(String, &'static str)> {
    match st.progress.part() {
        Some(_) => Some((format!("{:.0}%", (st.progress.eased * 100.0).floor()), "100%")),
        None => st.progress.got().map(|n| (bytes(n as f64), "888 MB")),
    }
}

fn pod_name(st: &Island) -> Option<String> {
    let (j, more) = st.progress.first()?;
    Some(if more > 0 { format!("{} and {more} more", j.name) } else { j.name.clone() })
}

fn pod(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) -> Result<()> {
    let (b, _) = pod_rect(v.r, v.cfg.notch, v.bubble, (v.pod.0, v.pod.1));
    let p = &v.st.progress;
    let end = p.finished(v.now);
    let s = g.shape(b, b.h / 2.0, false)?;
    g.fill_shape(&s, v.pal.bg, 1.0);
    g.fade_down(&s, b, v.pal.fg, &[(0.0, 0.16 * v.pal.tone), (1.0, 0.22 * v.pal.tone)], Some(1.2))?;
    let c = match end {
        Some((false, _)) => v.pal.fix(RED),
        Some(_) => v.pal.fix(GREEN),
        None => v.pal.accent,
    };
    g.fade_down(&s, b, c, &[(0.35, 0.0), (1.0, 0.6)], Some(1.4))?;
    // What it says comes once it is on its way out.
    let a = ((v.pod.0 - 0.55) / 0.35).clamp(0.0, 1.0);
    if a > 0.01 {
        let (x, y) = (b.x + b.h / 2.0, b.y + b.h / 2.0);
        let r = b.h / 2.0 - 7.0;
        g.ring(x, y, r, 1.0, 2.4, v.pal.fg, 0.16 * a);
        match end {
            Some((well, _)) => {
                g.ring(x, y, r, 1.0, 2.4, c, a);
                if well {
                    g.path(&[(x - 4.0, y + 0.2), (x - 1.1, y + 3.0), (x + 4.2, y - 3.0)], 2.0, c, a);
                } else {
                    g.path(&[(x, y - 4.2), (x, y + 0.8)], 2.0, c, a);
                    g.dot(x, y + 4.2, 1.2, c, a);
                }
                if let Some(j) = p.arrived() {
                    g.clipped(&s, |g| {
                        let w = (b.x + b.w - 12.0 - (b.x + b.h)).max(0.0);
                        let full = g.text_width(&j.name, Font::Small).min(150.0).max(1.0);
                        g.text(&j.name, Font::Small, Rect::new(b.x + b.h - 1.0, b.y, full + 2.0, b.h), v.pal.fg, 0.9 * a * (w / full).clamp(0.0, 1.0).powi(2), Align::Left);
                    });
                }
            }
            None => {
                if p.part().is_some() {
                    g.ring(x, y, r, p.eased.max(0.02), 2.4, c, a);
                } else {
                    // Nobody tells how far it is, so it only shows that it goes on.
                    let from = (v.now * 0.9).fract() as f32 * std::f32::consts::TAU;
                    let arc: Vec<_> = (0..=20).map(|i| (from + i as f32 * 0.085).sin_cos()).map(|(s, c)| (x + r * s, y - r * c)).collect();
                    g.path(&arc, 2.4, c, a);
                }
                g.path(&[(x, y - 3.6), (x, y + 3.4)], 1.6, v.pal.fg, 0.9 * a);
                g.path(&[(x - 2.7, y + 0.9), (x, y + 3.6), (x + 2.7, y + 0.9)], 1.6, v.pal.fg, 0.9 * a);
                g.clipped(&s, |g| {
                    let mut left = b.x + b.h - 1.0;
                    if let Some((n, most)) = pod_number(v.st) {
                        let w = g.text_width(most, Font::Pill);
                        g.text(&n, Font::Pill, Rect::new(left, b.y, w + 2.0, b.h), v.pal.fg, a, Align::Left);
                        left += w + 6.0;
                    }
                    let w = b.x + b.w - 11.0 - left;
                    if let Some(n) = pod_name(v.st).filter(|_| w > 8.0) {
                        // Comes in as the bubble widens.
                        let full = g.text_width(&n, Font::Small).min(130.0).min(CANVAS_W - 14.0 - left).max(1.0);
                        g.text(&n, Font::Small, Rect::new(left, b.y, full.max(w), b.h), v.pal.fg, 0.7 * a * (w / full).clamp(0.0, 1.0).powi(2), Align::Left);
                    }
                });
            }
        }
    }
    if let Some(j) = p.first().map(|f| f.0).or(end.map(|e| e.1)) {
        let act = match (j.source, p.arrived()) {
            (Source::Browser, file) => Act::Reveal(file.map_or(String::new(), |f| f.name.clone())),
            (from, _) => Act::Updates(from),
        };
        hits.push(Hit { r: b, act, swipe: None });
    }
    Ok(())
}

/// What still ties the bubble to the island while it pulls away: a neck that gets thinner in the middle.
fn neck(g: &Gfx, v: &View) {
    let (b, gap) = pod_rect(v.r, v.cfg.notch, v.bubble, (v.pod.0, v.pod.1));
    if !v.pod.2 || v.bubble > 0.02 || gap <= -b.h / 2.0 || gap >= SNAP {
        return;
    }
    let cy = b.y + b.h / 2.0;
    let half = b.h * 0.34;
    // How far the edge of a round corner lies inside at this height.
    let inside = |top: f32, r: f32| {
        let d = (r - (cy - half - top)).clamp(0.0, r);
        r - (r * r - d * d).sqrt()
    };
    let x0 = v.r.x + v.r.w - if v.cfg.notch { 0.0 } else { inside(v.r.y, radius(&v.r, v.cfg)) } - 1.5;
    let x1 = b.x + inside(b.y, b.h / 2.0) + 1.5;
    if x1 <= x0 {
        return;
    }
    let thin = half * (1.0 - gap.max(0.0) / SNAP).powf(0.7);
    let side = |up: f32| (0..=14).map(move |i| i as f32 / 14.0).map(move |u| (x0 + (x1 - x0) * u, cy + up * (thin + (half - thin) * (2.0 * u - 1.0).powi(2))));
    let all: Vec<_> = side(-1.0).chain(side(1.0).collect::<Vec<_>>().into_iter().rev()).collect();
    g.area(&all, v.pal.bg, 1.0);
}

pub fn draw(g: &mut Gfx, v: &View) -> Result<Vec<Hit>> {
    let mut hits = Vec::new();
    let r = v.r;
    if v.pod.0 > 0.02 {
        pod(g, v, &mut hits)?;
    }
    if v.bubble > 0.02 {
        let b = bubble_rect(v);
        let s = g.shape(b, b.h / 2.0, false)?;
        g.fill_shape(&s, v.pal.bg, 1.0);
        g.fade_down(&s, b, v.pal.accent, &[(0.4, 0.0), (1.0, 0.5)], Some(1.4))?;
        if let Some(end) = v.st.timer_end {
            let t = ((end - v.now) / v.st.timer_len.max(1.0)) as f32;
            let c = b.centre();
            g.ring(c.0, c.1, 10.0, 1.0, 2.4, v.pal.fg, 0.16 * v.bubble);
            g.ring(c.0, c.1, 10.0, t, 2.4, v.pal.accent, v.bubble);
        }
        hits.push(Hit { r: b, act: Act::Toggle, swipe: None });
    }

    let shape = g.shape(r, radius(&r, v.cfg), v.cfg.notch)?;
    let big = ((r.h - 40.0) / 40.0).clamp(0.0, 1.0);
    if v.cfg.true_black {
        g.fill_shape(&shape, v.pal.bg, 1.0);
    } else {
        g.fade_down(&shape, r, v.pal.bg, &[(0.0, 1.0), (0.45, 0.96), (1.0, 0.96 - 0.22 * big)], None)?;
    }
    // A hairline keeps the white theme visible on white windows.
    g.fade_down(&shape, r, v.pal.fg, &[(0.0, 0.16 * v.pal.tone), (1.0, 0.22 * v.pal.tone)], Some(1.2))?;
    let live = !matches!(v.mode, Mode::Idle | Mode::Gaming);
    // Light pooled along the lower edge, then light under the pointer.
    let c = v.pal.accent;
    let vivid = c.0.max(c.1).max(c.2) - c.0.min(c.1).min(c.2);
    // Grey light reads as fog, so use less.
    let soft = (0.4 + 0.6 * (vivid * 2.0).min(1.0)) * v.cfg.light as f32 / 100.0;
    let pool = if live { (0.10 + 0.12 * big) * soft } else { 0.0 };
    g.glow(&shape, (r.x + r.w / 2.0, r.y + r.h), r.w * 0.62, 26.0 + 34.0 * big, v.pal.second, pool)?;
    // A light runs along under something new to read.
    if let (Mode::Brief, Some(t)) = (v.mode, v.age.filter(|t| *t < 1.9)) {
        let p = t / 1.9;
        let x = r.x + r.w * (1.25 * p * p * (3.0 - 2.0 * p) - 0.12);
        g.glow(&shape, (x, r.y + r.h), 90.0, 46.0, v.pal.accent, 0.55 * soft * (p * std::f32::consts::PI).sin())?;
    }
    if v.mode == Mode::Opening {
        let d = drop_at(v, 0.0);
        g.glow(&shape, (d.0, d.1), 46.0, 34.0, v.pal.accent, 0.55 * soft)?;
    }
    if let Some(p) = v.pointer {
        g.glow(&shape, p, 110.0, 90.0, v.pal.accent, 0.20 * v.light * soft)?;
    }
    let edge = ((if live { 0.55 } else { 0.10 } + 0.25 * v.light) * v.cfg.light as f32 / 100.0).min(1.0);
    g.fade_down(&shape, r, v.pal.second, &[(0.35, 0.0), (1.0, edge)], Some(1.4))?;

    if v.pod.0 > 0.02 {
        neck(g, v);
    }

    hits.push(Hit { r, act: Act::Toggle, swipe: None });
    // What was here before fades while the shape changes around it.
    let past = if v.ghost.0 > 0.01 { Some(g.shape(v.ghost.1, radius(&v.ghost.1, v.cfg), v.cfg.notch)?) } else { None };
    g.clipped(&shape, |g| {
        if let Some(s) = &past {
            g.clipped(s, |g| g.ghost(v.ghost.0));
        }
        g.fade = v.content.clamp(0.0, 1.0);
        let lift = if v.side == 0.0 { (1.0 - g.fade) * 7.0 } else { 0.0 };
        g.shift((1.0 - g.fade) * 26.0 * v.side, -lift);
        match v.mode {
            Mode::Idle => idle(g, v, &mut hits),
            Mode::Activity => activity(g, v, &mut hits),
            Mode::Hud => hud(g, v, &mut hits),
            Mode::Gaming => gaming(g, v),
            Mode::Brief => brief(g, v, &mut hits),
            Mode::Peek(id) => peek(g, v, id, &mut hits),
            Mode::Volume => volume(g, v, &mut hits),
            Mode::Opening => opening(g, v),
            Mode::Welcome => welcome(g, v, &mut hits),
            Mode::Expanded => expanded(g, v, &mut hits),
        }
        g.fade = 1.0;
        g.shift(0.0, 0.0);
    });
    Ok(hits)
}

pub fn hot(v: &View, r: Rect) -> bool {
    v.pointer.is_some_and(|p| r.has(p))
}

/// Small icon and level for each chosen device, ending at `right`. Returns the width used.
fn device_tags(g: &mut Gfx, v: &View, right: f32) -> f32 {
    let cy = v.r.y + v.r.h / 2.0;
    let list = tags(v.st, v.cfg);
    let mut x = right;
    for d in list.iter().rev() {
        let w = tag_width(g, d);
        x -= w;
        let a = if d.link == Link::Asleep { 0.45 } else { 0.9 };
        let c = level_colour(v, d);
        device_icon(g, d.class, x + 11.0, cy, 0.7, v.pal.fg, a);
        g.text(&d.battery.unwrap_or(0).to_string(), Font::Small, Rect::new(x + 22.0, v.r.y, w - 22.0, v.r.h), c, a, Align::Left);
        if d.charging {
            bolt(g, x + w - 8.0, cy, c, a);
        }
    }
    right - x
}

pub fn level_colour(v: &View, d: &Device) -> Rgb {
    match d.battery {
        _ if d.charging => v.pal.fix(GREEN),
        Some(b) if b <= v.cfg.low_battery.max(10) => v.pal.fix(RED),
        _ => v.pal.fg,
    }
}

fn bolt(g: &Gfx, x: f32, y: f32, c: Rgb, a: f32) {
    g.path(&[(x + 1.0, y - 4.0), (x - 1.8, y + 0.5), (x + 1.8, y + 0.0), (x - 1.0, y + 4.5)], 1.5, c, a);
}

/// `k` 1 fits a 22 unit square.
pub fn device_icon(g: &Gfx, class: Class, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    let w = 1.7 * k.max(0.8);
    let at = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
    let area = |dx: f32, dy: f32, w: f32, h: f32| Rect::new(x + dx * k, y + dy * k, w * k, h * k);
    match class {
        Class::Mouse => {
            g.frame_line(area(-6.0, -9.0, 12.0, 18.0), 6.0 * k, w, c, a);
            g.line(&[at(0.0, -5.5), at(0.0, -2.0)], w, c, a);
        }
        Class::Keyboard => {
            g.frame_line(area(-10.0, -6.5, 20.0, 13.0), 3.0 * k, w, c, a);
            for i in -1..=1 {
                let p = at(i as f32 * 5.0, -2.0);
                g.dot(p.0, p.1, 1.2 * k, c, a);
            }
            g.line(&[at(-4.0, 2.8), at(4.0, 2.8)], w, c, a);
        }
        Class::Headset => {
            let n = 14;
            let arc: Vec<_> = (0..=n).map(|i| { let q = std::f32::consts::PI * (1.0 + i as f32 / n as f32); at(8.5 * q.cos(), 1.0 + 9.0 * q.sin()) }).collect();
            g.path(&arc, w, c, a);
            g.fill(area(-10.0, 0.5, 5.0, 8.5), 2.2 * k, c, a);
            g.fill(area(5.0, 0.5, 5.0, 8.5), 2.2 * k, c, a);
        }
        Class::Controller => {
            g.frame_line(area(-10.5, -6.0, 21.0, 12.5), 6.0 * k, w, c, a);
            g.line(&[at(-7.0, 0.0), at(-3.0, 0.0)], w, c, a);
            g.line(&[at(-5.0, -2.0), at(-5.0, 2.0)], w, c, a);
            for (dx, dy) in [(4.0, 1.4), (6.6, -1.4)] {
                let p = at(dx, dy);
                g.dot(p.0, p.1, 1.4 * k, c, a);
            }
        }
        Class::Earbuds => {
            for s in [-1.0, 1.0] {
                let p = at(4.8 * s, -4.0);
                g.dot(p.0, p.1, 3.7 * k, c, a);
                g.line(&[at(7.0 * s, -3.5), at(7.0 * s, 7.5)], 2.8 * k, c, a);
            }
        }
        Class::Speaker => {
            g.frame_line(area(-6.5, -10.0, 13.0, 20.0), 3.5 * k, w, c, a);
            let (p, q) = (at(0.0, 3.2), at(0.0, -5.0));
            g.ring(p.0, p.1, 3.2 * k, 1.0, w, c, a);
            g.dot(q.0, q.1, 1.5 * k, c, a);
        }
        Class::Watch => {
            g.frame_line(area(-6.0, -6.0, 12.0, 12.0), 4.0 * k, w, c, a);
            for s in [-1.0, 1.0] {
                g.line(&[at(-2.8, 9.6 * s), at(2.8, 9.6 * s)], w * 1.3, c, a);
            }
            g.path(&[at(0.0, -2.6), at(0.0, 0.4), at(2.2, 1.6)], w * 0.85, c, a);
        }
        Class::Pen => {
            g.path(&[at(5.0, -9.0), at(9.0, -5.0), at(-4.5, 8.0), at(-9.0, 9.0), at(-8.0, 4.5), at(5.0, -9.0)], w, c, a);
            g.line(&[at(2.4, -6.4), at(6.4, -2.4)], w, c, a);
        }
        Class::Laptop => {
            g.frame_line(area(-7.5, -7.5, 15.0, 11.0), 2.2 * k, w, c, a);
            g.line(&[at(-10.0, 6.8), at(10.0, 6.8)], w * 1.15, c, a);
        }
        Class::Display => {
            g.frame_line(area(-10.0, -8.0, 20.0, 12.5), 2.4 * k, w, c, a);
            g.line(&[at(0.0, 4.8), at(0.0, 8.0)], w, c, a);
            g.line(&[at(-4.0, 8.4), at(4.0, 8.4)], w, c, a);
        }
        Class::Phone => {
            g.frame_line(area(-5.5, -9.5, 11.0, 19.0), 2.8 * k, w, c, a);
            g.line(&[at(-1.5, 6.5), at(1.5, 6.5)], w, c, a);
        }
        Class::Other => g.path(&[at(-4.5, -4.5), at(4.5, 4.5), at(0.0, 9.0), at(0.0, -9.0), at(4.5, -4.5), at(-4.5, 4.5)], w, c, a),
    }
}

/// Level as a ring with the device inside.
pub fn device_ring(g: &Gfx, v: &View, d: &Device, x: f32, y: f32, r: f32, grown: f32) {
    let a = if d.link == Link::On { 1.0 } else { 0.45 };
    let c = if d.charging || d.battery.is_some_and(|b| b <= v.cfg.low_battery.max(10)) { level_colour(v, d) } else { v.pal.accent };
    g.ring(x, y, r, 1.0, 2.6, v.pal.fg, 0.14);
    if let Some(b) = d.battery {
        g.ring(x, y, r, b as f32 / 100.0 * grown, 2.6, c, a);
    }
    device_icon(g, d.class, x, y, r / 21.0, v.pal.fg, 0.95 * a);
}

fn idle(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let items = items(g, v.st, v.cfg, (v.clock, v.date, v.fahrenheit), false, v.now);
    let count = if v.st.notices.is_empty() { 0.0 } else { COUNT_W };
    // Everything sits in the middle, the count at the right end.
    let mut x = r.x + (r.w - count - idle_width(&items)) / 2.0;
    if v.cfg.notch {
        x = x.min(r.x + r.w - count - 8.0 - idle_width(&items));
    }
    draw_items(g, v, items, x, hits);
    if count > 0.0 {
        let n = v.st.notices.len();
        let tag = if n > 9 { "9+".to_string() } else { n.to_string() };
        let (cx, cy) = (r.x + r.w - 17.0, r.y + r.h / 2.0);
        g.dot(cx, cy, 8.5, v.pal.accent, 0.22);
        g.text(&tag, Font::Small, Rect::new(cx - 12.0, r.y, 24.0, r.h), v.pal.accent, 1.0, Align::Centre);
    }
}

fn draw_items(g: &mut Gfx, v: &View, items: Vec<(Item, f32)>, mut x: f32, hits: &mut Vec<Hit>) {
    let r = v.r;
    let cy = r.y + r.h / 2.0;
    for (item, w) in items {
        let area = Rect::new(x - GAP / 2.0, r.y, w + GAP, r.h);
        if v.cfg.hover && hot(v, area) {
            g.fill(Rect::new(area.x, cy - 11.5, area.w, 23.0), 11.5, v.pal.fg, 0.12 * v.light);
        }
        let text = Rect::new(x, r.y, w + 2.0, r.h);
        let value = Rect { x: x + 18.0, w: w - 16.0, ..text };
        match item {
            Item::Of(Thing::Time) => g.text(v.clock, Font::Pill, text, v.pal.fg, 0.9, Align::Left),
            Item::Of(Thing::Date) => g.text(v.date, Font::Small, Rect { y: r.y + 0.5, ..text }, v.pal.fg, 0.66, Align::Left),
            Item::Of(Thing::Weather) => {
                if let Some(k) = &v.st.weather {
                    pages::icon(g, v, k.code, k.day, x + 8.0, cy, 0.86, 0.95);
                    g.text(&degrees(k.temp, v.fahrenheit), Font::Pill, Rect { x: x + 20.0, w: w - 18.0, ..text }, v.pal.fg, 0.9, Align::Left);
                }
            }
            Item::Of(Thing::Meeting) => {
                if let Some(m) = &v.st.meeting {
                    let c = if m.close { v.pal.accent } else { v.pal.fg };
                    calendar_sign(g, x + 7.0, cy + 0.4, 0.86, c, 0.95);
                    let lw = g.text_width(&m.left, Font::Pill) + 2.0;
                    g.text(&m.title, Font::Small, Rect { x: x + 20.0, y: r.y + 0.5, w: (w - 20.0 - lw - 4.0).clamp(0.0, TITLE_W), ..text }, v.pal.fg, 0.8, Align::Left);
                    if w > 20.0 + lw + 30.0 || v.mode == Mode::Activity {
                        g.text(&m.left, Font::Pill, Rect { x: x + w - lw, w: lw + 2.0, ..text }, c, 0.95, Align::Right);
                    }
                }
            }
            Item::Of(Thing::Batteries) => { device_tags(g, v, x + w); }
            Item::Of(Thing::Volume) => {
                if let Some(o) = v.st.audio.out {
                    speaker(g, v, x + 7.0, cy, if o.muted { 0.0 } else { o.at });
                    let s = if o.muted { "Off".into() } else { format!("{:.0}%", o.at * 100.0) };
                    g.text(&s, Font::Small, Rect { x: x + 21.0, w: w - 19.0, ..text }, v.pal.fg, 0.9, Align::Left);
                }
            }
            Item::Of(Thing::Disk) => {
                let d = v.st.stats.now().map(|r| r.disk).filter(|d| d.1 > 0);
                let c = if d.is_some_and(|d| part(d) >= 0.9) { v.pal.fix(RED) } else { v.pal.fg };
                g.frame_line(Rect::new(x, cy - 4.5, 14.0, 9.0), 2.4, 1.4, c, 0.9);
                g.line(&[(x + 3.0, cy + 1.6), (x + 7.4, cy + 1.6)], 1.3, c, 0.9);
                g.dot(x + 10.6, cy + 1.6, 1.0, c, 0.9);
                g.text(&d.map_or("–".into(), |d| bytes((d.1 - d.0.min(d.1)) as f64)), Font::Small, value, c, 0.9, Align::Left);
            }
            Item::Of(t) => {
                let now = v.st.stats.now();
                let part = now.and_then(|r| match t {
                    Thing::Processor => Some(r.cpu),
                    Thing::Graphics => r.gpu,
                    Thing::Memory => Some(r.memory_part()),
                    _ => None,
                });
                let c = if part.is_some_and(|p| p > 0.9) { v.pal.fix(RED) } else { v.pal.fg };
                if let Some(l) = t.load() {
                    load_sign(g, l, x + 7.0, cy, c, 0.9);
                }
                let s = match (t, now) {
                    (Thing::Network, Some(r)) => format!("{}/s", bytes(r.net.0 as f64)),
                    _ => part.map_or("–".into(), |p| format!("{:.0}%", p * 100.0)),
                };
                g.text(&s, Font::Small, value, c, 0.9, Align::Left);
            }
            Item::Sensors => draw_dots(g, v, x, cy),
            Item::Quiet => moon(g, x + 6.0, cy, 6.0, v.pal.accent, 0.95),
        }
        hits.push(Hit { r: area, act: Act::Show(item.page()), swipe: None });
        x += w + GAP;
    }
}

fn bars(g: &mut Gfx, x: f32, cy: f32, v: &View, playing: bool) {
    for i in 0..4 {
        let t = v.now as f32 * (5.1 + i as f32 * 1.7) + i as f32 * 1.9;
        let h = if let Some(b) = v.bars.filter(|_| playing) {
            3.0 + 13.0 * b[i]
        } else if playing && !v.beat.is_nan() {
            // Only the loudness is known, with each bar leaning a little its own way.
            3.0 + 12.0 * v.beat.clamp(0.0, 1.0).powf(0.7) * (0.62 + 0.38 * t.sin())
        } else if playing { 5.0 + 9.0 * (0.5 + 0.5 * t.sin() * (t * 0.37).cos()) } else { 3.0 };
        g.fill(Rect::new(x + i as f32 * 5.0, cy - h / 2.0, 3.0, h), 1.5, v.pal.accent, 1.0);
    }
}

fn activity(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let (mut r, cy) = (v.r, v.r.y + v.r.h / 2.0);
    let items = items(g, v.st, v.cfg, (v.clock, v.date, v.fahrenheit), true, v.now);
    let used = idle_width(&items);
    if used > 0.0 {
        draw_items(g, v, items, r.x + r.w - 13.0 - used, hits);
        r.w -= used + 12.0;
    }
    if v.st.live_media(v.now) {
        let Some(m) = &v.st.media else { return };
        let art = Rect::new(r.x + 6.0, cy - 11.0, 22.0, 22.0);
        match &m.art {
            Some(i) => g.image(i, art, 7.0),
            None => note(g, art, v.pal.accent),
        }
        let port = Rect::new(r.x + 37.0, r.y, r.w - 76.0, r.h);
        let at = m.now_at(v.now);
        match v.st.words.sung(at).filter(|_| m.playing && on_island(v.st, v.cfg)) {
            Some((i, t)) => sing(g, v, m, (i, t, at), port),
            None => g.text(&m.title, Font::Pill, port, v.pal.fg, 0.92, Align::Left),
        }
        bars(g, r.x + r.w - 32.0, cy, v, m.playing);
    } else if let Some(end) = v.st.timer_end {
        let t = ((end - v.now) / v.st.timer_len.max(1.0)) as f32;
        g.ring(r.x + 19.0, cy, 8.0, 1.0, 2.4, v.pal.fg, 0.16);
        g.ring(r.x + 19.0, cy, 8.0, t, 2.4, v.pal.accent, 1.0);
        g.text(&hms((end - v.now).ceil()), Font::Pill, Rect::new(r.x + 34.0, r.y, r.w - 48.0, r.h), v.pal.fg, 0.95, Align::Right);
    }
}

/// Whether the closed island shows the words of what plays.
fn on_island(st: &Island, cfg: &Config) -> bool {
    cfg.lyrics == Show::Island && matches!(st.words.found, Found::Timed(_))
}

/// Measures the words once, for the page and for the closed island.
pub fn lay_words(g: &Gfx, w: &mut Words) {
    let (mut y, mut tops, mut wide) = (0.0, vec![0.0], 0f32);
    for i in 0..w.lines() {
        let s = w.line(i);
        // Words that don't fit break before the end of the line.
        let n = if s.is_empty() { 0.4 } else { (g.text_width(s, Font::Lead) * 1.06 / (WIDE - 2.0 * PAD)).ceil().clamp(1.0, 4.0) };
        y += 12.0 + 21.0 * n;
        tops.push(y);
        wide = wide.max(g.text_width(s, Font::Pill));
    }
    (w.tops, w.wide) = (tops, wide);
}

/// The line that is sung comes up from below, and the one before leaves above. A note where nobody sings.
fn sing(g: &mut Gfx, v: &View, m: &Media, (i, t, at): (usize, f32, f64), port: Rect) {
    let w = &v.st.words;
    let Found::Timed(all) = &w.found else { return };
    g.clip_rect(port, |g| {
        let show = |i: Option<usize>, dy: f32, a: f32, done: f32| {
            let s = match i {
                Some(i) if !all[i].1.is_empty() => all[i].1.as_str(),
                _ => m.title.as_str(),
            };
            // A long line moves along while it is sung.
            let over = (g.text_width(s, Font::Pill) + 2.0 - port.w).max(0.0);
            let x = port.x - over * ((done - 0.2) / 0.6).clamp(0.0, 1.0);
            g.text(s, Font::Pill, Rect { x, y: port.y + dy, w: port.w + over, ..port }, v.pal.fg, 0.94 * a, Align::Left);
        };
        let until = all.get(i + 1).map_or(m.duration, |n| n.0);
        let done = ((at - all[i].0) / (until - all[i].0).clamp(0.5, 8.0)) as f32;
        if t < 1.0 {
            show(i.checked_sub(1), -15.0 * t, 1.0 - t, 1.0);
        }
        show(Some(i), 15.0 * (1.0 - t), t, done);
    });
}

/// An arrow that falls into a tray, over and over.
fn falling(g: &Gfx, v: &View, x: f32, cy: f32) {
    let t = (v.now as f32 * 0.9).fract();
    let (y, a) = (cy - 6.0 + 7.0 * t * t * (3.0 - 2.0 * t), (1.0 - (2.0 * t - 1.0).powi(4)) * 0.95);
    g.line(&[(x, y - 4.0), (x, y + 3.0)], 1.9, v.pal.accent, a);
    g.path(&[(x - 3.4, y - 0.2), (x, y + 3.4), (x + 3.4, y - 0.2)], 1.9, v.pal.accent, a);
    g.path(&[(x - 6.5, cy + 3.5), (x - 6.5, cy + 7.0), (x + 6.5, cy + 7.0), (x + 6.5, cy + 3.5)], 1.7, v.pal.fg, 0.8);
}

/// What shows over a game.
enum Played<'a> {
    Load(Load, Option<f32>),
    Device(&'a Device),
    Mic(bool),
}

/// With the width of each. Numbers keep their room, so that nothing moves while they change.
fn gaming_parts<'a>(g: &Gfx, st: &'a Island, cfg: &Config) -> Vec<(Played<'a>, f32)> {
    let mut v = vec![];
    let n = st.stats.now();
    let w = 24.0 + g.text_width("00%", Font::Small) + 8.0;
    v.push((Played::Load(Load::Cpu, n.map(|n| n.cpu)), w));
    if let Some(u) = n.and_then(|n| n.gpu) {
        v.push((Played::Load(Load::Gpu, Some(u)), w));
    }
    if cfg.devices {
        for class in [Class::Mouse, Class::Headset] {
            // Only one of each: there is little room.
            if let Some(d) = st.devices.present().find(|d| d.battery.is_some() && (d.class == class || class == Class::Headset && d.class == Class::Earbuds)) {
                v.push((Played::Device(d), tag_width(g, d) + 6.0));
            }
        }
    }
    if let Some(m) = st.audio.mic {
        v.push((Played::Mic(m.muted), 20.0));
    }
    v
}

fn gaming(g: &mut Gfx, v: &View) {
    let (r, cy) = (v.r, v.r.y + v.r.h / 2.0);
    let mut x = r.x + 10.0;
    for (p, w) in gaming_parts(g, v.st, v.cfg) {
        match p {
            Played::Load(l, n) => {
                load_sign(g, l, x + 9.0, cy, v.pal.fg, 0.75);
                let s = n.map_or("–".into(), |n| if n >= 0.995 { "100".into() } else { format!("{:.0}%", n * 100.0) });
                let c = if n.is_some_and(|n| n > 0.94) { v.pal.fix(RED) } else { v.pal.fg };
                g.text(&s, Font::Small, Rect::new(x + 21.0, r.y, w - 21.0, r.h), c, 0.95, Align::Left);
            }
            Played::Device(d) => {
                device_icon(g, d.class, x + 9.0, cy, 0.64, v.pal.fg, 0.8);
                g.text(&d.battery.unwrap_or(0).to_string(), Font::Small, Rect::new(x + 20.0, r.y, w - 20.0, r.h), level_colour(v, d), 0.95, Align::Left);
                if d.charging {
                    bolt(g, x + w - 12.0, cy, level_colour(v, d), 0.95);
                }
            }
            Played::Mic(muted) => microphone(g, v, x + 10.0, cy, muted),
        }
        x += w;
    }
}

fn hud(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let (r, cy) = (v.r, v.r.y + v.r.h / 2.0);
    let label = |g: &mut Gfx, s: &str, c: Rgb| g.text(s, Font::Pill, Rect::new(r.x + 38.0, r.y, r.w - 76.0, r.h), c, 0.95, Align::Centre);
    match v.st.hud() {
        Some(Hud::Volume { level, muted }) => {
            let shown = if *muted { 0.0 } else { v.vol };
            speaker(g, v, r.x + 21.0, cy, shown);
            let bar = Rect::new(r.x + 40.0, cy - 2.5, r.w - 88.0, 5.0);
            g.fill(bar, 2.5, v.pal.fg, 0.18);
            if !*muted {
                g.sweep(Rect { w: (bar.w * shown).max(5.0), ..bar }, 2.5, v.pal.accent, v.pal.second, 1.0);
            }
            let s = if *muted { "Mute".to_string() } else { format!("{}", (level * 100.0).round()) };
            g.text(&s, Font::Small, Rect::new(r.x + r.w - 46.0, r.y, 32.0, r.h), v.pal.fg, 0.8, Align::Right);
        }
        Some(Hud::Power { percent, charging }) => {
            let (percent, charging) = (*percent, *charging);
            let c = if charging { v.pal.fix(GREEN) } else if percent <= 20 { v.pal.fix(RED) } else { v.pal.fg };
            battery(g, r.x + 14.0, cy, percent, c);
            label(g, if charging { "Charging" } else if percent <= 20 { "Battery low" } else { "On battery" }, v.pal.fg);
            g.text(&format!("{percent}%"), Font::Pill, Rect::new(r.x + r.w - 52.0, r.y, 38.0, r.h), c, 1.0, Align::Right);
        }
        Some(Hud::Device(news, d)) => {
            device_ring(g, v, d, r.x + 31.0, cy, 17.0, g.fade);
            let right = if d.battery.is_some() { 66.0 } else { PAD };
            let t = Rect::new(r.x + 60.0, cy - 18.0, r.w - 60.0 - right, 18.0);
            g.text(&d.name, Font::Title, t, v.pal.fg, 1.0, Align::Left);
            let (s, c) = match news {
                DeviceNews::Connected if d.charging => ("Connected, charging", v.pal.fix(GREEN)),
                DeviceNews::Connected => ("Connected", v.pal.accent),
                DeviceNews::Disconnected => ("Disconnected", v.pal.fg.mix(v.pal.bg, 0.4)),
                DeviceNews::Low => ("Battery low", v.pal.fix(RED)),
                DeviceNews::Empty => ("Charge it now, almost empty", v.pal.fix(RED)),
            };
            g.text(s, Font::Body, Rect { y: cy + 1.0, h: 17.0, ..t }, c, 0.95, Align::Left);
            if let Some(b) = d.battery {
                g.text(&format!("{b}%"), Font::Title, Rect::new(r.x + r.w - 64.0, r.y, 64.0 - PAD, r.h), level_colour(v, d), 1.0, Align::Right);
            }
        }
        Some(Hud::Output(name)) => {
            speaker(g, v, r.x + 21.0, cy, 1.0);
            g.text(name, Font::Pill, Rect::new(r.x + 38.0, r.y, r.w - 38.0 - PAD, r.h), v.pal.fg, 0.95, Align::Left);
        }
        Some(Hud::Update(u)) => {
            let x = r.x + 21.0;
            if matches!(u, UpdateNews::Updated(_) | UpdateNews::UpToDate) {
                g.line(&[(x - 5.0, cy), (x - 1.0, cy + 4.0), (x + 6.0, cy - 5.0)], 2.2, v.pal.fix(GREEN), 1.0);
            } else {
                // An arrow into a tray.
                g.line(&[(x, cy - 7.0), (x, cy + 2.0)], 2.0, v.pal.accent, 1.0);
                g.line(&[(x - 4.0, cy - 1.5), (x, cy + 2.5), (x + 4.0, cy - 1.5)], 2.0, v.pal.accent, 1.0);
                g.line(&[(x - 6.0, cy + 6.5), (x + 6.0, cy + 6.5)], 2.0, v.pal.accent, 1.0);
            }
            label(g, &u.text(), v.pal.fg);
        }
        Some(Hud::TimerDone) => {
            g.ring(r.x + 19.0, cy, 8.0, 1.0, 2.4, v.pal.accent, 1.0);
            label(g, "Time's up", v.pal.fg);
        }
        Some(Hud::Mic(muted)) => {
            microphone(g, v, r.x + 21.0, cy, *muted);
            label(g, if *muted { "Microphone off" } else { "Microphone on" }, v.pal.fg);
        }
        Some(Hud::Quiet(on)) => {
            moon(g, r.x + 20.0, cy, 7.0, v.pal.accent, if *on { 1.0 } else { 0.4 });
            label(g, if *on { "Quiet" } else { "Quiet is off" }, v.pal.fg);
        }
        Some(Hud::Light(p)) => {
            screens::sun(g, r.x + 21.0, cy, 1.0, *p, v.pal.fg, 0.95);
            let bar = Rect::new(r.x + 40.0, cy - 2.5, r.w - 88.0, 5.0);
            g.fill(bar, 2.5, v.pal.fg, 0.18);
            g.sweep(Rect { w: (bar.w * p).max(5.0), ..bar }, 2.5, v.pal.accent, v.pal.second, 1.0);
            g.text(&format!("{}", (p * 100.0).round()), Font::Small, Rect::new(r.x + r.w - 46.0, r.y, 32.0, r.h), v.pal.fg, 0.8, Align::Right);
        }
        Some(Hud::NightLight(on)) => {
            screens::bulb(g, r.x + 20.0, cy, v.pal.accent, if *on { 1.0 } else { 0.4 });
            label(g, if *on { "Night light" } else { "Night light off" }, v.pal.fg);
        }
        Some(Hud::Meeting(e, _)) => {
            hits.push(Hit { r, act: Act::Show(Page::Calendar), swipe: None });
            let left = (e.start - v.unix) as f32;
            // Empties over the last ten minutes, and beats once it is time.
            let (x, full) = (r.x + 33.0, (left / 600.0).clamp(0.0, 1.0));
            g.ring(x, cy, 18.0, 1.0, 2.6, v.pal.fg, 0.14);
            g.ring(x, cy, 18.0, if left <= 0.0 { 1.0 } else { full }, 2.6, v.pal.accent, 1.0);
            calendar_sign(g, x, cy + 0.4, 1.05, v.pal.fg, 0.95);
            let room = if e.link.is_some() { 80.0 } else { 0.0 };
            let t = Rect::new(r.x + 64.0, cy - 19.0, r.w - 64.0 - room - PAD, 19.0);
            g.text(&e.title, Font::Title, t, v.pal.fg, 1.0, Align::Left);
            let when = match until(e.start, v.unix) {
                s if s == "now" => "Starts now".to_string(),
                s if left > 0.0 => format!("Starts {s}"),
                s => format!("Going on {s}"),
            };
            // Many places are the link once more.
            let place = Some(e.place.lines().next().unwrap_or("")).filter(|p| !p.is_empty() && !p.contains("://")).map_or(String::new(), |p| format!(" · {p}"));
            g.text(&format!("{when}{place}"), Font::Body, Rect { y: cy + 1.0, h: 17.0, ..t }, if left <= 60.0 { v.pal.accent } else { v.pal.fg }, if left <= 60.0 { 1.0 } else { 0.68 }, Align::Left);
            if let Some(u) = &e.link {
                button(g, v, Rect::new(r.x + r.w - PAD - 66.0, cy - 16.0, 66.0, 32.0), "Join", true, Act::Join(u.clone()), hits);
            }
        }
        Some(Hud::Sensor(u)) => {
            if u.camera {
                camera(g, r.x + 21.0, r.y + 29.0, v.pal.fix(GREEN));
            } else {
                microphone(g, v, r.x + 21.0, r.y + 29.0, false);
            }
            let t = Rect::new(r.x + 46.0, r.y + 11.0, r.w - 62.0, 18.0);
            g.text(&u.app, Font::Title, t, v.pal.fg, 0.96, Align::Left);
            g.text(&format!("{} in use", u.what()), Font::Small, Rect { y: r.y + 30.0, h: 16.0, ..t }, v.pal.fg, 0.6, Align::Left);
        }
        Some(Hud::Clipped(done)) => {
            clip_sign(g, r.x + 20.0, cy, 1.0, if *done { v.pal.accent } else { v.pal.fix(RED) }, 1.0);
            label(g, if *done { "Copied" } else { "Clipboard is busy" }, v.pal.fg);
        }
        Some(Hud::Copied) => {
            let x = r.x + 19.0;
            g.line(&[(x - 5.0, cy), (x - 1.0, cy + 4.0), (x + 6.0, cy - 5.0)], 2.2, v.pal.fix(GREEN), 1.0);
            label(g, "Code copied", v.pal.fg);
        }
        None => {}
    }
}

/// Where the light is that runs through the island as it comes in, `ago` seconds before now.
fn drop_at(v: &View, ago: f32) -> (f32, f32) {
    let t = (v.now - v.st.opening.unwrap_or(v.now)) as f32 - ago;
    let ease = |from: f32, long: f32| {
        let k = ((t - from) / long).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    // From the middle to the right, as in our sign, and then to where the greeting has its own.
    let at = 0.5 + 0.5 * ease(0.30, 0.42) - ease(0.86, 0.50);
    let (r, half) = (v.r, v.r.h / 2.0);
    (r.x + half + (r.w - r.h).max(0.0) * at, r.y + half)
}

fn opening(g: &mut Gfx, v: &View) {
    g.fade = 1.0;
    g.shift(0.0, 0.0);
    let size = v.r.h * 0.21;
    for i in (0..9).rev() {
        let (x, y) = drop_at(v, i as f32 * 0.014);
        let k = 1.0 - i as f32 / 9.0;
        let c = v.pal.second.mix(v.pal.accent, k);
        g.dot(x, y, size * (0.45 + 0.55 * k), c, if i == 0 { 1.0 } else { 0.34 * k * k });
    }
}

/// 0 to 1 within `long` seconds from `from` on, a little past its end and back.
fn pop(t: f32, from: f32, long: f32) -> f32 {
    let x = ((t - from) / long).clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * x * x * x + 1.4 * x * x
}

/// The widest a greeting gets.
const WIDEST: f32 = 460.0;

/// A greeting or a bit of news: its words rise one after the other beside a living sign.
fn brief(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let Some(b) = &v.st.brief else { return };
    let (r, l) = (v.r, b.line());
    let t = v.age.unwrap_or(1e3);
    sign(g, v, l, r.x + 32.0, r.y + r.h / 2.0, t);
    let x = r.x + 62.0;
    let words = Rect::new(x, r.y + 10.0, r.w - 62.0 - 14.0, 21.0);
    // The island may still be growing around it.
    if t > 1.2 || g.text_width(&l.title, Font::Lead) > WIDEST - 76.0 {
        g.text(&l.title, Font::Lead, words, v.pal.fg, 1.0, Align::Left);
    } else {
        let mut end = 0;
        for (i, w) in l.title.split_inclusive(' ').enumerate() {
            end += w.len();
            let w = w.trim_end();
            let wide = g.text_width(w, Font::Lead);
            // Where it stands in the whole line.
            let at = g.text_width(l.title[..end].trim_end(), Font::Lead) - wide;
            let p = pop(t, 0.10 + 0.07 * i as f32, 0.42);
            g.text(w, Font::Lead, Rect::new(x + at, words.y + (1.0 - p) * 13.0, wide + 6.0, words.h), v.pal.fg, p.clamp(0.0, 1.0), Align::Left);
        }
    }
    let p = ((t - 0.34) / 0.4).clamp(0.0, 1.0);
    g.text(&l.about, Font::Small, Rect::new(x + (1.0 - p) * (1.0 - p) * 10.0, r.y + 31.0, words.w, 16.0), v.pal.fg, 0.66 * p, Align::Left);
    let page = match l.sign {
        Sign::Part(_) => Page::Calendar,
        Sign::Sky(..) => Page::Weather,
        Sign::Battery(_) => Page::Devices,
        Sign::Calendar => Page::Calendar,
        Sign::Bell => Page::Home,
    };
    hits.push(Hit { r, act: Act::Show(page), swipe: None });
}

fn sign(g: &mut Gfx, v: &View, l: &Said, x: f32, y: f32, t: f32) {
    let p = pop(t, 0.0, 0.55);
    // Far along it stands still, for those without animations.
    let run = if t > 900.0 { 0.0 } else { t };
    let sun = v.pal.fix(ORANGE.mix(Rgb(1.0, 0.85, 0.3), 0.7));
    match l.sign {
        Sign::Part(Part::Morning) => {
            // It comes up behind the horizon.
            let edge = y + 9.0;
            g.clip_rect(Rect::new(x - 20.0, y - 24.0, 40.0, edge - 1.5 - y + 24.0), |g| pages::shining(g, x, edge + 9.0 - 11.0 * p, 1.45, sun, 1.0, run * 0.35));
            g.line(&[(x - 14.0 * p.min(1.0), edge), (x + 14.0 * p.min(1.0), edge)], 2.0, v.pal.fg, 0.85);
        }
        Sign::Part(Part::Afternoon) => pages::shining(g, x, y, 1.55 * p, sun, p.clamp(0.0, 1.0), run * 0.5 - (1.0 - p) * 1.6),
        Sign::Part(Part::Evening) => {
            pages::moon(g, x - 1.0, y + 1.0 + (1.0 - p) * 14.0, 1.5, sun, p.clamp(0.0, 1.0));
            for (i, (dx, dy, k)) in [(9.0, -9.0, 1.5), (12.0, 0.0, 1.0), (3.0, -12.5, 1.0)].into_iter().enumerate() {
                let glint = if run > 0.0 { 0.65 + 0.35 * (run * 2.6 + i as f32 * 2.1).sin() } else { 0.9 };
                g.dot(x + dx, y + dy, k, v.pal.fg, glint * pop(t, 0.3 + 0.12 * i as f32, 0.4).clamp(0.0, 1.0));
            }
        }
        Sign::Sky(code, day) => pages::alive(g, v, code, day, (x, y, 1.6 * p.max(0.05), p.clamp(0.0, 1.0)), run),
        Sign::Battery(b) => {
            let c = if b <= 20 { v.pal.fix(RED) } else { v.pal.fg };
            battery(g, x - 13.0, y, (b as f32 * p.clamp(0.0, 1.0)) as u8, c);
        }
        Sign::Calendar => calendar_sign(g, x, y, 1.5, v.pal.accent, p.clamp(0.0, 1.0)),
        Sign::Bell => {
            // Rings, and comes to rest.
            let (s, c) = (if run > 0.0 { 0.42 * (run * 13.0).sin() * (-run * 1.8).exp() } else { 0.0 }).sin_cos();
            let q = |dx: f32, dy: f32| (x + 1.5 * (dx * c - (dy + 7.0) * s), y - 10.0 + 1.5 * (dx * s + (dy + 7.0) * c));
            let bell = [(-7.0, 4.0), (-4.8, 1.0), (-4.8, -2.0), (-2.6, -5.6), (0.0, -6.6), (2.6, -5.6), (4.8, -2.0), (4.8, 1.0), (7.0, 4.0), (-7.0, 4.0)].map(|d| q(d.0, d.1));
            g.path(&bell, 2.2, v.pal.fg, p.clamp(0.0, 1.0));
            g.line(&[q(-1.6, 6.8), q(1.6, 6.8)], 2.2, v.pal.fg, p.clamp(0.0, 1.0));
        }
    }
}

fn icon(g: &mut Gfx, n: &Notice, r: Rect, accent: Rgb) {
    match &n.raw.icon {
        Some(i) => g.image(i, r, r.w * 0.27),
        None => {
            g.fill(r, r.w * 0.27, accent, 0.22);
            let c = n.raw.app.chars().find(|c| c.is_alphanumeric()).unwrap_or('•');
            g.text(&c.to_uppercase().to_string(), if r.w > 38.0 { Font::Clock } else { Font::Title }, r, accent, 1.0, Align::Centre);
        }
    }
}

fn app_name(n: &Notice) -> &str {
    if n.raw.app.trim().is_empty() { "Windows" } else { &n.raw.app }
}

fn headline(n: &Notice) -> &str {
    if !n.raw.title.trim().is_empty() {
        &n.raw.title
    } else if !n.raw.body.trim().is_empty() {
        &n.raw.body
    } else {
        "New notification"
    }
}

pub fn button(g: &mut Gfx, v: &View, r: Rect, s: &str, primary: bool, act: Act, hits: &mut Vec<Hit>) {
    let h = hot(v, r);
    if primary {
        g.fill(r, r.h / 2.0, v.pal.accent, if h { 1.0 } else { 0.9 });
    } else {
        g.fill(r, r.h / 2.0, v.pal.fg, if h { 0.2 } else { 0.11 });
    }
    g.text(s, Font::Button, r, if primary { v.pal.on_accent() } else { v.pal.fg }, 0.95, Align::Centre);
    hits.push(Hit { r, act, swipe: None });
}

fn swiped(v: &View, id: u32) -> f32 {
    v.swipe.filter(|s| s.0 == id).map_or(0.0, |s| s.1)
}

fn peek(g: &mut Gfx, v: &View, id: u32, hits: &mut Vec<Hit>) {
    let Some(n) = v.st.notice(id) else { return };
    let base = g.fade;
    let (r, dx) = (v.r, swiped(v, id));
    g.fade = base * (1.0 - dx.abs() / 330.0).clamp(0.0, 1.0);
    let x = r.x + dx;
    hits.push(Hit { r, act: Act::Open(id), swipe: Some(vec![id]) });
    icon(g, n, Rect::new(x + 14.0, r.y + (r.h.min(100.0) - 44.0) / 2.0, 44.0, 44.0), v.pal.accent);
    let tx = x + 72.0;
    let tw = r.w - 72.0 - PAD;
    let top = r.y + 13.0;
    g.text(app_name(n), Font::Small, Rect::new(tx, top, tw - 34.0, 15.0), v.pal.accent, 0.95, Align::Left);
    let bw = body_width(n);
    g.text(headline(n), Font::Title, Rect::new(tx, top + 16.0, bw, 19.0), v.pal.fg, 1.0, Align::Left);
    g.text_lines(&n.raw.body, Font::Body, Rect::new(tx, top + 36.0, bw, 34.5), v.pal.fg, 0.68, Align::Left, true);
    if let Some(c) = &n.code {
        let b = Rect::new(x + r.w - 14.0 - 104.0, r.y + r.h / 2.0 - 15.0, 104.0, 30.0);
        button(g, v, b, &format!("Copy {c}"), true, Act::Copy(c.clone()), hits);
    } else if v.pointer.is_some() {
        let b = Rect::new(r.x + r.w - 36.0, r.y + 8.0, 26.0, 26.0);
        cross(g, v, b);
        hits.push(Hit { r: b, act: Act::Dismiss(vec![id]), swipe: None });
    } else {
        g.text(&age(v.unix - n.raw.time), Font::Small, Rect::new(x + r.w - 60.0, top, 60.0 - PAD, 15.0), v.pal.fg, 0.5, Align::Right);
    }
    g.fade = base;
}

fn cross(g: &mut Gfx, v: &View, b: Rect) {
    let (x, y) = b.centre();
    let a = if hot(v, b) { 1.0 } else { 0.6 };
    g.dot(x, y, 10.0, v.pal.fg, if hot(v, b) { 0.2 } else { 0.1 });
    g.line(&[(x - 3.2, y - 3.2), (x + 3.2, y + 3.2)], 1.6, v.pal.fg, a);
    g.line(&[(x - 3.2, y + 3.2), (x + 3.2, y - 3.2)], 1.6, v.pal.fg, a);
}

fn welcome(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let w = r.w - 2.0 * PAD - 8.0;
    let x = r.x + PAD + 4.0;
    g.text("Let the island replace Windows pop-ups", Font::Title, Rect::new(x, r.y + 16.0, w, 20.0), v.pal.fg, 1.0, Align::Left);
    g.text_lines(
        "One press turns on Do not disturb in Windows. Its pop-ups stop, and notifications still arrive here and in Notification Center.",
        Font::Body, Rect::new(x, r.y + 41.0, w, 54.0), v.pal.fg, 0.7, Align::Left, true,
    );
    let y = r.y + r.h - 46.0;
    button(g, v, Rect::new(x, y, 110.0, 32.0), "Set it up", true, Act::SetUp, hits);
    button(g, v, Rect::new(x + 120.0, y, 84.0, 32.0), "Not now", false, Act::WelcomeDone, hits);
}

fn expanded(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    match v.st.page {
        Page::Home => {}
        Page::Sound => return sound(g, v, hits),
        Page::Headset => return headset_page(g, v, hits),
        Page::Calendar => return pages::calendar(g, v, hits),
        Page::Weather => return pages::weather(g, v, hits),
        Page::Devices => return pages::devices(g, v, hits),
        Page::Battery => return pages::battery(g, v, hits),
        Page::Pc => return pages::pc(g, v, hits),
        Page::Shelf => return pages::shelf(g, v, hits),
        Page::Clips => return pages::clips(g, v, hits),
        Page::Lyrics => return pages::lyrics(g, v, hits),
        Page::Search => return pages::search(g, v, hits, false),
        Page::Screens | Page::Screen => return screens::page(g, v, hits),
    }
    let r = v.r;
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    let w = right - x;
    let mut y = r.y + 12.0;

    let cw = g.text_width(v.clock, Font::Clock);
    let dw = g.text_width(v.date, Font::Small);
    let mut link = |g: &mut Gfx, x: f32, w: f32, page: Page| {
        let b = Rect::new(x - 7.0, y, w + 14.0, 28.0);
        if hot(v, b) {
            g.fill(b, 12.0, v.pal.fg, 0.1);
        }
        hits.push(Hit { r: b, act: Act::Page(page), swipe: None });
    };
    link(g, x, cw + 10.0 + dw, Page::Calendar);
    g.text(v.clock, Font::Clock, Rect::new(x, y, cw + 4.0, 28.0), v.pal.fg, 1.0, Align::Left);
    g.text(v.date, Font::Small, Rect::new(x + cw + 10.0, y + 3.0, dw + 2.0, 24.0), v.pal.fg, 0.6, Align::Left);
    if v.cfg.weather() {
        let wx = x + cw + dw + 32.0;
        match &v.st.weather {
            Some(k) => {
                let t = degrees(k.temp, v.fahrenheit);
                let tw = g.text_width(&t, Font::Pill);
                link(g, wx, 22.0 + tw, Page::Weather);
                pages::icon(g, v, k.code, k.day, wx + 9.0, y + 14.0, 0.95, 1.0);
                g.text(&t, Font::Pill, Rect::new(wx + 22.0, y + 1.0, tw + 2.0, 28.0), v.pal.fg, 0.9, Align::Left);
            }
            None => {
                link(g, wx, g.text_width("Weather", Font::Small), Page::Weather);
                g.text("Weather", Font::Small, Rect::new(wx, y + 3.0, 60.0, 24.0), v.pal.accent, 0.95, Align::Left);
            }
        }
    }
    let m = Rect::new(right - 24.0, y + 1.0, 28.0, 28.0);
    if hot(v, m) {
        g.dot(m.centre().0, m.centre().1, 14.0, v.pal.fg, 0.14);
    }
    sliders(g, m.centre().0, m.centre().1, v.pal.fg, 0.85);
    hits.push(Hit { r: m, act: Act::Settings, swipe: None });
    let b = Rect::new(m.x - 32.0, m.y, 28.0, 28.0);
    if hot(v, b) {
        g.dot(b.centre().0, b.centre().1, 14.0, v.pal.fg, 0.14);
    }
    chip(g, b.centre().0, b.centre().1, 1.15, v.pal.fg, 0.85);
    hits.push(Hit { r: b, act: Act::Page(Page::Pc), swipe: None });
    let b = Rect::new(b.x - 32.0, b.y, 28.0, 28.0);
    if hot(v, b) {
        g.dot(b.centre().0, b.centre().1, 14.0, v.pal.fg, 0.14);
    }
    glass(g, b.centre().0, b.centre().1, 1.0, v.pal.fg, 0.85);
    hits.push(Hit { r: b, act: Act::Search, swipe: None });
    // With a long date there may be no room for the level in words.
    let taken = x + cw + dw + if v.cfg.weather() { 90.0 } else { 20.0 };
    let m = b;
    if let Some((p, ac)) = v.battery.filter(|_| taken < m.x - 38.0) {
        battery(g, m.x - 36.0, m.centre().1, p, if ac { v.pal.fix(GREEN) } else if p <= 20 { v.pal.fix(RED) } else { v.pal.fg });
        if taken < m.x - 70.0 {
            g.text(&format!("{p}%"), Font::Small, Rect::new(m.x - 84.0, y + 1.0, 42.0, 28.0), v.pal.fg, 0.7, Align::Right);
        }
    }
    y += 40.0;

    // Who is listening or watching. A click leads to Windows' switches for it.
    for u in v.st.sensors.list.iter().take(3) {
        let row = Rect::new(x - 8.0, y - 2.0, w + 16.0, SENSOR_H - 4.0);
        g.fill(row, 11.0, v.pal.fg, if hot(v, row) { 0.13 } else { 0.06 });
        let mut dx = x + 6.0;
        for c in [(u.camera, GREEN), (u.mic, ORANGE)].into_iter().filter(|c| c.0) {
            g.dot(dx, row.centre().1, 3.5, v.pal.fix(c.1), 1.0);
            dx += 11.0;
        }
        let ww = g.text_width(u.what(), Font::Small) + 4.0;
        g.text(&u.app, Font::Pill, Rect::new(x + 30.0, row.y, w - 40.0 - ww, row.h), v.pal.fg, 0.95, Align::Left);
        g.text(u.what(), Font::Small, Rect::new(right - ww - 2.0, row.y, ww, row.h), v.pal.fg, 0.6, Align::Right);
        hits.push(Hit { r: row, act: Act::Link(if u.camera { "ms-settings:privacy-webcam" } else { "ms-settings:privacy-microphone" }), swipe: None });
        y += SENSOR_H;
    }

    if let Some(m) = meeting(v.st) {
        let row = Rect::new(x - 8.0, y - 2.0, w + 16.0, SENSOR_H - 4.0);
        g.fill(row, 11.0, v.pal.fg, if hot(v, row) { 0.13 } else { 0.06 });
        hits.push(Hit { r: row, act: Act::Page(Page::Calendar), swipe: None });
        calendar_sign(g, x + 10.0, row.centre().1 + 0.4, 0.9, v.pal.accent, 0.95);
        let mut end = right - 2.0;
        if let Some(u) = &m.link {
            end -= 50.0;
            button(g, v, Rect::new(end, row.y + 2.0, 52.0, row.h - 4.0), "Join", true, Act::Join(u.clone()), hits);
            end -= 8.0;
        }
        let lw = g.text_width(&m.left, Font::Small) + 4.0;
        g.text(&m.title, Font::Pill, Rect::new(x + 30.0, row.y, end - lw - x - 38.0, row.h), v.pal.fg, 0.95, Align::Left);
        g.text(&m.left, Font::Small, Rect::new(end - lw, row.y, lw, row.h), v.pal.fg, 0.7, Align::Right);
        y += SENSOR_H;
    }

    for d in v.st.downloads.active(v.now).into_iter().take(3) {
        let row = Rect::new(x - 8.0, y - 2.0, w + 16.0, SENSOR_H - 4.0);
        g.fill(row, 11.0, v.pal.fg, if hot(v, row) { 0.13 } else { 0.06 });
        falling(g, v, x + 10.0, row.centre().1);
        let s = format!("{} · {}/s", bytes(d.got as f64), bytes(d.speed as f64));
        let sw = g.text_width(&s, Font::Small) + 4.0;
        g.text(d.title(), Font::Pill, Rect::new(x + 30.0, row.y, w - 40.0 - sw, row.h), v.pal.fg, 0.95, Align::Left);
        g.text(&s, Font::Small, Rect::new(right - sw - 2.0, row.y, sw, row.h), v.pal.fg, 0.6, Align::Right);
        hits.push(Hit { r: row, act: Act::Reveal(String::new()), swipe: None });
        y += SENSOR_H;
    }

    // Side by side where both are there.
    let (files, clips) = (!v.st.shelf.is_empty(), v.st.clips.list.len());
    if files || clips > 0 {
        let both = files && clips > 0;
        let row = Rect::new(x - 8.0, y - 2.0, if both { (w + 10.0) / 2.0 } else { w + 16.0 }, SENSOR_H - 4.0);
        let mut one = |g: &mut Gfx, row: Rect, name: &str, about: &str, page: Page| {
            g.fill(row, 11.0, v.pal.fg, if hot(v, row) { 0.13 } else { 0.06 });
            let (x, right) = (row.x + 8.0, row.x + row.w - 8.0);
            let sign = if page == Page::Shelf { tray } else { clip_sign };
            sign(g, x + 10.0, row.centre().1, 1.0, v.pal.accent, 0.95);
            g.text(name, Font::Pill, Rect::new(x + 30.0, row.y, 100.0, row.h), v.pal.fg, 0.95, Align::Left);
            g.text(about, Font::Small, Rect::new(right - 92.0, row.y, 90.0, row.h), v.pal.fg, 0.6, Align::Right);
            hits.push(Hit { r: row, act: Act::Page(page), swipe: None });
        };
        if files {
            one(g, row, "Shelf", &count(&v.st.shelf), Page::Shelf);
        }
        if clips > 0 {
            one(g, if both { Rect { x: row.x + row.w + 6.0, ..row } } else { row }, "Clipboard", &clips.to_string(), Page::Clips);
        }
        y += SENSOR_H;
    }

    if let Some(md) = &v.st.media {
        let art = Rect::new(x, y + 2.0, 56.0, 56.0);
        match &md.art {
            Some(i) => g.image(i, art, 13.0),
            None => note(g, art, v.pal.accent),
        }
        let b = Rect::new(right - 28.0, y + 14.0, 30.0, 30.0);
        let (c, on) = (b.centre(), matches!(v.st.words.found, Found::Timed(_) | Found::Plain(_)));
        g.dot(c.0, c.1, 14.0, v.pal.fg, if hot(v, b) { 0.2 } else { 0.08 });
        lyrics_sign(g, c.0, c.1, 0.95, if on { v.pal.accent } else { v.pal.fg }, 0.9);
        hits.push(Hit { r: b, act: Act::Page(Page::Lyrics), swipe: None });
        let tw = w - 68.0 - 38.0;
        g.text(if md.title.is_empty() { "Playing" } else { &md.title }, Font::Title, Rect::new(x + 68.0, y + 10.0, tw, 20.0), v.pal.fg, 1.0, Align::Left);
        g.text(&md.artist, Font::Body, Rect::new(x + 68.0, y + 30.0, tw, 18.0), v.pal.fg, 0.62, Align::Left);
        if md.duration > 1.0 {
            progress(g, v, md, (x, right), y + 78.0, hits);
        }
        let cy = y + 118.0;
        let mid = r.x + r.w / 2.0;
        for (i, (act, on)) in [(Act::Prev, md.can_prev), (Act::PlayPause, true), (Act::Next, md.can_next)].into_iter().enumerate() {
            let cx = mid + (i as f32 - 1.0) * 62.0;
            let size = if i == 1 { 21.0 } else { 17.0 };
            let b = Rect::new(cx - size, cy - size, 2.0 * size, 2.0 * size);
            let a = if on { 0.95 } else { 0.25 };
            let over = on && hot(v, b);
            if i == 1 || over {
                g.dot(cx, cy, size, v.pal.fg, if over { 0.22 } else { 0.13 });
            }
            match i {
                1 if md.playing => {
                    g.fill(Rect::new(cx - 6.6, cy - 8.0, 4.8, 16.0), 1.6, v.pal.fg, a);
                    g.fill(Rect::new(cx + 1.8, cy - 8.0, 4.8, 16.0), 1.6, v.pal.fg, a);
                }
                1 => g.poly(&[(cx - 4.5, cy - 7.5), (cx + 7.5, cy), (cx - 4.5, cy + 7.5)], v.pal.fg, a),
                _ => {
                    let s = if i == 0 { -1.0 } else { 1.0 };
                    g.poly(&[(cx - 5.0 * s, cy - 6.0), (cx + 3.5 * s, cy), (cx - 5.0 * s, cy + 6.0)], v.pal.fg, a);
                    g.line(&[(cx + 7.0 * s, cy - 6.0), (cx + 7.0 * s, cy + 6.0)], 2.2, v.pal.fg, a);
                }
            }
            if on {
                hits.push(Hit { r: b, act, swipe: None });
            }
        }
        y += MEDIA_H;
    }

    stage(g, v, 1);
    if let Some(l) = v.st.audio.out {
        slider(g, v, Channel::Out, l, Rect::new(x, y, w - 42.0, 32.0), hits);
        // Where the sound goes: opens the Sound page.
        let b = Rect::new(right - 32.0, y, 32.0, 32.0);
        let c = b.centre();
        g.dot(c.0, c.1, 15.0, v.pal.fg, if hot(v, b) { 0.22 } else { 0.11 });
        output_icon(g, v, v.st.audio.output().map_or(Class::Headset, |e| e.kind), c.0, c.1);
        hits.push(Hit { r: b, act: Act::Page(Page::Sound), swipe: None });
        y += 42.0;
    }
    if !v.st.screens.list.is_empty() {
        screens::row(g, v, Rect::new(x, y, w, 32.0), hits);
        y += 42.0;
    }

    stage(g, v, 2);
    let n = v.st.devices.present().count();
    if n > 0 {
        let shown = n.min(MAX_CHIPS);
        let cw = w / shown as f32;
        for (i, d) in v.st.devices.present().take(shown).enumerate() {
            let cx = x + cw * i as f32;
            let text = Rect::new(cx + 44.0, y + 6.0, cw - 48.0, 17.0);
            if d.controls() {
                // Its settings can be changed: opens its page.
                let b = Rect::new(cx - 5.0, y - 3.0, cw - 1.0, 54.0);
                g.fill(b, 15.0, v.pal.fg, if hot(v, b) { 0.15 } else { 0.07 });
                hits.push(Hit { r: b, act: Act::Headset(d.id.clone()), swipe: None });
                let (ax, ay) = (b.x + b.w - 11.0, if shown <= 3 { y + 32.0 } else { y + 24.0 });
                g.path(&[(ax - 2.0, ay - 4.0), (ax + 2.0, ay), (ax - 2.0, ay + 4.0)], 1.6, v.pal.fg, 0.6);
            }
            device_ring(g, v, d, cx + 20.0, y + 24.0, 17.0, g.fade);
            if !d.controls() {
                hits.push(Hit { r: Rect::new(cx - 5.0, y - 3.0, cw - 1.0, 54.0), act: Act::Page(Page::Devices), swipe: None });
            }
            // Four devices leave no room for a name beside the ring.
            if shown <= 3 {
                g.text(&d.name, Font::Small, text, v.pal.fg, 0.8, Align::Left);
            }
            let s = match d.battery {
                Some(b) => format!("{b}%"),
                None if shown <= 3 => "Connected".into(),
                None => "–".into(),
            };
            let t = if shown <= 3 { Rect { y: y + 23.0, h: 18.0, ..text } } else { Rect::new(cx + 44.0, y, cw - 44.0, 48.0) };
            let a = if d.link == Link::On { 0.95 } else { 0.5 };
            if d.battery.is_some() {
                g.text(&s, Font::Title, t, level_colour(v, d), a, Align::Left);
            } else {
                g.text(&s, Font::Small, t, v.pal.fg, 0.5, Align::Left);
            }
        }
        y += DEVICES_H;
    }

    stage(g, v, 3);
    let cy = y + 16.0;
    match v.st.timer_end {
        Some(end) => {
            let t = ((end - v.now) / v.st.timer_len.max(1.0)) as f32;
            g.ring(x + 10.0, cy, 8.0, 1.0, 2.4, v.pal.fg, 0.16);
            g.ring(x + 10.0, cy, 8.0, t, 2.4, v.pal.accent, 1.0);
            g.text(&hms((end - v.now).ceil()), Font::Title, Rect::new(x + 30.0, y, 120.0, 32.0), v.pal.fg, 1.0, Align::Left);
            button(g, v, Rect::new(right - 76.0, y + 2.0, 76.0, 28.0), "Cancel", false, Act::CancelTimer, hits);
        }
        None => {
            g.text("Timer", Font::Title, Rect::new(x, y, 80.0, 32.0), v.pal.fg, 0.9, Align::Left);
            for (i, t) in TIMERS.iter().enumerate() {
                let b = Rect::new(right - 62.0 * (TIMERS.len() - i) as f32 + 4.0, y + 2.0, 58.0, 28.0);
                button(g, v, b, &format!("{t} min"), false, Act::Timer(*t), hits);
            }
        }
    }
    y += 44.0;

    stage(g, v, 4);
    g.text("Notifications", Font::Title, Rect::new(x, y, 150.0, 22.0), v.pal.fg, 0.9, Align::Left);
    // Holds pop-ups back, or lets them come again.
    let b = Rect::new(x + g.text_width("Notifications", Font::Title) + 10.0, y - 1.0, 24.0, 24.0);
    let c = b.centre();
    g.dot(c.0, c.1, 12.0, if v.st.quiet { v.pal.accent } else { v.pal.fg }, if hot(v, b) { 0.28 } else if v.st.quiet { 0.2 } else { 0.09 });
    moon(g, c.0, c.1, 5.5, if v.st.quiet { v.pal.accent } else { v.pal.fg }, if v.st.quiet { 1.0 } else { 0.75 });
    hits.push(Hit { r: b, act: Act::Quiet, swipe: None });
    if !v.rows.is_empty() {
        let b = Rect::new(right - 60.0, y, 60.0, 22.0);
        g.text("Clear all", Font::Small, b, if hot(v, b) { v.pal.fg } else { v.pal.accent }, 1.0, Align::Right);
        hits.push(Hit { r: b, act: Act::ClearAll, swipe: None });
    }
    y += 28.0;
    if v.st.access_denied {
        g.text_lines("Windows is blocking access to notifications.", Font::Body, Rect::new(x, y + 8.0, w - 110.0, 34.0), v.pal.fg, 0.7, Align::Left, true);
        button(g, v, Rect::new(right - 96.0, y + 4.0, 96.0, 30.0), "Fix this", true, Act::FixAccess, hits);
        return;
    }
    if v.rows.is_empty() {
        g.text("You're all caught up", Font::Body, Rect::new(x, y, w, 36.0), v.pal.fg, 0.5, Align::Left);
        return;
    }
    let port = Rect::new(r.x, y, r.w, list_height(v.rows.len()));
    let fade = g.fade;
    g.clip_rect(port, |g| {
        for (i, row) in v.rows.iter().enumerate() {
            let ry = y + i as f32 * ROW - v.scroll;
            if ry + ROW < port.y || ry > port.y + port.h {
                continue;
            }
            let Some(n) = v.st.notice(row.id) else { continue };
            let dx = swiped(v, row.id);
            g.fade = fade * (1.0 - dx.abs() / 330.0).clamp(0.0, 1.0);
            let b = Rect::new(r.x + 9.0 + dx, ry + 1.0, r.w - 18.0, ROW - 2.0);
            // Only the part inside the list can be clicked.
            let top = b.y.max(port.y);
            let seen = Rect::new(b.x, top, b.w, (b.y + b.h).min(port.y + port.h) - top);
            let over = hot(v, seen);
            if over {
                g.fill(b, 17.0, v.pal.fg, 0.08);
            }
            hits.push(Hit { r: seen, act: Act::Open(row.id), swipe: Some(row.all.clone()) });
            icon(g, n, Rect::new(b.x + 9.0, ry + 11.0, 36.0, 36.0), v.pal.accent);
            let tx = b.x + 56.0;
            let end = b.x + b.w - 10.0;
            let meta = format!("{} · {}", app_name(n), age(v.unix - n.raw.time));
            let mw = g.text_width(&meta, Font::Small).min(130.0);
            g.text(headline(n), Font::Title, Rect::new(tx, ry + if n.raw.body.trim().is_empty() { 20.0 } else { 11.0 }, end - tx - mw - 10.0, 18.0), v.pal.fg, 0.96, Align::Left);
            if over {
                let c = Rect::new(end - 24.0, ry + 6.0, 26.0, 26.0);
                cross(g, v, c);
                hits.push(Hit { r: c, act: Act::Dismiss(row.all.clone()), swipe: None });
            } else {
                g.text(&meta, Font::Small, Rect::new(end - mw, ry + 12.0, mw, 16.0), v.pal.fg, 0.5, Align::Right);
            }
            let mut bw = end - tx;
            if let Some(code) = &n.code {
                let c = Rect::new(end - 92.0, ry + 30.0, 92.0, 21.0);
                button(g, v, c, &format!("Copy {code}"), true, Act::Copy(code.clone()), hits);
                bw -= 100.0;
            } else if row.more > 0 {
                let s = format!("+{} more", row.more);
                let sw = g.text_width(&s, Font::Small) + 16.0;
                let c = Rect::new(end - sw, ry + 31.0, sw, 19.0);
                g.fill(c, 9.5, v.pal.accent, if hot(v, c) { 0.34 } else { 0.18 });
                g.text(&s, Font::Small, c, v.pal.accent, 1.0, Align::Centre);
                hits.push(Hit { r: c, act: Act::Group(n.raw.app_id.clone()), swipe: None });
                bw -= sw + 8.0;
            }
            g.text(&n.raw.body, Font::Body, Rect::new(tx, ry + 30.0, bw, 18.0), v.pal.fg, 0.62, Align::Left);
        }
    });
    g.fade = fade;
    if v.rows.len() as f32 > MAX_ROWS {
        let full = v.rows.len() as f32 * ROW;
        let h = port.h * port.h / full;
        g.fill(Rect::new(r.x + r.w - 6.0, port.y + v.scroll / full * port.h, 2.5, h), 1.2, v.pal.fg, 0.28);
    }
}

fn progress(g: &mut Gfx, v: &View, md: &Media, (x, right): (f32, f32), by: f32, hits: &mut Vec<Hit>) {
    let p = md.now_at(v.now);
    let bar = Rect::new(x + 42.0, by - 2.5, right - x - 84.0, 5.0);
    let grab = Rect::new(bar.x, by - 10.0, bar.w, 20.0);
    let h = md.can_seek && hot(v, grab);
    let bar = if h { Rect::new(bar.x, by - 3.5, bar.w, 7.0) } else { bar };
    let t = (p / md.duration) as f32;
    g.fill(bar, 4.0, v.pal.fg, 0.16);
    let played = Rect { w: (bar.w * t).max(bar.h), ..bar };
    if v.cfg.glow {
        let power = if h { 1.0 } else if md.playing { 0.85 } else { 0.4 };
        // White cannot shine on white, so the head keeps the colour there.
        let two = v.pal.second != v.pal.accent;
        let head = if two { v.pal.second } else { Rgb(1.0, 1.0, 1.0).mix(v.pal.accent, v.pal.tone) };
        g.comet(played, v.pal.accent, v.pal.second, head, power);
    } else {
        g.sweep(played, 4.0, v.pal.accent, v.pal.second, 1.0);
    }
    if h {
        g.dot(bar.x + bar.w * t, by, 5.5, v.pal.fg, 1.0);
    }
    g.text(&hms(p), Font::Small, Rect::new(x, by - 9.0, 38.0, 18.0), v.pal.fg, 0.6, Align::Left);
    g.text(&hms(md.duration), Font::Small, Rect::new(right - 38.0, by - 9.0, 38.0, 18.0), v.pal.fg, 0.6, Align::Right);
    if md.can_seek {
        hits.push(Hit { r: grab, act: Act::Seek(bar.x, bar.w), swipe: None });
    }
}

/// Mute button, bar and percentage inside `r`.
fn slider(g: &mut Gfx, v: &View, ch: Channel, l: Level, r: Rect, hits: &mut Vec<Hit>) {
    // Eased, but only for the picture.
    let l = if ch == Channel::Out { Level { at: v.vol.clamp(0.0, 1.0), ..l } } else { l };
    let cy = r.y + r.h / 2.0;
    let b = Rect::new(r.x - 4.0, cy - 14.0, 28.0, 28.0);
    if hot(v, b) {
        g.dot(b.x + 14.0, cy, 14.0, v.pal.fg, 0.14);
    }
    let at = if l.muted { 0.0 } else { l.at };
    if ch == Channel::Mic { microphone(g, v, b.x + 14.0, cy, l.muted) } else { speaker(g, v, b.x + 12.0, cy, at) }
    hits.push(Hit { r: b, act: Act::Mute(ch), swipe: None });
    let bar = Rect::new(r.x + 34.0, cy - 2.5, r.w - 76.0, 5.0);
    let grab = Rect::new(bar.x - 6.0, cy - 12.0, bar.w + 12.0, 24.0);
    let bar = if hot(v, grab) { Rect::new(bar.x, cy - 3.5, bar.w, 7.0) } else { bar };
    g.fill(bar, 4.0, v.pal.fg, 0.16);
    if l.at > 0.0 {
        g.sweep(Rect { w: (bar.w * l.at).max(bar.h), ..bar }, 4.0, v.pal.accent, v.pal.second, if l.muted { 0.3 } else { 1.0 });
    }
    g.dot(bar.x + bar.w * l.at, cy, 6.0, v.pal.fg, if l.muted { 0.5 } else { 1.0 });
    let s = if l.muted { "Mute".to_string() } else { format!("{}%", (l.at * 100.0).round()) };
    g.text(&s, Font::Small, Rect::new(r.x + r.w - 36.0, r.y, 36.0, r.h), v.pal.fg, 0.7, Align::Right);
    hits.push(Hit { r: grab, act: Act::Slide(ch, bar.x, bar.w), swipe: None });
}

/// Parts of the open panel arrive one after another, from the top.
pub fn stage(g: &mut Gfx, v: &View, i: usize) {
    let late = i as f32 * 0.11;
    let t = ((v.content - late) / (1.0 - late)).clamp(0.0, 1.0);
    g.fade = t;
    if v.side == 0.0 {
        g.shift(0.0, -(1.0 - t) * (7.0 + 5.0 * i as f32));
    }
}

fn output_icon(g: &mut Gfx, v: &View, kind: Class, x: f32, y: f32) {
    match kind {
        Class::Speaker | Class::Other => speaker(g, v, x - 1.0, y, 1.0),
        k => device_icon(g, k, x, y, 0.7, v.pal.fg, 0.92),
    }
}

/// The volume card: one large slider, and a choice of outputs under it.
fn volume(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let (r, a) = (v.r, &v.st.audio);
    let Some(l) = a.out else { return };
    hits.push(Hit { r, act: Act::Nothing, swipe: None });
    let buttons = if a.mic.is_some() { 2 } else { 1 };
    let bar = Rect::new(r.x + 12.0, r.y + 12.0, r.w - 24.0 - 48.0 * buttons as f32, 42.0);
    let cy = bar.y + bar.h / 2.0;
    let over = hot(v, bar);
    g.fill(bar, 21.0, v.pal.fg, if over { 0.18 } else { 0.13 });
    let full = if l.muted { 0.25 } else { 1.0 };
    let w = bar.w * v.vol.clamp(0.0, 1.0);
    g.clip_rect(Rect { w, ..bar }, |g| g.sweep(bar, 21.0, v.pal.accent, v.pal.second, 0.92 * full));
    // How loud it is right now, inside how loud it may be.
    if !l.muted && v.beat > 0.01 {
        g.clip_rect(Rect { w: w * v.beat.min(1.0).powf(0.6), ..bar }, |g| g.fill(bar, 21.0, v.pal.on_accent(), 0.13));
    }
    let on = |x: f32| if x < bar.x + w && !l.muted { v.pal.on_accent() } else { v.pal.fg };
    speaker_in(g, on(bar.x + 22.0), bar.x + 21.0, cy, if l.muted { 0.0 } else { l.at });
    let s = if l.muted { "Mute".to_string() } else { format!("{}%", (v.vol * 100.0).round()) };
    let tx = bar.x + bar.w - 58.0;
    g.text(&s, Font::Title, Rect::new(tx, bar.y, 44.0, bar.h), on(tx + 30.0), 0.95, Align::Right);
    hits.push(Hit { r: bar, act: Act::Slide(Channel::Out, bar.x, bar.w), swipe: None });
    hits.push(Hit { r: Rect { w: 38.0, ..bar }, act: Act::Mute(Channel::Out), swipe: None });

    let mut round = |g: &mut Gfx, i: usize, act: Act| {
        let b = Rect::new(bar.x + bar.w + 7.0 + 48.0 * i as f32, bar.y, 42.0, 42.0);
        g.dot(b.centre().0, b.centre().1, 21.0, v.pal.fg, if hot(v, b) { 0.22 } else { 0.13 });
        hits.push(Hit { r: b, act, swipe: None });
        b.centre()
    };
    if let Some(m) = a.mic {
        let c = round(g, 0, Act::Mute(Channel::Mic));
        microphone(g, v, c.0, c.1, m.muted);
    }
    // The rest of the controls: apps, microphones and every output.
    let c = round(g, buttons - 1, Act::Show(Page::Sound));
    for (i, x) in [-3.0, 3.5, -0.5].into_iter().enumerate() {
        let y = c.1 + (i as f32 - 1.0) * 6.0;
        g.line(&[(c.0 - 8.0, y), (c.0 + 8.0, y)], 1.6, v.pal.fg, 0.55);
        g.dot(c.0 + x, y, 2.5, v.pal.fg, 1.0);
    }
    let few = a.few_outputs(MAX_OUTPUTS);
    if few.len() > 1 {
        for (i, e) in few.into_iter().enumerate() {
            stage(g, v, i + 1);
            choice(g, v, e, Rect::new(r.x + 20.0, bar.y + bar.h + 7.0 + i as f32 * 34.0, r.w - 40.0, 34.0), false, hits);
        }
    }
}

/// Back arrow and title of a page.
pub fn heading(g: &mut Gfx, v: &View, title: &str, w: f32, hits: &mut Vec<Hit>) {
    let (r, x) = (v.r, v.r.x + PAD);
    let b = Rect::new(x - 6.0, r.y + 12.0, 28.0, 28.0);
    let (cx, cy) = b.centre();
    if hot(v, b) {
        g.dot(cx, cy, 14.0, v.pal.fg, 0.14);
    }
    g.path(&[(cx + 2.5, cy - 5.5), (cx - 3.0, cy), (cx + 2.5, cy + 5.5)], 2.0, v.pal.fg, 0.9);
    let back = match v.st.page {
        Page::Battery => Page::Devices,
        Page::Screen => Page::Screens,
        _ => Page::Home,
    };
    hits.push(Hit { r: Rect { w: 90.0, ..b }, act: Act::Page(back), swipe: None });
    g.text(title, Font::Clock, Rect::new(x + 28.0, r.y + 12.0, w, 28.0), v.pal.fg, 1.0, Align::Left);
}

/// Cuts what can be clicked to the part of a scrolling list that is in view.
pub fn in_view(mine: Vec<Hit>, port: Rect) -> impl Iterator<Item = Hit> {
    mine.into_iter().filter_map(move |mut h| {
        let top = h.r.y.max(port.y);
        h.r.h = (h.r.y + h.r.h).min(port.y + port.h) - top;
        h.r.y = top;
        (h.r.h > 4.0).then_some(h)
    })
}

/// How far down a list is, at its right edge.
pub fn scrollbar(g: &mut Gfx, v: &View, port: Rect, full: f32) {
    if full > port.h + 1.0 {
        let h = port.h * port.h / full;
        g.fill(Rect::new(v.r.x + v.r.w - 6.0, port.y + v.scroll / full * port.h, 2.5, h), 1.2, v.pal.fg, 0.28);
    }
}

fn headset_page(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    let Some((_, status)) = &v.st.headset else { return };
    let d = v.st.headset_device();
    heading(g, v, d.map_or("Headset", |d| &d.name), w - 28.0, hits);
    let (full, seen) = headset_height(v.st);
    let port = Rect::new(r.x, r.y + 50.0, r.w, seen);
    hits.push(Hit { r: port, act: Act::Nothing, swipe: None });
    g.clip_rect(port, |g| {
        let mut y = port.y - v.scroll;
        if let Some(d) = d {
            rings(g, v, d, Rect::new(x, y, w, RINGS_H));
        }
        y += RINGS_H;
        if let Some(s) = headset_note(v.st) {
            g.text_lines(s, Font::Body, Rect::new(x, y + 4.0, w, NOTE_H - 8.0), v.pal.fg, 0.65, Align::Left, true);
        } else if let Status::Ready(s) = status {
            for line in s.lines() {
                let row = Rect::new(x, y, w, line.height());
                y += row.h;
                if y <= port.y || row.y >= port.y + port.h {
                    continue;
                }
                let mut mine = Vec::new();
                setting(g, v, s, &line, row, &mut mine);
                hits.extend(in_view(mine, port));
            }
        }
    });
    scrollbar(g, v, port, full);
}

/// The level of each side and the case, or the one number there is.
fn rings(g: &mut Gfx, v: &View, d: &Device, r: Rect) {
    let mut parts: Vec<(&str, Class, headset::Power)> = d.parts.parts().into_iter().map(|(n, p)| (n, if n == "Case" { Class::Other } else { d.class }, p)).collect();
    if parts.is_empty() {
        let p = d.parts.whole.or(d.battery.and_then(|b| headset::Power::new(b, d.charging)));
        match p {
            Some(p) => parts.push(("Battery", d.class, p)),
            None => return,
        }
    }
    let cw = r.w / 3.0;
    let cy = r.y + 30.0;
    for (i, (name, class, p)) in parts.into_iter().enumerate() {
        let cx = r.x + cw * i as f32;
        let one = Device { class, battery: Some(p.level), charging: p.charging, ..d.clone() };
        if name == "Case" {
            // The ring as for the others, with a case in it.
            let c = if p.charging || p.level <= v.cfg.low_battery.max(10) { level_colour(v, &one) } else { v.pal.accent };
            g.ring(cx + 20.0, cy, 17.0, 1.0, 2.6, v.pal.fg, 0.14);
            g.ring(cx + 20.0, cy, 17.0, p.level as f32 / 100.0 * g.fade, 2.6, c, 1.0);
            g.frame_line(Rect::new(cx + 12.0, cy - 6.0, 16.0, 12.5), 4.5, 1.5, v.pal.fg, 0.95);
            g.line(&[(cx + 12.5, cy - 1.0), (cx + 27.5, cy - 1.0)], 1.5, v.pal.fg, 0.95);
        } else {
            device_ring(g, v, &one, cx + 20.0, cy, 17.0, g.fade);
        }
        g.text(name, Font::Small, Rect::new(cx + 44.0, cy - 18.0, cw - 46.0, 17.0), v.pal.fg, 0.65, Align::Left);
        g.text(&format!("{}%", p.level), Font::Title, Rect::new(cx + 44.0, cy - 1.0, 40.0, 18.0), level_colour(v, &one), 0.95, Align::Left);
        if p.charging {
            bolt(g, cx + 44.0 + g.text_width(&format!("{}%", p.level), Font::Title) + 7.0, cy + 8.0, level_colour(v, &one), 1.0);
        }
    }
}

/// One line of the headset page.
fn setting(g: &mut Gfx, v: &View, s: &State, line: &headset::Line, r: Rect, hits: &mut Vec<Hit>) {
    match line {
        headset::Line::Heading(t) => g.text(t.title(), Font::Small, Rect { y: r.y + 8.0, h: 18.0, ..r }, v.pal.accent, 0.95, Align::Left),
        headset::Line::Options(i, range) => {
            let c = &s.choices[*i];
            let n = c.across();
            let cw = (r.w - 6.0 * (n - 1) as f32) / n as f32;
            for (k, (id, name)) in c.options[range.clone()].iter().enumerate() {
                let b = Rect::new(r.x + (cw + 6.0) * k as f32, r.y + 1.0, cw, 32.0);
                button(g, v, b, name, c.now == Some(*id), Act::Wish(Set::Pick(c.topic, *id)), hits);
            }
        }
        headset::Line::Switch(i) => {
            let (k, on) = s.switches[*i];
            let b = Rect::new(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
            if hot(v, b) {
                g.fill(b, 12.0, v.pal.fg, 0.08);
            }
            g.text(k.title(), Font::Body, Rect { w: r.w - 60.0, ..r }, v.pal.fg, 0.9, Align::Left);
            switch(g, v, r.x + r.w - 40.0, r.y + r.h / 2.0, on);
            hits.push(Hit { r: b, act: Act::Wish(Set::Turn(k, !on)), swipe: None });
        }
    }
}

/// 40 wide, with its middle at `cy`.
pub fn switch(g: &Gfx, v: &View, x: f32, cy: f32, on: bool) {
    g.fill(Rect::new(x, cy - 11.0, 40.0, 22.0), 11.0, if on { v.pal.accent } else { v.pal.fg }, if on { 1.0 } else { 0.18 });
    g.dot(if on { x + 29.0 } else { x + 11.0 }, cy, 8.0, if on { v.pal.on_accent() } else { v.pal.fg }, if on { 1.0 } else { 0.8 });
}

fn sound(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, "Sound", 200.0, hits);

    let (full, seen) = sound_height(v.st, v.cfg);
    let port = Rect::new(r.x, r.y + 50.0, r.w, seen);
    let a = &v.st.audio;
    hits.push(Hit { r: port, act: Act::Nothing, swipe: None });
    g.clip_rect(port, |g| {
        let mut y = port.y - v.scroll;
        for line in a.lines(&v.cfg.profiles) {
            let row = Rect::new(x, y, w, line.height());
            y += row.h;
            // Lines only partly in view are drawn but cannot be pressed at a place that is cut off.
            if y <= port.y || row.y >= port.y + port.h {
                continue;
            }
            let mut mine = Vec::new();
            match &line {
                Line::Heading(s) => g.text(s, Font::Small, Rect { y: row.y + 8.0, h: 18.0, ..row }, v.pal.accent, 0.95, Align::Left),
                Line::Slider(ch) => {
                    let Some(l) = a.level(*ch) else { continue };
                    if let Channel::App(p) = ch {
                        let name = a.apps.iter().find(|s| s.pid == *p).map_or("", |s| &s.name);
                        g.text(name, Font::Body, Rect { w: 112.0, ..row }, v.pal.fg, 0.85, Align::Left);
                        slider(g, v, *ch, l, Rect { x: x + 122.0, w: w - 122.0, ..row }, &mut mine);
                    } else {
                        slider(g, v, *ch, l, row, &mut mine);
                    }
                }
                Line::Profile(i) => {
                    let p = &v.cfg.profiles[*i];
                    let (used, b) = (a.uses(p), Rect::new(row.x - 8.0, row.y + 1.0, row.w + 16.0, row.h - 2.0));
                    if used || hot(v, b) {
                        g.fill(b, 12.0, if used { v.pal.accent } else { v.pal.fg }, if used { 0.16 } else { 0.08 });
                    }
                    let (out, mic) = a.devices_of(p);
                    let there = out.is_some() || mic.is_some();
                    let kind = out.map_or(Class::Headset, |e| e.kind);
                    if p.out.is_some() { output_icon(g, v, kind, row.x + 10.0, row.centre().1) } else { microphone(g, v, row.x + 10.0, row.centre().1, false) }
                    g.text(&p.name, Font::Body, Rect { x: row.x + 34.0, w: 170.0, ..row }, v.pal.fg, if there { 0.95 } else { 0.4 }, Align::Left);
                    let s = if !there { "Not connected" } else { p.mic.as_ref().map_or("", |m| m.1.as_str()) };
                    g.text(s, Font::Small, Rect { x: row.x + 210.0, w: row.w - 210.0 - 28.0, ..row }, v.pal.fg, 0.5, Align::Right);
                    if used {
                        tick(g, v, row);
                    }
                    if there {
                        mine.push(Hit { r: b, act: Act::Profile(*i), swipe: None });
                    }
                }
                Line::Output(i) => choice(g, v, &a.outputs[*i], row, false, &mut mine),
                Line::Input(i) => choice(g, v, &a.inputs[*i], row, true, &mut mine),
            }
            hits.extend(in_view(mine, port));
        }
    });
    scrollbar(g, v, port, full);
}

/// One sound device. A tick marks the one in use.
fn choice(g: &mut Gfx, v: &View, e: &Endpoint, r: Rect, mic: bool, hits: &mut Vec<Hit>) {
    let b = Rect::new(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
    let cy = r.y + r.h / 2.0;
    if e.default || hot(v, b) {
        g.fill(b, 12.0, if e.default { v.pal.accent } else { v.pal.fg }, if e.default { 0.16 } else { 0.08 });
    }
    if mic { microphone(g, v, r.x + 10.0, cy, false) } else {
        let i = Rect::new(r.x - 4.0, r.y + 3.0, 28.0, r.h - 6.0);
        if hot(v, i) {
            g.fill(i, 9.0, v.pal.fg, 0.14);
        }
        output_icon(g, v, e.kind, r.x + 10.0, cy)
    }
    // The same headset is usually in the device list, with its level.
    let level = v.st.devices.present().find(|d| (d.class.worn() || d.class == Class::Speaker) && d.battery.is_some() && same_device(&e.name, &d.name));
    let mut tw = r.w - 34.0 - 28.0;
    if let Some(d) = level {
        g.text(&format!("{}%", d.battery.unwrap_or(0)), Font::Small, Rect::new(r.x + r.w - 68.0, r.y, 40.0, r.h), level_colour(v, d), 0.8, Align::Right);
        tw -= 44.0;
    }
    g.text(&e.name, Font::Body, Rect::new(r.x + 34.0, r.y, tw, r.h), v.pal.fg, if e.default { 1.0 } else { 0.8 }, Align::Left);
    if e.default {
        tick(g, v, r);
    } else {
        hits.push(Hit { r: b, act: Act::UseSound(e.id.clone()), swipe: None });
    }
    if !mic {
        hits.push(Hit { r: Rect::new(r.x - 8.0, r.y + 1.0, 34.0, r.h - 2.0), act: Act::Kind(e.id.clone()), swipe: None });
    }
}

/// Marks the one in use, at the right end of its line.
fn tick(g: &Gfx, v: &View, r: Rect) {
    let (t, cy) = (r.x + r.w - 10.0, r.centre().1);
    g.path(&[(t - 5.0, cy), (t - 1.0, cy + 4.0), (t + 6.0, cy - 5.0)], 2.0, v.pal.accent, 1.0);
}

/// A crescent of radius `r`.
pub fn moon(g: &Gfx, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
    pages::moon(g, x, y, r / 6.6, c, a);
}

/// A magnifying glass.
pub fn glass(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    let w = 1.7 * k.sqrt();
    g.ring(x - 1.2 * k, y - 1.2 * k, 5.0 * k, 1.0, w, c, a);
    g.line(&[(x + 2.6 * k, y + 2.6 * k), (x + 6.6 * k, y + 6.6 * k)], w * 1.15, c, a);
}

/// Lines of text and a note.
pub fn lyrics_sign(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    let w = 1.6 * k.sqrt();
    for (dy, l) in [(-5.0, 12.0), (0.0, 6.5), (5.0, 4.5)] {
        g.line(&[(x - 7.0 * k, y + dy * k), (x + (l - 7.0) * k, y + dy * k)], w, c, a * 0.8);
    }
    g.dot(x + 2.9 * k, y + 5.2 * k, 2.1 * k, c, a);
    g.path(&[(x + 4.9 * k, y + 5.2 * k), (x + 4.9 * k, y - 1.4 * k), (x + 7.6 * k, y + 0.4 * k)], w, c, a);
}

/// Two sheets, one over the other.
pub fn clip_sign(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    let w = 1.5 * k.sqrt();
    g.frame_line(Rect::new(x - 2.6 * k, y - 3.2 * k, 9.0 * k, 10.4 * k), 2.4 * k, w, c, a);
    g.path(&[(x - 4.8 * k, y + 3.4 * k), (x - 6.6 * k, y + 2.4 * k), (x - 6.6 * k, y - 5.4 * k), (x - 4.8 * k, y - 7.2 * k), (x + 1.4 * k, y - 7.2 * k), (x + 3.0 * k, y - 5.8 * k)], w, c, a * 0.75);
}

pub fn tray(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    g.path(&[(x - 7.5 * k, y + 1.0 * k), (x - 7.5 * k, y + 6.0 * k), (x + 7.5 * k, y + 6.0 * k), (x + 7.5 * k, y + 1.0 * k), (x + 3.2 * k, y + 1.0 * k), (x + 1.8 * k, y + 3.2 * k), (x - 1.8 * k, y + 3.2 * k), (x - 3.2 * k, y + 1.0 * k), (x - 7.5 * k, y + 1.0 * k)], 1.5 * k.sqrt(), c, a);
    g.path(&[(x - 4.6 * k, y - 1.8 * k), (x - 4.6 * k, y - 6.5 * k), (x + 4.6 * k, y - 6.5 * k), (x + 4.6 * k, y - 1.8 * k)], 1.5 * k.sqrt(), c, a * 0.75);
}

/// What a load on the closed island belongs to, about 14 units wide.
fn load_sign(g: &Gfx, l: Load, x: f32, y: f32, c: Rgb, a: f32) {
    match l {
        Load::Cpu => chip(g, x, y, 1.0, c, a),
        // A graphics card with its fan.
        Load::Gpu => {
            g.line(&[(x - 7.0, y - 5.5), (x - 7.0, y + 5.5)], 1.4, c, a);
            g.frame_line(Rect::new(x - 5.0, y - 4.5, 12.0, 7.5), 2.0, 1.4, c, a);
            g.dot(x + 1.0, y - 0.75, 1.9, c, a);
            g.line(&[(x - 2.5, y + 5.2), (x + 3.0, y + 5.2)], 1.4, c, a);
        }
        // A memory module with its contacts.
        Load::Memory => {
            g.frame_line(Rect::new(x - 7.0, y - 4.5, 14.0, 7.0), 1.6, 1.4, c, a);
            for i in [-4.5, -1.5, 1.5, 4.5] {
                g.line(&[(x + i, y + 3.2), (x + i, y + 5.4)], 1.3, c, a);
            }
            for i in [-3.0, 0.0, 3.0] {
                g.line(&[(x + i, y - 2.0), (x + i, y)], 1.4, c, a);
            }
        }
        Load::Net => {
            g.line(&[(x, y - 5.5), (x, y + 3.0)], 1.5, c, a);
            g.line(&[(x - 3.8, y - 0.8), (x, y + 3.0), (x + 3.8, y - 0.8)], 1.5, c, a);
            g.line(&[(x - 5.0, y + 5.8), (x + 5.0, y + 5.8)], 1.4, c, a);
        }
    }
}

/// A processor, about 14 units wide at `k` 1.
/// Two sliders, for the settings.
pub fn sliders(g: &Gfx, x: f32, y: f32, c: Rgb, a: f32) {
    for (y, k) in [(y - 3.6, 2.6), (y + 3.6, -2.6)] {
        for (from, to) in [(-7.0, k - 2.9), (k + 2.9, 7.0)] {
            g.line(&[(x + from, y), (x + to, y)], 1.6, c, a);
        }
        g.ring(x + k, y, 2.3, 1.0, 1.6, c, a);
    }
}

pub fn chip(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    g.frame_line(Rect::new(x - 4.5 * k, y - 4.5 * k, 9.0 * k, 9.0 * k), 2.2 * k, 1.4, c, a);
    for i in [-2.0, 2.0] {
        for s in [-1.0, 1.0] {
            g.line(&[(x + i * k, y + 4.8 * s * k), (x + i * k, y + 6.8 * s * k)], 1.3, c, a);
            g.line(&[(x + 4.8 * s * k, y + i * k), (x + 6.8 * s * k, y + i * k)], 1.3, c, a);
        }
    }
    g.dot(x, y, 1.5 * k, c, a);
}

fn camera(g: &Gfx, x: f32, cy: f32, c: Rgb) {
    g.fill(Rect::new(x - 9.0, cy - 5.5, 12.0, 11.0), 3.0, c, 1.0);
    g.poly(&[(x + 5.0, cy - 1.0), (x + 9.0, cy - 4.0), (x + 9.0, cy + 4.0), (x + 5.0, cy + 1.0)], c, 1.0);
}

pub fn microphone(g: &Gfx, v: &View, x: f32, cy: f32, muted: bool) {
    let a = if muted { 0.5 } else { 0.95 };
    g.fill(Rect::new(x - 2.8, cy - 8.0, 5.6, 10.0), 2.8, v.pal.fg, a);
    let arc: Vec<_> = (0..=8).map(|i| { let q = std::f32::consts::PI * i as f32 / 8.0; (x + 5.6 * q.cos(), cy - 0.5 + 5.2 * q.sin()) }).collect();
    g.path(&arc, 1.5, v.pal.fg, a);
    g.line(&[(x, cy + 5.0), (x, cy + 7.8)], 1.5, v.pal.fg, a);
    if muted {
        g.line(&[(x - 7.0, cy - 7.0), (x + 7.0, cy + 7.0)], 1.8, v.pal.fix(RED), 1.0);
    }
}

fn note(g: &mut Gfx, r: Rect, c: Rgb) {
    g.fill(r, r.w * 0.27, c, 0.22);
    let (x, y) = r.centre();
    let k = r.w / 56.0;
    g.dot(x - 6.0 * k, y + 9.0 * k, 5.0 * k, c, 1.0);
    g.line(&[(x - 2.0 * k, y + 9.0 * k), (x - 2.0 * k, y - 11.0 * k), (x + 9.0 * k, y - 7.0 * k)], 2.6 * k.max(0.6), c, 1.0);
}

fn battery(g: &mut Gfx, x: f32, cy: f32, p: u8, c: Rgb) {
    g.fill(Rect::new(x, cy - 5.5, 22.0, 11.0), 3.5, c, 0.3);
    g.fill(Rect::new(x, cy - 5.5, (22.0 * p as f32 / 100.0).max(4.0), 11.0), 3.5, c, 1.0);
    g.fill(Rect::new(x + 23.2, cy - 2.0, 2.0, 4.0), 1.0, c, 0.5);
}

fn speaker(g: &mut Gfx, v: &View, x: f32, cy: f32, level: f32) {
    speaker_in(g, v.pal.fg, x, cy, level)
}

pub fn speaker_in(g: &mut Gfx, c: Rgb, x: f32, cy: f32, level: f32) {
    g.poly(&[(x - 7.0, cy - 2.2), (x - 4.0, cy - 2.2), (x - 0.5, cy - 5.2), (x - 0.5, cy + 5.2), (x - 4.0, cy + 2.2), (x - 7.0, cy + 2.2)], c, 0.95);
    if level <= 0.0 {
        g.line(&[(x + 3.5, cy - 3.0), (x + 9.0, cy + 3.0)], 1.6, c, 0.95);
        g.line(&[(x + 3.5, cy + 3.0), (x + 9.0, cy - 3.0)], 1.6, c, 0.95);
        return;
    }
    for (i, need) in [(0, 0.0), (1, 0.5)] {
        let r = 3.6 + 3.4 * i as f32;
        let pts: Vec<_> = (-4..=4).map(|k| { let q = k as f32 * 0.2; (x + 1.0 + r * q.cos(), cy + r * q.sin()) }).collect();
        g.line(&pts, 1.6, c, if level > need { 0.95 } else { 0.25 });
    }
}
