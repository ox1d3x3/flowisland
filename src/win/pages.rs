//! The calendar, weather and devices pages, and the weather's icons.
use super::gfx::{Align, Font, Gfx, Rect};
use super::view::{age, button, calendar_sign, chip, glass, microphone, sliders, clip_sign, lyrics_sign, device_ring, heading, hot, in_view, level_colour, scrollbar, tray, stage, switch, Act, Hit, View, PAD, SOUND_H};
use crate::core::calendar::{days_in, week, Date};
use crate::core::clips::{Kind, What};
use crate::core::device::{Device, Link};
use crate::core::search::{pane, spell, Hit as Match, Only, Todo};
use crate::core::lyrics::{Found, Show};
use crate::core::history::{span, Point, DAY};
use crate::core::state::{Island, Page};
use crate::core::stats::{bytes, part, since, Reading};
use crate::core::theme::Rgb;
use crate::core::weather::{degrees, hour, hour_there, sky, speed, words, Sky, SOURCE};

const SUN: Rgb = Rgb(1.0, 0.78, 0.25);
const CHARGE: Rgb = Rgb(0.30, 0.85, 0.45);
const ALARM: Rgb = Rgb(1.0, 0.33, 0.30);
const FOLDER: Rgb = Rgb(1.0, 0.80, 0.36);
const WATER: Rgb = Rgb(0.38, 0.70, 1.0);

const DAY_H: f32 = 32.0;
/// Lines under the calendar.
pub const ENTRIES: usize = 4;
const ENTRY_H: f32 = 32.0;
const FORECAST_H: f32 = 30.0;
const DEVICE_H: f32 = 52.0;
const CHART_H: f32 = 112.0;
const TILE_H: f32 = 96.0;
const FILE_H: f32 = 48.0;
const CLIP_H: f32 = 46.0;
/// Lyrics in view at once.
const WORDS_H: f32 = 330.0;
pub const HIT_H: f32 = 46.0;
/// Results in view. The half one tells that there are more.
pub const IN_VIEW: usize = 7;
pub const SEARCH_W: f32 = 600.0;
/// The bar in the middle of the screen.
pub const BAR_W: f32 = 700.0;
/// Its height with nothing typed.
const BAR_H: f32 = 64.0;
const BAR_TOP: f32 = 108.0;
const SEARCH_TOP: f32 = 96.0;
const SEARCH_FOOT: f32 = 40.0;

/// Height under a page's title.
pub fn height(st: &Island) -> f32 {
    match st.page {
        Page::Calendar => 26.0 + 38.0 + 24.0 + st.calendar.rows() as f32 * DAY_H + 10.0 + if st.calendars.is_empty() { 30.0 } else { 24.0 + st.calendar.list.len().max(1) as f32 * ENTRY_H },
        Page::Weather => match &st.weather {
            Some(w) => 86.0 + 86.0 + w.days.len().min(6) as f32 * FORECAST_H + 38.0,
            None => 112.0,
        },
        Page::Clips => clips_height(st).1 + if st.clips.list.is_empty() { 0.0 } else { 40.0 },
        Page::Lyrics => if st.words.lines() == 0 { 150.0 } else { WORDS_H + 30.0 },
        Page::Shelf => shelf_height(st).1 + if st.shelf.is_empty() { 0.0 } else { 40.0 },
        Page::Pc => 2.0 * (TILE_H + 8.0) + 48.0 + 26.0,
        Page::Battery => 64.0 + 44.0 + CHART_H + 26.0 + 20.0,
        _ => devices_height(st).1,
    }
}

/// Everything the devices page lists: this PC, what is connected and what was.
pub fn listed(st: &Island) -> Vec<&Device> {
    let mut v: Vec<&Device> = st.pc.iter().chain(st.devices.present()).collect();
    let away: Vec<&Device> = st.devices.list.iter().filter(|d| !v.iter().any(|o| o.id == d.id)).collect();
    v.extend(away);
    v
}

/// Full and visible height.
pub fn devices_height(st: &Island) -> (f32, f32) {
    let all = listed(st).len().max(1) as f32 * DEVICE_H;
    (all, all.min(SOUND_H))
}

/// Full and visible height of the files on the shelf.
pub fn shelf_height(st: &Island) -> (f32, f32) {
    let all = if st.shelf.is_empty() { 116.0 } else { st.shelf.len() as f32 * FILE_H };
    (all, all.min(6.5 * FILE_H))
}

/// Files kept at hand.
pub fn shelf(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, "Shelf", 180.0, hits);
    let (full, seen) = shelf_height(v.st);
    let port = Rect::new(r.x, r.y + 50.0, r.w, seen);
    hits.push(Hit { r: Rect { h: r.h - 50.0, ..port }, act: Act::Nothing, swipe: None });
    let list = &v.st.shelf;
    let hint = match (v.st.dragged, list.is_empty()) {
        (true, _) => "Let go to keep it here",
        (_, true) => "",
        _ => "Drag out, or click to open",
    };
    g.text(hint, Font::Small, Rect::new(x + w - 200.0, r.y + 16.0, 200.0, 22.0), if v.st.dragged { v.pal.accent } else { v.pal.fg }, if v.st.dragged { 1.0 } else { 0.5 }, Align::Right);
    if v.st.dragged || list.is_empty() {
        let b = Rect::new(x - 4.0, port.y, w + 8.0, seen);
        g.fill(b, 18.0, if v.st.dragged { v.pal.accent } else { v.pal.fg }, if v.st.dragged { 0.14 } else { 0.05 });
        g.frame_line(b, 18.0, 1.5, if v.st.dragged { v.pal.accent } else { v.pal.fg }, if v.st.dragged { 0.9 } else { 0.12 });
    }
    if list.is_empty() {
        let c = port.centre();
        tray(g, c.0, c.1 - 18.0, 1.7, if v.st.dragged { v.pal.accent } else { v.pal.fg }, 0.8);
        let s = if v.cfg.shelf_on { "Drag files onto the island to keep them at hand" } else { "The shelf is switched off in the settings" };
        return g.text(s, Font::Body, Rect::new(x, c.1 + 12.0, w, 24.0), v.pal.fg, 0.65, Align::Centre);
    }
    g.clip_rect(port, |g| {
        for (i, f) in list.iter().enumerate() {
            let row = Rect::new(x - 8.0, port.y - v.scroll + i as f32 * FILE_H, w + 16.0, FILE_H);
            if row.y + row.h <= port.y || row.y >= port.y + port.h {
                continue;
            }
            let b = Rect::new(row.x, row.y + 1.0, row.w, row.h - 2.0);
            let cross = Rect::new(b.x + b.w - 38.0, b.y + 9.0, 28.0, 28.0);
            let over = hot(v, b) && v.pointer.is_some_and(|p| port.has(p));
            if over {
                g.fill(b, 14.0, v.pal.fg, 0.08);
            }
            let cy = row.centre().1;
            let a = if f.gone { 0.4 } else { 1.0 };
            match &f.icon {
                // Its own shape inside a square.
                Some(i) => {
                    let k = 32.0 / i.w.max(i.h) as f32;
                    let (iw, ih) = (i.w as f32 * k, i.h as f32 * k);
                    g.image(i, Rect::new(x + 16.0 - iw / 2.0, cy - ih / 2.0, iw, ih), 4.0);
                }
                None => tray(g, x + 16.0, cy, 1.2, v.pal.fg, 0.5),
            }
            let t = Rect::new(x + 44.0, cy - 17.0, w - 44.0 - 36.0, 18.0);
            g.text(f.name(), Font::Title, t, v.pal.fg, 0.95 * a, Align::Left);
            let s = match f.size {
                _ if f.gone => "Not there any more".into(),
                _ if f.folder => "Folder".into(),
                Some(n) => bytes(n as f64),
                None => String::new(),
            };
            g.text(&s, Font::Small, Rect { y: cy + 1.0, h: 16.0, ..t }, v.pal.fg, 0.55, Align::Left);
            let c = cross.centre();
            if hot(v, cross) {
                g.dot(c.0, c.1, 12.0, v.pal.fg, 0.14);
            }
            for s in [-1.0, 1.0] {
                g.line(&[(c.0 - 3.8, c.1 - 3.8 * s), (c.0 + 3.8, c.1 + 3.8 * s)], 1.6, v.pal.fg, if over { 0.8 } else { 0.35 });
            }
            hits.extend(in_view(vec![Hit { r: b, act: Act::File(f.path.clone()), swipe: None }, Hit { r: cross, act: Act::Unshelve(f.path.clone()), swipe: None }], port));
        }
    });
    scrollbar(g, v, port, full);
    let y = port.y + port.h + 8.0;
    let all = Rect::new(x, y, 170.0, 28.0);
    g.fill(all, 14.0, v.pal.fg, if hot(v, all) { 0.2 } else { 0.11 });
    g.text("Drag everything out", Font::Button, all, v.pal.fg, 0.95, Align::Centre);
    hits.push(Hit { r: all, act: Act::Files, swipe: None });
    let b = Rect::new(x + w - 60.0, y, 60.0, 28.0);
    g.text("Clear", Font::Small, b, if hot(v, b) { v.pal.fg } else { v.pal.accent }, 1.0, Align::Right);
    hits.push(Hit { r: b, act: Act::ClearShelf, swipe: None });
}

/// Full and visible height of what was copied.
pub fn clips_height(st: &Island) -> (f32, f32) {
    let all = if st.clips.list.is_empty() { 116.0 } else { st.clips.list.len() as f32 * CLIP_H };
    (all, all.min(SOUND_H))
}

/// What was copied, newest first. A click copies it again.
pub fn clips(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, "Clipboard", 180.0, hits);
    let (full, seen) = clips_height(v.st);
    let port = Rect::new(r.x, r.y + 50.0, r.w, seen);
    hits.push(Hit { r: Rect { h: r.h - 50.0, ..port }, act: Act::Nothing, swipe: None });
    let list = &v.st.clips.list;
    if list.is_empty() {
        g.fill(Rect::new(x - 4.0, port.y, w + 8.0, seen), 18.0, v.pal.fg, 0.05);
        let c = port.centre();
        clip_sign(g, c.0, c.1 - 18.0, 1.7, v.pal.fg, 0.8);
        let s = if v.cfg.clips { "What you copy from now on waits here" } else { "The clipboard list is switched off in the settings" };
        return g.text(s, Font::Body, Rect::new(x, c.1 + 12.0, w, 24.0), v.pal.fg, 0.65, Align::Centre);
    }
    g.text("Click to copy again", Font::Small, Rect::new(x + w - 200.0, r.y + 16.0, 200.0, 22.0), v.pal.fg, 0.5, Align::Right);
    g.clip_rect(port, |g| {
        for (i, c) in list.iter().enumerate() {
            let b = Rect::new(x - 8.0, port.y - v.scroll + i as f32 * CLIP_H + 1.0, w + 16.0, CLIP_H - 2.0);
            if b.y + b.h <= port.y || b.y >= port.y + port.h {
                continue;
            }
            let cross = Rect::new(b.x + b.w - 38.0, b.y + 8.0, 28.0, 28.0);
            let over = hot(v, b) && v.pointer.is_some_and(|p| port.has(p));
            if over {
                g.fill(b, 14.0, v.pal.fg, 0.08);
            }
            let (sx, cy) = (x + 17.0, b.centre().1);
            let sign = Rect::new(sx - 17.0, cy - 15.0, 34.0, 30.0);
            match &c.what {
                What::Picture { small, .. } => g.image(small, sign, 7.0),
                What::Text(_) => {
                    let (fg, k) = (v.pal.fg, c.what.kind());
                    if let Kind::Colour(r, gr, b) = k {
                        g.fill(sign, 7.0, Rgb(r as f32 / 255.0, gr as f32 / 255.0, b as f32 / 255.0), 1.0);
                        g.frame_line(sign, 7.0, 1.0, fg, 0.25);
                    } else {
                        g.fill(sign, 7.0, fg, 0.07);
                    }
                    match k {
                        // Two links of a chain.
                        Kind::Link => {
                            g.frame_line(Rect::new(sx - 8.0, cy - 3.2, 9.6, 6.4), 3.2, 1.5, v.pal.accent, 0.95);
                            g.frame_line(Rect::new(sx - 1.6, cy - 3.2, 9.6, 6.4), 3.2, 1.5, v.pal.accent, 0.95);
                        }
                        Kind::Mail => {
                            g.frame_line(Rect::new(sx - 7.5, cy - 5.5, 15.0, 11.0), 2.4, 1.5, v.pal.accent, 0.95);
                            g.line(&[(sx - 6.4, cy - 3.8), (sx, cy + 1.2), (sx + 6.4, cy - 3.8)], 1.4, v.pal.accent, 0.95);
                        }
                        Kind::Text => for (dy, l) in [(-4.5, 7.0), (0.0, 7.0), (4.5, 3.0)] {
                            g.line(&[(sx - 7.0, cy + dy), (sx + l, cy + dy)], 1.6, fg, 0.7);
                        },
                        _ => {}
                    }
                }
            }
            let t = Rect::new(x + 46.0, cy - 17.0, w - 46.0 - 34.0, 18.0);
            g.text(&c.what.line(), Font::Pill, t, v.pal.fg, 0.95, Align::Left);
            g.text(&format!("{} · {}", c.what.about(), age(v.unix - c.at)), Font::Small, Rect { y: cy + 1.0, h: 16.0, ..t }, v.pal.fg, 0.55, Align::Left);
            if over {
                let m = cross.centre();
                if hot(v, cross) {
                    g.dot(m.0, m.1, 12.0, v.pal.fg, 0.14);
                }
                for s in [-1.0, 1.0] {
                    g.line(&[(m.0 - 3.8, m.1 - 3.8 * s), (m.0 + 3.8, m.1 + 3.8 * s)], 1.6, v.pal.fg, 0.8);
                }
            }
            hits.extend(in_view(vec![Hit { r: b, act: Act::Clip(c.id), swipe: None }, Hit { r: cross, act: Act::DropClip(c.id), swipe: None }], port));
        }
    });
    scrollbar(g, v, port, full);
    let y = port.y + port.h + 8.0;
    g.text("Kept until FlowIsland closes", Font::Small, Rect::new(x, y, 220.0, 28.0), v.pal.fg, 0.5, Align::Left);
    let b = Rect::new(x + w - 60.0, y, 60.0, 28.0);
    g.text("Clear", Font::Small, b, if hot(v, b) { v.pal.fg } else { v.pal.accent }, 1.0, Align::Right);
    hits.push(Hit { r: b, act: Act::ClearClips, swipe: None });
}

/// Full and visible height of what was found.
pub fn found_height(st: &Island) -> (f32, f32) {
    let all = st.search.hits.len().max(1) as f32 * HIT_H;
    (all, all.min((IN_VIEW as f32 + 0.5) * HIT_H))
}

pub fn search_height(st: &Island) -> f32 {
    SEARCH_TOP + found_height(st).1 + SEARCH_FOOT
}

pub fn bar_height(st: &Island, folded: bool) -> f32 {
    if folded { BAR_H } else { BAR_TOP + found_height(st).1 + SEARCH_FOOT }
}

/// Its height with as many results as it can show.
pub fn bar_most() -> f32 {
    BAR_TOP + (IN_VIEW as f32 + 0.5) * HIT_H + SEARCH_FOOT
}

/// Something to type, and what was found for it. `bar` is the one in the middle of the screen, which
/// has more room, and shows only the field while it is folded.
pub fn search(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>, bar: bool) {
    let (r, s, fg) = (v.r, &v.st.search, v.pal.fg);
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    hits.push(Hit { r, act: Act::Nothing, swipe: None });
    let (font, space, head, chips) = if bar { (Font::Field, 6.4, BAR_TOP, BAR_H) } else { (Font::Clock, 5.6, SEARCH_TOP, 52.0) };
    let field = if bar {
        glass(g, x + 12.0, r.y + BAR_H / 2.0, 1.55, v.pal.accent, 1.0);
        Rect::new(x + 40.0, r.y + 12.0, w - 40.0, 40.0)
    } else {
        glass(g, x + 8.0, r.y + 27.0, 1.25, v.pal.accent, 1.0);
        Rect::new(x + 30.0, r.y + 10.0, w - 30.0, 34.0)
    };
    let my = field.centre().1;
    if s.text.is_empty() {
        g.text("Apps, files, windows, settings, sums…", font, Rect { x: field.x + 4.0, ..field }, fg, 0.32, Align::Left);
    }
    // Spaces at the end of a text have no width of their own.
    let wide = |t: &str| g.text_width(t.trim_end(), font) + (t.len() - t.trim_end().len()) as f32 * space;
    let (tw, cw) = (wide(&s.text), wide(&s.text.chars().take(s.caret).collect::<String>()));
    let ghost = s.rest();
    // The caret stays in view.
    let over = (cw + 24.0 - field.w).max(0.0);
    g.clip_rect(field, |g| {
        if s.marked {
            g.fill(Rect::new(field.x - over - 2.0, my - 13.0, tw + 4.0, 26.0), 5.0, v.pal.accent, 0.35);
        }
        g.text(&s.text, font, Rect { x: field.x - over, w: tw + 12.0, ..field }, fg, 1.0, Align::Left);
        if let Some(t) = &ghost {
            let lead = t.len() - t.trim_start().len();
            g.text(t.trim_start(), font, Rect { x: field.x - over + tw + 0.5 + lead as f32 * space, ..field }, fg, 0.3, Align::Left);
        }
        if !s.marked && (v.now - s.since).rem_euclid(1.0) < 0.55 {
            g.fill(Rect::new(field.x - over + cw + 0.5, my - if bar { 13.0 } else { 11.0 }, 2.0, if bar { 26.0 } else { 22.0 }), 1.0, v.pal.accent, 1.0);
        }
    });

    // How far it is unfolded. What is below the field comes in with that.
    let shown = if bar { ((r.h - BAR_H) / 70.0).clamp(0.0, 1.0) } else { 1.0 };
    let whole = g.fade;
    if shown < 1.0 && s.text.is_empty() {
        g.fade = whole * (1.0 - shown);
        let t = "Suggestions";
        let tw = g.text_width(t, Font::Small);
        let b = Rect::new(x + w - tw - 38.0, my - 13.0, tw + 42.0, 26.0);
        let a = if hot(v, b) { 1.0 } else { 0.5 };
        g.fill(Rect::new(b.x + 2.0, my - 10.0, 22.0, 20.0), 6.0, fg, if a == 1.0 { 0.16 } else { 0.09 });
        g.path(&[(b.x + 9.0, my - 2.0), (b.x + 13.0, my + 2.0), (b.x + 17.0, my - 2.0)], 1.6, fg, 0.75);
        g.text(t, Font::Small, Rect { x: b.x + 31.0, w: tw + 6.0, ..b }, fg, a, Align::Left);
        if shown < 0.5 {
            hits.push(Hit { r: b, act: Act::Unfold, swipe: None });
        }
    }
    if shown <= 0.02 {
        g.fade = whole;
        return;
    }
    g.fade = whole * shown;

    // One kind only.
    let mut cx = x - 2.0;
    for (o, name) in Only::ALL {
        let b = Rect::new(cx, r.y + chips, g.text_width(name, Font::Pill) + 22.0, 26.0);
        let (on, over) = (o == s.only, hot(v, b));
        g.fill(b, 13.0, if on { v.pal.accent } else { fg }, if on { 0.24 } else if over { 0.12 } else { 0.06 });
        g.text(name, Font::Pill, b, fg, if on { 1.0 } else { 0.66 }, Align::Centre);
        hits.push(Hit { r: b, act: Act::Only(o), swipe: None });
        cx += b.w + 6.0;
    }
    let (full, seen) = found_height(v.st);
    let y = r.y + head - 8.0;
    if s.slow(v.now) {
        // A small light that goes to and fro while files are looked for.
        let at = if v.still { 0.5 } else { 0.5 - 0.5 * (v.now as f32 * 3.0).cos() };
        g.fill(Rect::new(x + at * (w - 60.0), y - 2.5, 60.0, 2.0), 1.0, v.pal.accent, 0.8);
    } else {
        g.fill(Rect::new(x, y - 2.0, w, 1.0), 0.0, fg, 0.1);
    }

    let port = Rect::new(r.x, y + 2.0, r.w, seen);
    let mut mine = vec![];
    g.clip_rect(port, |g| {
        let row = |at: f32| Rect::new(x - 8.0, port.y - v.scroll + at * HIT_H + 1.0, w + 16.0, HIT_H - 2.0);
        if !s.hits.is_empty() {
            let b = row(v.pick.clamp(-0.1, s.hits.len() as f32 - 0.9));
            let grave = s.sure;
            g.fill(b, 13.0, if grave { ALARM } else { v.pal.accent }, 0.2);
            g.fill(Rect::new(b.x + 3.0, b.y + 13.0, 3.0, b.h - 26.0), 1.5, if grave { ALARM } else { v.pal.accent }, 1.0);
        }
        let fade = g.fade;
        for (i, h) in s.hits.iter().enumerate() {
            let (k, at) = if v.still { (1.0, i as f32) } else { s.ways.get(i).map_or((1.0, i as f32), |w| w.at(i, v.now)) };
            let b = row(at);
            if b.y + b.h < port.y || b.y > port.y + port.h {
                continue;
            }
            g.fade = fade * k;
            if i != s.at && hot(v, b) && v.pointer.is_some_and(|p| port.has(p)) {
                g.fill(b, 13.0, fg, 0.07);
            }
            found(g, v, h, Rect { x: b.x + (1.0 - k) * 10.0, ..b }, i == s.at);
            mine.push(Hit { r: row(i as f32), act: Act::Take(i), swipe: None });
        }
        g.fade = fade;
        if s.hits.is_empty() {
            let t = match (s.only, s.text.trim()) {
                (Only::All, "") => "Try an app, a file, 15% of 80, 10 km in miles or 10 min",
                (Only::Files, "") => "Type a part of a file's name, or a path such as C:\\",
                (Only::Web, "") => "Type what to look for on the web",
                (Only::Clips, "") => "Nothing copied yet",
                (_, "") => "Nothing here",
                (_, ">") => "Type a command, as in Windows' Run",
                (_, "?") => "Type what to look for on the web",
                _ if s.busy => "Looking…",
                _ => "Nothing by that name",
            };
            g.text(t, Font::Body, Rect::new(x, port.y, w, HIT_H), fg, 0.55, Align::Left);
        }
    });
    hits.extend(in_view(mine, port));
    scrollbar(g, v, port, full);

    // What can be done with the chosen one.
    let foot = Rect::new(x, r.y + r.h - 31.0, w, 20.0);
    let mut fx = x - 4.0;
    if let Some(h) = s.hits.get(s.at) {
        let mut all = vec![("Enter", if s.sure { "Yes, do it" } else { h.does() }, Act::Take(s.at))];
        all.extend(h.also().map(|a| ("Ctrl + Enter", a, Act::TakeAlso(s.at))));
        all.extend(h.copies().filter(|_| matches!(h, Match::File(_) | Match::Link(_))).map(|_| ("Ctrl + C", "Copy", Act::CopyHit)));
        for (key, what, act) in all {
            let (kw, tw) = (g.text_width(key, Font::Small) + 12.0, g.text_width(what, Font::Small));
            let b = Rect::new(fx, foot.y, kw + tw + 16.0, 20.0);
            let over = hot(v, b);
            g.fill(Rect::new(b.x + 2.0, b.y + 1.0, kw, 18.0), 5.0, fg, if over { 0.16 } else { 0.09 });
            g.text(key, Font::Small, Rect::new(b.x + 2.0, b.y + 1.0, kw, 18.0), fg, 0.75, Align::Centre);
            g.text(what, Font::Small, Rect::new(b.x + kw + 8.0, b.y, tw + 4.0, 20.0), fg, if over { 1.0 } else { 0.6 }, Align::Left);
            hits.push(Hit { r: b, act, swipe: None });
            fx += b.w + 6.0;
        }
    }
    let (t, c, a) = match v.cfg.keys.for_search() {
        Some(c) => (c.to_string(), fg, 0.42),
        None => ("Choose a shortcut".into(), v.pal.accent, 1.0),
    };
    let tw = g.text_width(&t, Font::Small) + 4.0;
    let b = Rect { x: x + w - tw, w: tw, ..foot };
    if b.x > fx {
        g.text(&t, Font::Small, b, if hot(v, b) { fg } else { c }, if hot(v, b) { 0.9 } else { a }, Align::Right);
        hits.push(Hit { r: b, act: Act::Keys, swipe: None });
    }
    g.fade = whole;
}

/// One thing that was found: its picture, its name and what it is.
fn found(g: &mut Gfx, v: &View, h: &Match, b: Rect, at: bool) {
    let (s, fg, c) = (&v.st.search, v.pal.fg, v.pal.accent);
    let (sx, cy) = (b.x + 27.0, b.centre().1);
    let pic = Rect::new(sx - 14.0, cy - 14.0, 28.0, 28.0);
    let letter = |g: &mut Gfx, name: &str| {
        g.fill(pic, 8.0, fg, 0.1);
        g.text(&name.chars().next().map_or(String::new(), |c| c.to_uppercase().to_string()), Font::Title, pic, fg, 0.7, Align::Centre);
    };
    let known = |id: &str| s.icons.get(id).and_then(|i| i.as_ref());
    // Its name, more about it, and what kind of thing it is.
    let (name, about, kind) = match h {
        Match::App(a) => {
            match known(&a.id) {
                Some(i) => g.image(i, pic, 5.0),
                None => letter(g, &a.name),
            }
            (a.name.clone(), String::new(), "App")
        }
        Match::File(f) => {
            let (name, dir) = f.parts();
            match known(&f.path) {
                Some(i) => g.image(i, pic, 4.0),
                None if f.folder => {
                    g.fill(Rect::new(sx - 9.0, cy - 7.5, 8.0, 5.0), 2.0, FOLDER, 1.0);
                    g.fill(Rect::new(sx - 9.0, cy - 5.0, 18.0, 13.0), 3.0, FOLDER, 1.0);
                }
                None => {
                    g.frame_line(Rect::new(sx - 6.5, cy - 8.5, 13.0, 17.0), 2.6, 1.5, fg, 0.6);
                    for dy in [-3.0, 0.5, 4.0] {
                        g.line(&[(sx - 3.2, cy + dy), (sx + 3.2, cy + dy)], 1.3, fg, 0.45);
                    }
                }
            }
            (name.into(), dir.replace('\\', " › "), if f.folder { "Folder" } else { "File" })
        }
        Match::Window(w) => {
            match known(&w.icon) {
                Some(i) => g.image(i, pic, 5.0),
                None => letter(g, if w.app.is_empty() { &w.title } else { &w.app }),
            }
            (w.title.clone(), w.app.clone(), "Open window")
        }
        Match::Pane(i) => {
            sliders(g, sx, cy, c, 1.0);
            (pane(*i).1.into(), String::new(), "Windows settings")
        }
        Match::Clip(_, s) => {
            clip_sign(g, sx, cy, 1.1, c, 1.0);
            (s.clone(), String::new(), "Copied")
        }
        Match::Sum(s, _) => {
            g.fill(pic, 8.0, c, 0.2);
            g.text("=", Font::Clock, Rect { y: pic.y - 1.5, ..pic }, c, 1.0, Align::Centre);
            (s.clone(), String::new(), "")
        }
        Match::Timer(t) => {
            g.ring(sx, cy, 9.0, 1.0, 2.2, c, 1.0);
            g.line(&[(sx, cy - 4.5), (sx, cy), (sx + 3.4, cy + 2.0)], 1.8, c, 1.0);
            (spell(*t), String::new(), "Timer")
        }
        Match::Link(s) => {
            globe(g, sx, cy, c);
            (s.split_once("://").map_or(s.as_str(), |x| x.1).trim_end_matches('/').into(), String::new(), "Open the page")
        }
        Match::Web(q) => {
            glass(g, sx, cy, 1.1, c, 1.0);
            (q.clone(), format!("Search with {}", v.cfg.engine.name()), "Web")
        }
        Match::Run(q) => {
            g.fill(pic, 8.0, c, 0.2);
            g.path(&[(sx - 6.0, cy - 4.0), (sx - 2.0, cy), (sx - 6.0, cy + 4.0)], 1.8, c, 1.0);
            g.line(&[(sx + 0.5, cy + 4.0), (sx + 6.0, cy + 4.0)], 1.8, c, 1.0);
            (q.clone(), String::new(), "Command")
        }
        Match::Do(d) => {
            todo_sign(g, v, *d, sx, cy);
            let ours = matches!(d, Todo::Settings | Todo::Clipboard | Todo::Calendar | Todo::Weather | Todo::Shelf | Todo::Pc | Todo::Lyrics | Todo::Quiet | Todo::Mic | Todo::StopTimer | Todo::Displays | Todo::Brighter | Todo::Darker | Todo::NightLight);
            (d.name().into(), if at && s.sure { "Press Enter once more. Unsaved work may be lost".into() } else { String::new() }, if ours { "FlowIsland" } else { "This PC" })
        }
    };
    let kw = g.text_width(kind, Font::Small) + 8.0;
    let t = Rect::new(b.x + 50.0, b.y, b.w - 50.0 - kw - 22.0, b.h);
    let big = matches!(h, Match::Sum(..));
    if about.is_empty() {
        g.text(&name, if big { Font::Clock } else { Font::Title }, t, fg, 0.96, Align::Left);
    } else {
        g.text(&name, Font::Title, Rect { y: cy - 17.5, h: 19.0, ..t }, fg, 0.96, Align::Left);
        g.text(&about, Font::Small, Rect { y: cy + 1.0, h: 16.0, ..t }, fg, 0.55, Align::Left);
    }
    g.text(kind, Font::Small, Rect::new(b.x + b.w - kw - 12.0, b.y, kw, b.h), fg, 0.42, Align::Right);
}

fn globe(g: &Gfx, x: f32, y: f32, c: Rgb) {
    g.ring(x, y, 8.5, 1.0, 1.6, c, 1.0);
    g.frame_line(Rect::new(x - 4.0, y - 8.5, 8.0, 17.0), 4.0, 1.4, c, 0.9);
    g.line(&[(x - 8.0, y), (x + 8.0, y)], 1.4, c, 0.9);
}

/// The sign of something the island or the PC can do.
fn todo_sign(g: &mut Gfx, v: &View, d: Todo, sx: f32, cy: f32) {
    let c = v.pal.accent;
        match d {
            Todo::Settings => sliders(g, sx, cy, c, 1.0),
            Todo::Clipboard => clip_sign(g, sx, cy, 1.1, c, 1.0),
            Todo::Calendar => calendar_sign(g, sx, cy, 1.1, c, 1.0),
            Todo::Weather => puff(g, sx, cy, 1.1, c, 1.0),
            Todo::Shelf => tray(g, sx, cy, 1.1, c, 1.0),
            Todo::Pc => chip(g, sx, cy, 1.15, c, 1.0),
            Todo::Lyrics => lyrics_sign(g, sx, cy, 1.1, c, 1.0),
            Todo::Quiet => moon(g, sx, cy, 1.15, c, 1.0),
            Todo::Mic => microphone(g, v, sx, cy, false),
            Todo::StopTimer => {
                g.ring(sx, cy, 9.0, 1.0, 2.2, c, 1.0);
                g.line(&[(sx - 3.2, cy - 3.2), (sx + 3.2, cy + 3.2)], 1.8, c, 1.0);
                g.line(&[(sx - 3.2, cy + 3.2), (sx + 3.2, cy - 3.2)], 1.8, c, 1.0);
            }
            Todo::Lock => {
                g.fill(Rect::new(sx - 6.5, cy - 1.5, 13.0, 9.5), 2.6, c, 1.0);
                g.path(&[(sx - 4.0, cy - 1.5), (sx - 4.0, cy - 4.8), (sx - 2.2, cy - 7.4), (sx + 2.2, cy - 7.4), (sx + 4.0, cy - 4.8), (sx + 4.0, cy - 1.5)], 1.8, c, 1.0);
            }
            Todo::Displays => super::screens::sign(g, sx, cy, 1.1, c, 1.0),
            Todo::Brighter => super::screens::sun(g, sx, cy, 1.1, 1.0, c, 1.0),
            Todo::Darker => super::screens::sun(g, sx, cy, 1.1, 0.2, c, 1.0),
            Todo::NightLight => super::screens::bulb(g, sx, cy, c, 1.0),
            Todo::Sleep => moon(g, sx, cy, 1.15, c, 1.0),
            Todo::Restart => {
                g.ring(sx, cy, 7.5, 0.8, 2.2, c, 1.0);
                g.path(&[(sx - 6.6, cy - 8.4), (sx - 6.2, cy - 4.0), (sx - 2.0, cy - 4.4)], 2.0, c, 1.0);
            }
            Todo::ShutDown => {
                g.ring(sx, cy, 7.5, 1.0, 2.2, c, 1.0);
                g.line(&[(sx, cy - 9.5), (sx, cy - 1.0)], 2.2, c, 1.0);
            }
            Todo::SignOut => {
                g.path(&[(sx + 1.0, cy - 7.0), (sx - 6.5, cy - 7.0), (sx - 6.5, cy + 7.0), (sx + 1.0, cy + 7.0)], 1.8, c, 1.0);
                g.line(&[(sx - 1.5, cy), (sx + 7.5, cy)], 1.8, c, 1.0);
                g.path(&[(sx + 4.4, cy - 3.2), (sx + 7.6, cy), (sx + 4.4, cy + 3.2)], 1.8, c, 1.0);
            }
            Todo::EmptyBin => {
                g.line(&[(sx - 7.5, cy - 5.5), (sx + 7.5, cy - 5.5)], 1.8, c, 1.0);
                g.line(&[(sx - 2.5, cy - 8.0), (sx + 2.5, cy - 8.0)], 1.8, c, 1.0);
                g.path(&[(sx - 5.5, cy - 5.0), (sx - 4.6, cy + 7.5), (sx + 4.6, cy + 7.5), (sx + 5.5, cy - 5.0)], 1.8, c, 1.0);
            }
        }
}

/// How far the lyrics can scroll. Those with times have the line that is sung in the middle.
pub fn lyrics_scroll(st: &Island) -> f32 {
    if matches!(st.words.found, Found::Timed(_)) { st.words.full() } else { (st.words.full() - WORDS_H).max(0.0) }
}

/// The words of what plays. A click on a line plays from there.
pub fn lyrics(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, "Lyrics", 90.0, hits);
    let words = &v.st.words;
    let media = v.st.media.as_ref();
    if let Some(m) = media {
        g.text(&m.title, Font::Small, Rect::new(x + 130.0, r.y + 16.0, w - 130.0, 22.0), v.pal.fg, 0.55, Align::Right);
    }
    let port = Rect::new(r.x, r.y + 50.0, r.w, height(v.st) - if words.lines() == 0 { 0.0 } else { 30.0 });
    hits.push(Hit { r: Rect { h: r.h - 50.0, ..port }, act: Act::Nothing, swipe: None });
    if words.lines() == 0 {
        g.fill(Rect::new(x - 4.0, port.y, w + 8.0, port.h), 18.0, v.pal.fg, 0.05);
        let (cx, _) = port.centre();
        let off = v.cfg.lyrics == Show::Off;
        lyrics_sign(g, cx, port.y + if off { 24.0 } else { 52.0 }, 1.5, v.pal.fg, 0.8);
        let say = |s: &str, y: f32, h: f32| g.text(s, Font::Body, Rect::new(x + 8.0, port.y + y, w - 16.0, h), v.pal.fg, 0.7, Align::Centre);
        if off {
            say("Words that follow the song, from LRCLIB, a free collection.", 44.0, 20.0);
            say("It is sent the title, artist and length of what plays.", 63.0, 20.0);
            return button(g, v, Rect::new(cx - 60.0, port.y + 98.0, 120.0, 32.0), "Switch on", true, Act::Lyrics, hits);
        }
        return say(match &words.found {
            _ if media.is_none() => "Nothing plays",
            Found::Looking => "Looking for the words…",
            Found::Away => "LRCLIB can't be reached right now",
            Found::Instrumental => "Nobody sings in this one",
            _ => "There are no lyrics for this",
        }, 84.0, 22.0);
    }
    let at = media.map_or(0.0, |m| m.now_at(v.now));
    let (timed, sung) = (matches!(words.found, Found::Timed(_)), words.sung(at));
    let (fade, seek) = (g.fade, media.is_some_and(|m| m.can_seek));
    let lead = if timed { port.h / 2.0 } else { 0.0 };
    g.clip_rect(port, |g| {
        for i in 0..words.lines() {
            let (top, end) = (words.tops[i], words.tops[i + 1]);
            let b = Rect::new(x - 8.0, port.y + lead + top - v.scroll, w + 16.0, end - top);
            if b.y + b.h <= port.y || b.y >= port.y + port.h {
                continue;
            }
            let over = timed && seek && hot(v, b) && v.pointer.is_some_and(|p| port.has(p));
            if over {
                g.fill(b, 12.0, v.pal.fg, 0.07);
            }
            let bright = match sung {
                _ if !timed => 0.85,
                Some((n, t)) if n == i => 0.38 + 0.62 * t,
                Some((n, t)) if n == i + 1 => 1.0 - 0.62 * t,
                _ => 0.38,
            };
            // Lines come and go softly at the edges.
            let edge = (b.y + b.h / 2.0 - port.y).min(port.y + port.h - b.y - b.h / 2.0);
            g.fade = fade * (edge / 44.0).clamp(0.12, 1.0);
            g.text_lines(words.line(i), Font::Lead, Rect::new(x, b.y + 6.0, w, b.h), v.pal.fg, if over { bright.max(0.75) } else { bright }, Align::Left, true);
            if let (Found::Timed(all), true) = (&words.found, timed && seek) {
                hits.extend(in_view(vec![Hit { r: b, act: Act::SeekTo(all[i].0), swipe: None }], port));
            }
        }
    });
    g.fade = fade;
    let s = if timed { "Words from LRCLIB" } else { "Words from LRCLIB, without times for this song" };
    g.text(s, Font::Small, Rect::new(x, port.y + port.h + 8.0, w, 20.0), v.pal.fg, 0.45, Align::Left);
}

fn arrow(g: &mut Gfx, v: &View, r: Rect, way: f32, act: Act, hits: &mut Vec<Hit>) {
    let (x, y) = r.centre();
    if hot(v, r) {
        g.dot(x, y, 13.0, v.pal.fg, 0.14);
    }
    g.path(&[(x - 2.2 * way, y - 4.5), (x + 2.2 * way, y), (x - 2.2 * way, y + 4.5)], 1.8, v.pal.fg, 0.85);
    hits.push(Hit { r, act, swipe: None });
}

pub fn calendar(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let (r, c) = (v.r, &v.st.calendar);
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, v.clock, 200.0, hits);
    let mut y = r.y + 46.0;
    g.text(&c.long, Font::Body, Rect::new(x, y, w - 80.0, 22.0), v.pal.fg, 0.75, Align::Left);
    g.text(&format!("Week {}", week(c.today)), Font::Small, Rect::new(x + w - 80.0, y, 80.0, 22.0), v.pal.fg, 0.5, Align::Right);
    y += 32.0;
    stage(g, v, 1);
    let name = Rect::new(x, y, 180.0, 30.0);
    g.text(&c.title, Font::Title, name, if c.away != 0 && hot(v, name) { v.pal.fg } else { v.pal.accent }, 1.0, Align::Left);
    if c.away != 0 {
        hits.push(Hit { r: name, act: Act::Month(0), swipe: None }); // Back to today.
    }
    arrow(g, v, Rect::new(x + w - 66.0, y, 30.0, 30.0), -1.0, Act::Month(-1), hits);
    arrow(g, v, Rect::new(x + w - 32.0, y, 30.0, 30.0), 1.0, Act::Month(1), hits);
    y += 36.0;
    let cw = w / 7.0;
    for i in 0..7 {
        let n = c.names.get(c.column(i) as usize).map_or("", |s| s);
        g.text(n, Font::Small, Rect::new(x + cw * i as f32, y, cw, 20.0), v.pal.fg, 0.45, Align::Centre);
    }
    y += 22.0;
    stage(g, v, 2);
    let (year, month) = c.month();
    for day in 1..=days_in(year, month) {
        let at = c.lead() + day - 1;
        let b = Rect::new(x + cw * (at % 7) as f32, y + DAY_H * (at / 7) as f32, cw, DAY_H);
        let today = c.today == Date { year, month, day };
        if !v.st.calendars.is_empty() {
            let (bx, by) = b.centre();
            if c.picked == Some(day) && !today {
                g.ring(bx, by, 14.0, 1.0, 1.6, v.pal.accent, 1.0);
            } else if hot(v, b) && !today {
                g.dot(bx, by, 14.0, v.pal.fg, 0.10);
            }
            hits.push(Hit { r: b, act: Act::Day(day), swipe: None });
        }
        if today {
            g.dot(b.centre().0, b.centre().1, 14.0, v.pal.accent, 1.0);
        }
        let weekend = c.column(at % 7) > 4;
        g.text(&day.to_string(), if today { Font::Pill } else { Font::Body }, b, if today { v.pal.on_accent() } else { v.pal.fg }, if today { 1.0 } else if weekend { 0.55 } else { 0.9 }, Align::Centre);
        if c.busy >> day & 1 == 1 {
            let (bx, by) = b.centre();
            g.dot(bx, by + 10.0, 1.7, if today { v.pal.on_accent() } else { v.pal.accent }, 1.0);
        }
    }
    y += c.rows() as f32 * DAY_H + 10.0;
    stage(g, v, 3);
    if v.st.calendars.is_empty() {
        button(g, v, Rect::new(x, y, 190.0, 30.0), "See your meetings here…", false, Act::Calendars, hits);
        return;
    }
    let head = c.picked.map_or("Coming up".into(), |d| format!("{d} {}", c.title));
    g.text(&head, Font::Small, Rect::new(x, y, w - 80.0, 18.0), v.pal.fg, 0.5, Align::Left);
    if c.more > 0 {
        g.text(&format!("{} more", c.more), Font::Small, Rect::new(x + w - 80.0, y, 80.0, 18.0), v.pal.fg, 0.5, Align::Right);
    }
    y += 24.0;
    if c.list.is_empty() {
        g.text(if c.picked.is_some() { "Nothing on this day" } else { "Nothing in the next two weeks" }, Font::Body, Rect::new(x, y, w, ENTRY_H - 4.0), v.pal.fg, 0.7, Align::Left);
    }
    // All times as wide as the widest, so that the titles line up.
    let tw = c.list.iter().map(|e| g.text_width(&e.time, Font::Small)).fold(0.0, f32::max) + 14.0;
    for e in &c.list {
        let row = Rect::new(x - 8.0, y, w + 16.0, ENTRY_H - 4.0);
        g.fill(row, 11.0, if e.now { v.pal.accent } else { v.pal.fg }, if e.now { 0.16 } else { 0.06 });
        g.text(&e.time, Font::Small, Rect::new(x + 2.0, row.y, tw, row.h), if e.now { v.pal.accent } else { v.pal.fg }, if e.now { 1.0 } else { 0.65 }, Align::Left);
        let mut end = x + w;
        if let Some(u) = &e.link {
            end -= 54.0;
            button(g, v, Rect::new(end, row.y + 3.0, 56.0, row.h - 6.0), "Join", e.now, Act::Join(u.clone()), hits);
            end -= 8.0;
        }
        g.text(&e.title, Font::Pill, Rect::new(x + 2.0 + tw, row.y, end - x - 2.0 - tw, row.h), v.pal.fg, 0.95, Align::Left);
        y += ENTRY_H;
    }
}

pub fn weather(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    let Some(k) = &v.st.weather else {
        heading(g, v, "Weather", 200.0, hits);
        let s = v.st.no_weather.unwrap_or("Looking outside…");
        g.text_lines(s, Font::Body, Rect::new(x, r.y + 50.0, w, 40.0), v.pal.fg, 0.7, Align::Left, true);
        button(g, v, Rect::new(x, r.y + 100.0, 150.0, 32.0), "Choose a town…", true, Act::ChoosePlace, hits);
        return;
    };
    heading(g, v, &k.place, w - 130.0, hits);
    let b = Rect::new(x + w - 84.0, r.y + 13.0, 84.0, 26.0);
    button(g, v, b, "Change…", false, Act::ChoosePlace, hits);
    let mut y = r.y + 50.0;
    let f = v.fahrenheit;
    icon(g, v, k.code, k.day, x + 30.0, y + 34.0, 2.5, 1.0);
    let t = degrees(k.temp, f);
    let tw = g.text_width(&t, Font::Huge) + 4.0;
    g.text(&t, Font::Huge, Rect::new(x + 76.0, y + 6.0, tw, 56.0), v.pal.fg, 1.0, Align::Left);
    let side = Rect::new(x + 76.0 + tw + 14.0, y + 9.0, w - 90.0 - tw, 18.0);
    g.text(words(k.code), Font::Title, side, v.pal.fg, 0.96, Align::Left);
    g.text(&format!("Feels like {}", degrees(k.feels, f)), Font::Small, Rect { y: y + 27.0, h: 16.0, ..side }, v.pal.fg, 0.65, Align::Left);
    g.text(&format!("Wind {} · Humidity {}%", speed(k.wind, f), k.humidity), Font::Small, Rect { y: y + 43.0, h: 16.0, ..side }, v.pal.fg, 0.65, Align::Left);
    y += 86.0;

    // The next hours, three at a time.
    stage(g, v, 1);
    let later: Vec<_> = k.hours.iter().filter(|h| h.time > v.unix).step_by(3).take(6).collect();
    let cw = w / later.len().max(1) as f32;
    for (i, h) in later.into_iter().enumerate() {
        let c = Rect::new(x + cw * i as f32, y, cw, 16.0);
        g.text(&hour(hour_there(h.time, k.offset) as i64, v.clock.ends_with('M')), Font::Small, c, v.pal.fg, 0.5, Align::Centre);
        icon(g, v, h.code, h.day, c.centre().0, y + 30.0, 0.95, 1.0);
        g.text(&degrees(h.temp, f), Font::Pill, Rect { y: y + 44.0, h: 18.0, ..c }, v.pal.fg, 0.95, Align::Centre);
        if let Some(p) = h.wet.filter(|p| *p >= 10) {
            g.text(&format!("{p}%"), Font::Small, Rect { y: y + 60.0, h: 14.0, ..c }, v.pal.fix(WATER), 0.95, Align::Centre);
        }
    }
    y += 86.0;

    stage(g, v, 2);
    let days = &k.days[..k.days.len().min(6)];
    let (min, max) = days.iter().fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.low), m.1.max(d.high)));
    let span = (max - min).max(1.0);
    for (i, d) in days.iter().enumerate() {
        let row = Rect::new(x, y, w, FORECAST_H);
        let n = ((d.time + k.offset).div_euclid(86_400) + 3).rem_euclid(7) as usize; // 1 January 1970 was a Thursday.
        let name = if i == 0 { "Today" } else { v.st.calendar.names.get(n).map_or("", |s| s) };
        g.text(name, Font::Body, Rect { w: 60.0, ..row }, v.pal.fg, if i == 0 { 1.0 } else { 0.8 }, Align::Left);
        icon(g, v, d.code, true, x + 84.0, row.centre().1, 0.85, 1.0);
        g.text(&degrees(d.low, f), Font::Small, Rect::new(x + 108.0, y, 36.0, FORECAST_H), v.pal.fg, 0.6, Align::Right);
        let bar = Rect::new(x + 156.0, row.centre().1 - 2.0, w - 156.0 - 46.0, 4.0);
        g.fill(bar, 2.0, v.pal.fg, 0.12);
        let (a, z) = ((d.low - min) / span, (d.high - min) / span);
        g.sweep(Rect { x: bar.x + bar.w * a, w: (bar.w * (z - a)).max(4.0), ..bar }, 2.0, v.pal.accent, v.pal.second, 0.95);
        g.text(&degrees(d.high, f), Font::Small, Rect::new(x + w - 38.0, y, 38.0, FORECAST_H), v.pal.fg, 0.95, Align::Right);
        y += FORECAST_H;
    }
    let b = Rect::new(x, y + 10.0, 180.0, 18.0);
    g.text("Weather data by Open-Meteo.com", Font::Small, b, v.pal.fg, if hot(v, b) { 0.8 } else { 0.4 }, Align::Left);
    hits.push(Hit { r: b, act: Act::Link(SOURCE), swipe: None });
}

pub fn devices(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, "Devices", 180.0, hits);
    g.text("On the island", Font::Small, Rect::new(x + w - 110.0, r.y + 16.0, 110.0, 22.0), v.pal.fg, 0.5, Align::Right);
    let (full, seen) = devices_height(v.st);
    let port = Rect::new(r.x, r.y + 50.0, r.w, seen);
    hits.push(Hit { r: port, act: Act::Nothing, swipe: None });
    let list = listed(v.st);
    if list.is_empty() {
        let s = if v.cfg.devices { "Nothing with a battery is connected." } else { "Reading wireless devices is switched off in the settings." };
        return g.text(s, Font::Body, Rect::new(x, port.y, w, 40.0), v.pal.fg, 0.6, Align::Left);
    }
    g.clip_rect(port, |g| {
        for (i, d) in list.into_iter().enumerate() {
            let row = Rect::new(x, port.y - v.scroll + i as f32 * DEVICE_H, w, DEVICE_H);
            if row.y + row.h <= port.y || row.y >= port.y + port.h {
                continue;
            }
            let mut mine = Vec::new();
            let b = Rect::new(row.x - 8.0, row.y + 1.0, row.w + 16.0 - 52.0, row.h - 2.0);
            if d.controls() && d.link != Link::Off {
                g.fill(b, 15.0, v.pal.fg, if hot(v, b) { 0.13 } else { 0.05 });
                mine.push(Hit { r: b, act: Act::Headset(d.id.clone()), swipe: None });
            }
            // Its level leads to how the battery went.
            let l = if mine.is_empty() { b } else { Rect::new(x + w - 108.0, row.y + 6.0, 54.0, row.h - 12.0) };
            if d.battery.is_some() {
                if hot(v, l) {
                    g.fill(l, 15.0, v.pal.fg, 0.1);
                }
                mine.insert(0, Hit { r: l, act: Act::Battery(d.id.clone()), swipe: None });
            }
            let cy = row.centre().1;
            device_ring(g, v, d, x + 18.0, cy, 17.0, g.fade);
            let on = d.link != Link::Off;
            let t = Rect::new(x + 48.0, cy - 18.0, w - 48.0 - 112.0, 18.0);
            g.text(&d.name, Font::Title, t, v.pal.fg, if on { 0.96 } else { 0.5 }, Align::Left);
            let s = match d.link {
                Link::Off => "Not connected",
                Link::Asleep => "Asleep",
                Link::On if d.charging => "Charging",
                Link::On if d.battery.is_none() => "Connected, shares no level",
                Link::On if v.st.pc.as_ref().is_some_and(|p| p.id == d.id) => "On battery",
                Link::On => "Connected",
            };
            // Sides and case, where they are known.
            let parts: Vec<String> = d.parts.parts().iter().map(|(n, p)| format!("{n} {}%", p.level)).collect();
            let mut s = if parts.is_empty() || !on { s.to_string() } else { parts.join(" · ") };
            if let (true, Some(t)) = (parts.len() < 3, v.st.history.left(d)) {
                s += &format!(" · {}{}", span(t), if d.charging { " to full" } else { " left" });
            }
            g.text(&s, Font::Small, Rect { y: cy + 1.0, h: 16.0, ..t }, v.pal.fg, 0.55, Align::Left);
            if let Some(p) = d.battery {
                g.text(&format!("{p}%"), Font::Title, Rect::new(x + w - 106.0, row.y, 46.0, row.h), level_colour(v, d), if on { 1.0 } else { 0.45 }, Align::Right);
                let b = Rect::new(x + w - 48.0, row.y, 48.0, row.h);
                switch(g, v, x + w - 40.0, cy, !v.cfg.hidden_devices.contains(&d.id));
                mine.push(Hit { r: b, act: Act::OnIsland(d.id.clone()), swipe: None });
            }
            hits.extend(in_view(mine, port));
        }
    });
    scrollbar(g, v, port, full);
}

/// How busy this PC is.
pub fn pc(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    heading(g, v, "This PC", 200.0, hits);
    let mut y = r.y + 50.0;
    hits.push(Hit { r: Rect::new(r.x, y, r.w, r.h - 50.0), act: Act::Nothing, swipe: None });
    let (s, now) = (&v.st.stats, v.st.stats.eased);
    let empty = s.now().is_none();
    let up = if empty { String::new() } else { format!("On for {}", since(now.up)) };
    g.text(&up, Font::Small, Rect::new(x + w - 150.0, r.y + 16.0, 150.0, 22.0), v.pal.fg, 0.5, Align::Right);
    let percent = |p: f32| format!("{:.0}%", p * 100.0);
    let most = s.most.max(1.0);
    type Line = Box<dyn Fn(&Reading) -> Option<f32>>;
    let one = |f: fn(&Reading) -> Option<f32>| -> Vec<(Line, Rgb)> { vec![(Box::new(f), v.pal.accent)] };
    let tiles: [(&str, String, String, Vec<(Line, Rgb)>); 4] = [
        ("Processor", percent(now.cpu), String::new(), one(|r| Some(r.cpu))),
        ("Graphics", now.gpu.map_or("–".into(), percent), String::new(), one(|r| r.gpu)),
        ("Memory", percent(now.memory_part()), format!("{} of {}", bytes(now.memory.0 as f64), bytes(now.memory.1 as f64)), one(|r| Some(r.memory_part()))),
        ("Network", format!("{}/s", bytes(now.net.0 as f64)), format!("Up {}/s", bytes(now.net.1 as f64)), vec![(Box::new(move |r: &Reading| Some(r.net.1 / most)), v.pal.fg), (Box::new(move |r: &Reading| Some(r.net.0 / most)), v.pal.accent)]),
    ];
    stage(g, v, 1);
    let tw = (w - 8.0) / 2.0;
    for (i, (name, big, small, lines)) in tiles.into_iter().enumerate() {
        // The first reading takes a moment.
        let (big, small) = if empty { ("–".into(), String::new()) } else { (big, small) };
        let t = Rect::new(x + (tw + 8.0) * (i % 2) as f32, y + (TILE_H + 8.0) * (i / 2) as f32, tw, TILE_H);
        g.fill(t, 16.0, v.pal.fg, 0.055);
        g.text(name, Font::Small, Rect::new(t.x + 12.0, t.y + 9.0, 80.0, 16.0), v.pal.fg, 0.6, Align::Left);
        g.text(&small, Font::Small, Rect::new(t.x + 70.0, t.y + 9.0, t.w - 82.0, 16.0), v.pal.fg, 0.5, Align::Right);
        g.text(&big, Font::Clock, Rect::new(t.x + 12.0, t.y + 25.0, t.w - 20.0, 26.0), v.pal.fg, 0.98, Align::Left);
        let c = Rect::new(t.x + 12.0, t.y + 56.0, t.w - 24.0, 30.0);
        g.line(&[(c.x, c.y + c.h), (c.x + c.w, c.y + c.h)], 1.0, v.pal.fg, 0.12);
        for (f, colour) in lines {
            // The newest at the right.
            for l in s.line(v.now, f) {
                let l: Vec<(f32, f32)> = l.into_iter().map(|p| (c.x + c.w * p.0, c.y + c.h * (1.0 - p.1.clamp(0.0, 1.0)))).collect();
                let mut under = l.clone();
                under.extend([(l[l.len() - 1].0, c.y + c.h), (l[0].0, c.y + c.h)]);
                g.area(&under, colour, 0.16);
                g.line(&l, 1.8, colour, 0.95);
            }
        }
    }
    y += 2.0 * (TILE_H + 8.0) + 6.0;
    stage(g, v, 2);
    let free = now.disk.1.saturating_sub(now.disk.0);
    g.text("Windows' drive", Font::Small, Rect::new(x, y, 120.0, 16.0), v.pal.fg, 0.6, Align::Left);
    let room = if empty { String::new() } else { format!("{} free of {}", bytes(free as f64), bytes(now.disk.1 as f64)) };
    g.text(&room, Font::Small, Rect::new(x + 120.0, y, w - 120.0, 16.0), v.pal.fg, 0.6, Align::Right);
    let bar = Rect::new(x, y + 21.0, w, 6.0);
    g.fill(bar, 3.0, v.pal.fg, 0.12);
    g.fill(Rect { w: (bar.w * part(now.disk)).max(6.0), ..bar }, 3.0, v.pal.accent, 0.95);
    y += 42.0;
    let b = Rect::new(x, y, 130.0, 18.0);
    g.text("Open Task Manager", Font::Small, b, if hot(v, b) { v.pal.fg } else { v.pal.accent }, 1.0, Align::Left);
    hits.push(Hit { r: b, act: Act::Link("taskmgr.exe"), swipe: None });
}

/// How the battery of one device went and how long it will last.
pub fn battery(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let r = v.r;
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    let Some(d) = v.st.battery_device() else { return };
    heading(g, v, &d.name, w - 30.0, hits);
    let mut y = r.y + 50.0;
    hits.push(Hit { r: Rect::new(r.x, y, r.w, r.h - 50.0), act: Act::Nothing, swipe: None });
    device_ring(g, v, d, x + 26.0, y + 28.0, 25.0, g.fade);
    let level = d.battery.map_or("–".into(), |b| format!("{b}%"));
    let lw = g.text_width(&level, Font::Huge) + 4.0;
    g.text(&level, Font::Huge, Rect::new(x + 66.0, y, lw, 56.0), level_colour(v, d), 1.0, Align::Left);
    let side = Rect::new(x + 66.0 + lw + 12.0, y + 10.0, w - 78.0 - lw, 18.0);
    let left = v.st.history.left(d);
    let (a, b) = match (d.link, left) {
        (Link::Off, _) => ("Not connected".into(), "The last level it told"),
        (_, Some(t)) if d.charging => (format!("Full in about {}", span(t)), "Charging"),
        (_, None) if d.charging => ("Charging".into(), if d.battery == Some(100) { "Full" } else { "Still learning how fast" }),
        (_, Some(t)) => (format!("About {} left", span(t)), "of use, judging by past use"),
        _ if !v.cfg.battery_history => ("Battery history is off".into(), "Switch it on under Settings › Batteries"),
        _ => ("Learning how long it lasts".into(), "Shows once it has used a few percent"),
    };
    g.text(&a, Font::Title, side, v.pal.fg, 0.96, Align::Left);
    g.text(b, Font::Small, Rect { y: side.y + 19.0, h: 16.0, ..side }, v.pal.fg, 0.6, Align::Left);
    y += 64.0;

    stage(g, v, 1);
    for (i, (s, n)) in [("Day", 1), ("Week", 7), ("Month", 30)].into_iter().enumerate() {
        button(g, v, Rect::new(x + 76.0 * i as f32, y + 4.0, 70.0, 26.0), s, v.st.days == n, Act::Days(n), hits);
    }
    y += 44.0;
    let c = Rect::new(x, y, w - 34.0, CHART_H);
    let at = |l: f32| c.y + c.h * (1.0 - l / 100.0);
    for l in [0.0, 50.0, 100.0] {
        g.line(&[(c.x, at(l)), (c.x + c.w, at(l))], 1.0, v.pal.fg, 0.12);
        g.text(&format!("{l}%"), Font::Small, Rect::new(c.x + c.w, at(l) - 8.0, 34.0, 16.0), v.pal.fg, 0.45, Align::Right);
    }
    let from = v.unix - v.st.days * DAY;
    let all = v.st.history.stretches(&d.id, from);
    let across = |t: i64| c.x + c.w * ((t - from) as f32 / (v.st.days * DAY) as f32).clamp(0.0, 1.0);
    let place = |p: &Point| (across(p.at), at(p.level as f32));
    for s in &all {
        // Cut into parts that are charging or not, for their colours.
        for part in s.chunk_by(|a, b| a.charging == b.charging) {
            let mut l: Vec<(f32, f32)> = Vec::new();
            for (i, p) in part.iter().map(place).enumerate() {
                // A month has more readings than the chart has pixels.
                if i == 0 || i + 1 == part.len() || p.0 - l[l.len() - 1].0 > 0.7 {
                    l.push(p);
                }
            }
            // Up to the first reading after it, so that no gap shows.
            let end = part.as_ptr_range().end;
            if let Some(n) = s.iter().find(|p| std::ptr::eq(*p, end)) {
                l.push(place(n));
            }
            if l.len() == 1 {
                l.push((l[0].0 + 1.5, l[0].1));
            }
            let colour = if part[0].charging { v.pal.fix(CHARGE) } else { v.pal.accent };
            let mut under = l.clone();
            under.extend([(l[l.len() - 1].0, c.y + c.h), (l[0].0, c.y + c.h)]);
            g.area(&under, colour, 0.16);
            g.line(&l, 2.0, colour, 0.95);
        }
    }
    if all.is_empty() {
        g.text("Nothing noted yet", Font::Body, c, v.pal.fg, 0.5, Align::Centre);
    }
    y += CHART_H + 6.0;
    let row = Rect::new(x, y, c.w, 16.0);
    let (a, b) = match v.st.days {
        1 => ("24 hours ago", "12 hours ago"),
        7 => ("7 days ago", "3½ days ago"),
        _ => ("30 days ago", "15 days ago"),
    };
    g.text(a, Font::Small, row, v.pal.fg, 0.45, Align::Left);
    g.text(b, Font::Small, row, v.pal.fg, 0.45, Align::Centre);
    g.text("Now", Font::Small, row, v.pal.fg, 0.45, Align::Right);
    y += 26.0;
    if let Some((hour, full)) = v.st.history.usual(&d.id) {
        let hour = if hour < 9.5 { format!("{hour:.1}") } else { format!("{hour:.0}") };
        g.text(&format!("Uses about {hour}% an hour. A full battery lasts about {}.", span(full)), Font::Small, Rect::new(x, y, w, 16.0), v.pal.fg, 0.6, Align::Left);
    }
}

/// The weather in about 18 units at `k` 1.
#[allow(clippy::too_many_arguments)]
pub fn icon(g: &Gfx, v: &View, code: u8, day: bool, x: f32, y: f32, k: f32, a: f32) {
    alive(g, v, code, day, (x, y, k, a), 0.0);
}

/// The same with weather in it, `t` seconds after it began. At 0 it stands still.
pub fn alive(g: &Gfx, v: &View, code: u8, day: bool, (x, y, k, a): (f32, f32, f32, f32), t: f32) {
    let sun = v.pal.fix(SUN);
    let cloud = v.pal.fg.mix(v.pal.bg, 0.12);
    let water = v.pal.fix(WATER);
    let orb = |x: f32, y: f32, k: f32| if day { shining(g, x, y, k, sun, a, t * 0.5) } else { moon(g, x, y, k, sun, a) };
    let line = |dx: f32, dy: f32, ex: f32, ey: f32, w: f32, c: Rgb, a: f32| g.line(&[(x + dx * k, y + dy * k), (x + ex * k, y + ey * k)], w * k, c, a);
    let drift = 0.9 * (t * 1.2).sin();
    // How far below its place a drop is, and how well it can be seen there.
    let fall = |i: usize, speed: f32| {
        let p = (t * speed + i as f32 * 0.37).fract();
        if t == 0.0 { (0.0, a) } else { (4.0 * p - 2.0, a * (p * std::f32::consts::PI).sin()) }
    };
    match sky(code) {
        Sky::Clear => orb(x, y, k),
        Sky::Fair => {
            orb(x + 3.2 * k, y - 3.2 * k, 0.72 * k);
            puff(g, x - (0.8 - drift) * k, y + 1.8 * k, 0.8 * k, cloud, a);
        }
        Sky::Cloud => puff(g, x + drift * k, y, k, cloud, a),
        Sky::Fog => {
            puff(g, x, y - 2.6 * k, 0.78 * k, cloud, a);
            line(-6.5 + drift, 4.6, 6.5 + drift, 4.6, 1.5, cloud, a);
            line(-4.0 - drift, 7.6, 4.0 - drift, 7.6, 1.5, cloud, a);
        }
        s => {
            puff(g, x, y - 2.4 * k, 0.84 * k, cloud, a);
            match s {
                Sky::Snow => {
                    for (i, (dx, dy)) in [(-4.0, 5.2), (0.2, 7.6), (4.4, 5.2)].into_iter().enumerate() {
                        let (d, a) = fall(i, 0.55);
                        g.dot(x + dx * k, y + (dy + d * 0.8) * k, 1.15 * k, water, a);
                    }
                }
                Sky::Storm => {
                    let a = if t > 0.0 && !(0.0..0.5).contains(&(t * 0.8).fract()) { a * 0.45 } else { a };
                    g.poly(&[(x + 1.6 * k, y + 1.4 * k), (x - 2.4 * k, y + 6.0 * k), (x - 0.1 * k, y + 6.0 * k), (x - 1.4 * k, y + 9.4 * k), (x + 2.8 * k, y + 4.6 * k), (x + 0.5 * k, y + 4.6 * k)], sun, a);
                }
                Sky::Drizzle => {
                    for (i, dx) in [-2.6, 2.6].into_iter().enumerate() {
                        let (d, a) = fall(i, 0.9);
                        line(dx, 5.0 + d, dx - 0.6, 6.8 + d, 1.4, water, a);
                    }
                }
                _ => {
                    for (i, dx) in [-3.8, 0.4, 4.6].into_iter().enumerate() {
                        let (d, a) = fall(i, 1.4);
                        line(dx - d * 0.35, 4.6 + d, dx - 1.4 - d * 0.35, 8.2 + d, 1.5, water, a);
                    }
                }
            }
        }
    }
}

/// `turn` is how far its rays have gone round.
pub fn shining(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32, turn: f32) {
    g.dot(x, y, 4.1 * k, c, a);
    for i in 0..8 {
        let (s, t) = (i as f32 * std::f32::consts::FRAC_PI_4 + turn).sin_cos();
        g.line(&[(x + 6.4 * k * t, y + 6.4 * k * s), (x + 8.3 * k * t, y + 8.3 * k * s)], 1.5 * k, c, a);
    }
}

/// A disc with a smaller disc taken out of its upper right.
pub fn moon(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    use std::f32::consts::{PI, TAU};
    let (big, small, way, far) = (6.6f32, 5.6f32, -0.6f32, 3.6f32);
    let out = ((far * far + big * big - small * small) / (2.0 * far * big)).acos();
    let inn = ((far * far + small * small - big * big) / (2.0 * far * small)).acos();
    let n = 24;
    let mut p = Vec::with_capacity(2 * n + 2);
    for i in 0..=n {
        let q = way + out + (TAU - 2.0 * out) * i as f32 / n as f32;
        p.push((x + k * big * q.cos(), y + k * big * q.sin()));
    }
    let (ox, oy) = (x + k * far * way.cos(), y + k * far * way.sin());
    for i in 0..=n {
        let q = way + PI + inn - 2.0 * inn * i as f32 / n as f32;
        p.push((ox + k * small * q.cos(), oy + k * small * q.sin()));
    }
    g.area(&p, c, a);
}

/// A cloud: the outline of three discs on a flat base.
pub fn puff(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    const DISCS: [(f32, f32, f32); 3] = [(-4.6, 1.8, 3.7), (0.0, -1.4, 5.0), (5.0, 1.5, 4.0)];
    let (left, right, n) = (-8.3f32, 9.0f32, 40);
    let mut top = Vec::with_capacity(n + 1);
    let mut base = Vec::with_capacity(n + 1);
    for i in 0..=n {
        // Closer together at the ends, where the outline is steep.
        let t = 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / n as f32).cos();
        let dx = left + (right - left) * t;
        let edge = |d: &(f32, f32, f32)| (d.2 * d.2 - (dx - d.0).powi(2)).max(0.0).sqrt();
        let up = DISCS.iter().filter(|d| (dx - d.0).abs() <= d.2).map(|d| d.1 - edge(d)).fold(5.5f32, f32::min);
        let down = if dx < DISCS[0].0 { DISCS[0].1 + edge(&DISCS[0]) } else if dx > DISCS[2].0 { DISCS[2].1 + edge(&DISCS[2]) } else { 5.5 };
        top.push((x + dx * k, y + up.min(down) * k));
        base.push((x + dx * k, y + down * k));
    }
    top.extend(base.into_iter().rev());
    g.area(&top, c, a);
}
