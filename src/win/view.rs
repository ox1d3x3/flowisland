//! What each state of the island looks like, and where it can be clicked.
use super::gfx::{Align, Font, Gfx, Rect};
use crate::core::config::Config;
use crate::core::state::{Group, Hud, Island, Mode, Notice};
use crate::core::theme::{Palette, Rgb};
use windows::core::Result;

pub const CANVAS_W: f32 = 460.0;
pub const CANVAS_H: f32 = 600.0;
const PAD: f32 = 18.0;
const ROW: f32 = 58.0;
const MAX_ROWS: f32 = 4.0;
const WIDE: f32 = 404.0;
const GREEN: Rgb = Rgb(0.30, 0.85, 0.45);
const RED: Rgb = Rgb(1.0, 0.38, 0.36);
pub const TIMERS: [u32; 4] = [5, 15, 25, 45];

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Toggle,
    Menu,
    Open(u32),
    Dismiss(Vec<u32>),
    Copy(String),
    PlayPause,
    Next,
    Prev,
    /// Left edge and width of the bar, for turning x into a position.
    Seek(f32, f32),
    Timer(u32),
    CancelTimer,
    ClearAll,
    Group(String),
    FixAccess,
    OpenDnd,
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
    pub pal: Palette,
    pub content: f32,
    pub pointer: Option<(f32, f32)>,
    pub light: f32,
    pub swipe: Option<(u32, f32)>,
    pub scroll: f32,
    pub now: f64,
    pub unix: i64,
    pub clock: &'a str,
    pub date: &'a str,
    pub battery: Option<(u8, bool)>,
}

pub fn radius(r: &Rect) -> f32 {
    (r.h / 2.0).min(28.0)
}

pub fn list_height(n: usize) -> f32 {
    (n as f32).min(MAX_ROWS) * ROW
}

/// Target size for a mode.
pub fn measure(g: &Gfx, st: &Island, notch: bool, mode: Mode, rows: &[Row], clock: &str, now: f64) -> (f32, f32) {
    let (w, h) = match mode {
        Mode::Idle => (if st.notices.is_empty() { 34.0 } else { 58.0 } + g.text_width(clock, Font::Pill), 30.0),
        Mode::Activity if st.live_media(now) => (196.0, 34.0),
        Mode::Activity => (112.0, 34.0),
        Mode::Hud => (212.0, 34.0),
        Mode::Peek(id) => {
            let n = st.notice(id);
            let lines = n.map_or(0, |n| body_lines(g, n));
            (384.0, 66.0 + 17.0 * lines as f32)
        }
        Mode::Welcome => (WIDE, 158.0),
        Mode::Expanded => {
            let mut h = 52.0;
            if st.media.is_some() {
                h += 104.0;
            }
            h += 44.0 + 28.0;
            h += if st.access_denied { 52.0 } else if rows.is_empty() { 44.0 } else { list_height(rows.len()) };
            (WIDE, h + 14.0)
        }
    };
    if notch { (w.max(184.0), h) } else { (w, h) }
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

pub fn draw(g: &mut Gfx, v: &View) -> Result<Vec<Hit>> {
    let mut hits = Vec::new();
    let r = v.r;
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

    let shape = g.shape(r, radius(&r), v.cfg.notch)?;
    let big = ((r.h - 40.0) / 40.0).clamp(0.0, 1.0);
    if v.cfg.true_black {
        g.fill_shape(&shape, v.pal.bg, 1.0);
    } else {
        g.fade_down(&shape, r, v.pal.bg, &[(0.0, 1.0), (0.45, 0.96), (1.0, 0.96 - 0.22 * big)], None)?;
    }
    // A hairline keeps the white theme visible on white windows.
    g.fade_down(&shape, r, v.pal.fg, &[(0.0, 0.16 * v.pal.tone), (1.0, 0.22 * v.pal.tone)], Some(1.2))?;
    let live = !matches!(v.mode, Mode::Idle);
    // Light pooled along the lower edge, then light under the pointer.
    let c = v.pal.accent;
    let vivid = c.0.max(c.1).max(c.2) - c.0.min(c.1).min(c.2);
    let soft = 0.4 + 0.6 * (vivid * 2.0).min(1.0); // Grey light reads as fog, so use less.
    let pool = if live { (0.10 + 0.12 * big) * soft } else { 0.0 };
    g.glow(&shape, (r.x + r.w / 2.0, r.y + r.h), r.w * 0.62, 26.0 + 34.0 * big, v.pal.accent, pool)?;
    if let Some(p) = v.pointer {
        g.glow(&shape, p, 110.0, 90.0, v.pal.accent, 0.20 * v.light * soft)?;
    }
    let edge = if live { 0.55 } else { 0.10 } + 0.25 * v.light;
    g.fade_down(&shape, r, v.pal.accent, &[(0.35, 0.0), (1.0, edge)], Some(1.4))?;

    hits.push(Hit { r, act: Act::Toggle, swipe: None });
    g.clipped(&shape, |g| {
        g.fade = v.content.clamp(0.0, 1.0);
        let lift = (1.0 - g.fade) * 7.0;
        g.shift(0.0, -lift);
        match v.mode {
            Mode::Idle => idle(g, v),
            Mode::Activity => activity(g, v),
            Mode::Hud => hud(g, v),
            Mode::Peek(id) => peek(g, v, id, &mut hits),
            Mode::Welcome => welcome(g, v, &mut hits),
            Mode::Expanded => expanded(g, v, &mut hits),
        }
        g.fade = 1.0;
        g.shift(0.0, 0.0);
    });
    Ok(hits)
}

fn hot(v: &View, r: Rect) -> bool {
    v.pointer.is_some_and(|p| r.has(p))
}

fn idle(g: &mut Gfx, v: &View) {
    let r = v.r;
    if v.st.notices.is_empty() {
        g.text(v.clock, Font::Pill, r, v.pal.fg, 0.82, Align::Centre);
        return;
    }
    // Clock and count sit together in the middle, or at the ends of the notch.
    let n = v.st.notices.len();
    let tag = if n > 9 { "9+".to_string() } else { n.to_string() };
    let (cx, cy) = (r.x + r.w - 17.0, r.y + r.h / 2.0);
    g.text(v.clock, Font::Pill, Rect::new(r.x + 15.0, r.y, r.w - 44.0, r.h), v.pal.fg, 0.82, Align::Left);
    g.dot(cx, cy, 8.5, v.pal.accent, 0.22);
    g.text(&tag, Font::Small, Rect::new(cx - 12.0, r.y, 24.0, r.h), v.pal.accent, 1.0, Align::Centre);
}

fn bars(g: &mut Gfx, x: f32, cy: f32, v: &View, playing: bool) {
    for i in 0..4 {
        let t = v.now as f32 * (5.1 + i as f32 * 1.7) + i as f32 * 1.9;
        let h = if playing { 5.0 + 9.0 * (0.5 + 0.5 * t.sin() * (t * 0.37).cos()) } else { 3.0 };
        g.fill(Rect::new(x + i as f32 * 5.0, cy - h / 2.0, 3.0, h), 1.5, v.pal.accent, 1.0);
    }
}

fn activity(g: &mut Gfx, v: &View) {
    let (r, cy) = (v.r, v.r.y + v.r.h / 2.0);
    if v.st.live_media(v.now) {
        let Some(m) = &v.st.media else { return };
        let art = Rect::new(r.x + 6.0, cy - 11.0, 22.0, 22.0);
        match &m.art {
            Some(i) => g.image(i, art, 7.0),
            None => note(g, art, v.pal.accent),
        }
        g.text(&m.title, Font::Pill, Rect::new(r.x + 37.0, r.y, r.w - 76.0, r.h), v.pal.fg, 0.92, Align::Left);
        bars(g, r.x + r.w - 32.0, cy, v, m.playing);
    } else if let Some(end) = v.st.timer_end {
        let t = ((end - v.now) / v.st.timer_len.max(1.0)) as f32;
        g.ring(r.x + 19.0, cy, 8.0, 1.0, 2.4, v.pal.fg, 0.16);
        g.ring(r.x + 19.0, cy, 8.0, t, 2.4, v.pal.accent, 1.0);
        g.text(&hms((end - v.now).ceil()), Font::Pill, Rect::new(r.x + 34.0, r.y, r.w - 48.0, r.h), v.pal.fg, 0.95, Align::Right);
    }
}

fn hud(g: &mut Gfx, v: &View) {
    let (r, cy) = (v.r, v.r.y + v.r.h / 2.0);
    let label = |g: &mut Gfx, s: &str, c: Rgb| g.text(s, Font::Pill, Rect::new(r.x + 38.0, r.y, r.w - 76.0, r.h), c, 0.95, Align::Centre);
    match v.st.hud() {
        Some(Hud::Volume { level, muted }) => {
            speaker(g, v, r.x + 21.0, cy, if muted { 0.0 } else { level });
            let bar = Rect::new(r.x + 40.0, cy - 2.5, r.w - 88.0, 5.0);
            g.fill(bar, 2.5, v.pal.fg, 0.18);
            if !muted {
                g.fill(Rect { w: (bar.w * level).max(5.0), ..bar }, 2.5, v.pal.accent, 1.0);
            }
            let s = if muted { "Mute".to_string() } else { format!("{}", (level * 100.0).round()) };
            g.text(&s, Font::Small, Rect::new(r.x + r.w - 46.0, r.y, 32.0, r.h), v.pal.fg, 0.8, Align::Right);
        }
        Some(Hud::Power { percent, charging }) => {
            let c = if charging { v.pal.fix(GREEN) } else if percent <= 20 { v.pal.fix(RED) } else { v.pal.fg };
            battery(g, r.x + 14.0, cy, percent, c);
            label(g, if charging { "Charging" } else if percent <= 20 { "Battery low" } else { "On battery" }, v.pal.fg);
            g.text(&format!("{percent}%"), Font::Pill, Rect::new(r.x + r.w - 52.0, r.y, 38.0, r.h), c, 1.0, Align::Right);
        }
        Some(Hud::TimerDone) => {
            g.ring(r.x + 19.0, cy, 8.0, 1.0, 2.4, v.pal.accent, 1.0);
            label(g, "Time's up", v.pal.fg);
        }
        Some(Hud::Copied) => {
            let x = r.x + 19.0;
            g.line(&[(x - 5.0, cy), (x - 1.0, cy + 4.0), (x + 6.0, cy - 5.0)], 2.2, v.pal.fix(GREEN), 1.0);
            label(g, "Code copied", v.pal.fg);
        }
        None => {}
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

fn button(g: &mut Gfx, v: &View, r: Rect, s: &str, primary: bool, act: Act, hits: &mut Vec<Hit>) {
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
        "Turn on Do not disturb in Windows. Pop-ups stop, notifications still arrive here and stay in Notification Center.",
        Font::Body, Rect::new(x, r.y + 41.0, w, 54.0), v.pal.fg, 0.7, Align::Left, true,
    );
    let y = r.y + r.h - 46.0;
    button(g, v, Rect::new(x, y, 190.0, 32.0), "Open Windows settings", true, Act::OpenDnd, hits);
    button(g, v, Rect::new(x + 200.0, y, 84.0, 32.0), "Done", false, Act::WelcomeDone, hits);
}

fn expanded(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    let w = right - x;
    let mut y = r.y + 12.0;

    let cw = g.text_width(v.clock, Font::Clock);
    g.text(v.clock, Font::Clock, Rect::new(x, y, cw + 4.0, 28.0), v.pal.fg, 1.0, Align::Left);
    g.text(v.date, Font::Small, Rect::new(x + cw + 10.0, y + 3.0, 140.0, 24.0), v.pal.fg, 0.6, Align::Left);
    let m = Rect::new(right - 24.0, y + 1.0, 28.0, 28.0);
    if hot(v, m) {
        g.dot(m.centre().0, m.centre().1, 14.0, v.pal.fg, 0.14);
    }
    for i in -1..=1 {
        g.dot(m.centre().0 + i as f32 * 5.5, m.centre().1, 1.7, v.pal.fg, 0.85);
    }
    hits.push(Hit { r: m, act: Act::Menu, swipe: None });
    if let Some((p, ac)) = v.battery {
        battery(g, m.x - 36.0, m.centre().1, p, if ac { v.pal.fix(GREEN) } else if p <= 20 { v.pal.fix(RED) } else { v.pal.fg });
        g.text(&format!("{p}%"), Font::Small, Rect::new(m.x - 84.0, y + 1.0, 42.0, 28.0), v.pal.fg, 0.7, Align::Right);
    }
    y += 40.0;

    if let Some(md) = &v.st.media {
        let art = Rect::new(x, y + 2.0, 56.0, 56.0);
        match &md.art {
            Some(i) => g.image(i, art, 13.0),
            None => note(g, art, v.pal.accent),
        }
        let tw = w - 68.0 - 112.0;
        g.text(if md.title.is_empty() { "Playing" } else { &md.title }, Font::Title, Rect::new(x + 68.0, y + 10.0, tw, 20.0), v.pal.fg, 1.0, Align::Left);
        g.text(&md.artist, Font::Body, Rect::new(x + 68.0, y + 30.0, tw, 18.0), v.pal.fg, 0.62, Align::Left);
        let cy = y + 30.0;
        for (i, (act, on)) in [(Act::Prev, md.can_prev), (Act::PlayPause, true), (Act::Next, md.can_next)].into_iter().enumerate() {
            let b = Rect::new(right - 106.0 + i as f32 * 36.0, cy - 17.0, 34.0, 34.0);
            let (cx, a) = (b.centre().0, if on { 0.95 } else { 0.25 });
            if on && hot(v, b) {
                g.dot(cx, cy, 17.0, v.pal.fg, 0.14);
            }
            match i {
                1 if md.playing => {
                    g.fill(Rect::new(cx - 6.0, cy - 7.5, 4.4, 15.0), 1.6, v.pal.fg, a);
                    g.fill(Rect::new(cx + 1.6, cy - 7.5, 4.4, 15.0), 1.6, v.pal.fg, a);
                }
                1 => g.poly(&[(cx - 4.5, cy - 7.0), (cx + 7.0, cy), (cx - 4.5, cy + 7.0)], v.pal.fg, a),
                _ => {
                    let s = if i == 0 { -1.0 } else { 1.0 };
                    g.poly(&[(cx - 5.0 * s, cy - 5.0), (cx + 2.5 * s, cy), (cx - 5.0 * s, cy + 5.0)], v.pal.fg, a);
                    g.line(&[(cx + 5.8 * s, cy - 5.0), (cx + 5.8 * s, cy + 5.0)], 2.0, v.pal.fg, a);
                }
            }
            if on {
                hits.push(Hit { r: b, act, swipe: None });
            }
        }
        if md.duration > 1.0 {
            let p = md.now_at(v.now);
            let by = y + 78.0;
            let bar = Rect::new(x + 42.0, by - 2.0, w - 84.0, 4.0);
            let grab = Rect::new(bar.x, by - 9.0, bar.w, 18.0);
            let h = md.can_seek && hot(v, grab);
            let bar = if h { Rect::new(bar.x, by - 3.5, bar.w, 7.0) } else { bar };
            let t = (p / md.duration) as f32;
            g.fill(bar, 4.0, v.pal.fg, 0.16);
            g.fill(Rect { w: (bar.w * t).max(bar.h), ..bar }, 4.0, v.pal.accent, 1.0);
            if h {
                g.dot(bar.x + bar.w * t, by, 11.0, v.pal.accent, 0.28);
                g.dot(bar.x + bar.w * t, by, 5.5, v.pal.fg, 1.0);
            }
            g.text(&hms(p), Font::Small, Rect::new(x, by - 9.0, 38.0, 18.0), v.pal.fg, 0.6, Align::Left);
            g.text(&hms(md.duration), Font::Small, Rect::new(right - 38.0, by - 9.0, 38.0, 18.0), v.pal.fg, 0.6, Align::Right);
            if md.can_seek {
                hits.push(Hit { r: grab, act: Act::Seek(bar.x, bar.w), swipe: None });
            }
        }
        y += 104.0;
    }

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

    g.text("Notifications", Font::Title, Rect::new(x, y, 150.0, 22.0), v.pal.fg, 0.9, Align::Left);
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
    g.poly(&[(x - 7.0, cy - 2.2), (x - 4.0, cy - 2.2), (x - 0.5, cy - 5.2), (x - 0.5, cy + 5.2), (x - 4.0, cy + 2.2), (x - 7.0, cy + 2.2)], v.pal.fg, 0.95);
    if level <= 0.0 {
        g.line(&[(x + 3.5, cy - 3.0), (x + 9.0, cy + 3.0)], 1.6, v.pal.fg, 0.95);
        g.line(&[(x + 3.5, cy + 3.0), (x + 9.0, cy - 3.0)], 1.6, v.pal.fg, 0.95);
        return;
    }
    for (i, need) in [(0, 0.0), (1, 0.5)] {
        let r = 3.6 + 3.4 * i as f32;
        let pts: Vec<_> = (-4..=4).map(|k| { let q = k as f32 * 0.2; (x + 1.0 + r * q.cos(), cy + r * q.sin()) }).collect();
        g.line(&pts, 1.6, v.pal.fg, if level > need { 0.95 } else { 0.25 });
    }
}
