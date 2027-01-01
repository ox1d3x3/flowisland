//! The pages for the displays: all of them with the night light, and one with everything it can do.
use super::gfx::{Align, Font, Gfx, Rect};
use super::view::{button, heading, hot, in_view, moon, scrollbar, speaker_in, switch, Act, Hit, View, PAD, SOUND_H};
use crate::core::display::{white_part, Dial, Display};
use crate::core::state::{Island, Page};
use crate::core::theme::Rgb;

#[derive(Clone, Debug, PartialEq)]
enum Line {
    /// A new refresh rate waits to be kept.
    Trial,
    Trouble(&'static str),
    Night,
    Warmth,
    /// A display's name, with the height of the card it begins.
    Name(usize, f32),
    Light(usize),
    /// Refresh rates of a display, from this one on.
    Rates(usize, usize),
    Foot,
    // Of one display.
    Slide(Dial),
    Head(&'static str),
    Choice(Dial, usize),
    Hdr(bool),
    Factory,
    Note(&'static str),
    Gap,
}

const ACROSS: usize = 6;
const NO_LIGHT: &str = "This display takes no brightness from the PC";

impl Line {
    fn h(&self) -> f32 {
        match self {
            Line::Trial => 58.0,
            Line::Trouble(_) => 30.0,
            Line::Night | Line::Name(..) => 46.0,
            Line::Warmth | Line::Light(_) | Line::Slide(_) | Line::Hdr(_) => 36.0,
            Line::Rates(..) | Line::Choice(..) => 35.0,
            Line::Head(_) => 28.0,
            Line::Foot | Line::Factory => 40.0,
            Line::Note(_) => 42.0,
            Line::Gap => 10.0,
        }
    }
}

fn lines(st: &Island) -> Vec<Line> {
    let s = &st.screens;
    let mut v = vec![];
    if s.trial.is_some() {
        v.push(Line::Trial);
    }
    v.extend(s.trouble.map(Line::Trouble));
    if st.page == Page::Screen {
        let Some(d) = s.opened() else { return v };
        let has = |k: &Dial| d.levels.contains_key(k);
        v.extend([Dial::Brightness, Dial::White, Dial::Contrast, Dial::Volume].into_iter().filter(has).map(Line::Slide));
        if let Some(on) = d.hdr {
            v.push(Line::Hdr(on));
        }
        for c in [Dial::Preset, Dial::Picture] {
            let n = s.choices(d, c).len();
            if n > 0 {
                v.push(Line::Head(c.name()));
                v.extend((0..n).step_by(4).map(|i| Line::Choice(c, i)));
            }
        }
        let rgb = [Dial::Red, Dial::Green, Dial::Blue];
        if rgb.iter().any(has) {
            v.push(Line::Head("Colours"));
            v.extend(rgb.into_iter().filter(has).map(Line::Slide));
        }
        if rgb.iter().any(has) || has(&Dial::Preset) {
            v.push(Line::Factory);
        }
        let n = s.choices(d, Dial::Input).len();
        if n > 0 {
            v.push(Line::Head("Input"));
            v.extend((0..n).step_by(4).map(|i| Line::Choice(Dial::Input, i)));
        }
        if !d.asked {
            v.push(Line::Note("Asking the monitor what it can do…"));
        } else if !d.levels.keys().any(|k| *k != Dial::White) {
            v.push(Line::Note("It doesn't answer over its cable. Many monitors have a switch for that in their own menu, called DDC/CI. Televisions seldom do."));
        }
        return v;
    }
    if let Some(n) = s.night {
        v.push(Line::Night);
        if n.on {
            v.push(Line::Warmth);
        }
        v.push(Line::Gap);
    }
    for (i, d) in s.list.iter().enumerate() {
        let mut c = vec![Line::Light(i)];
        if d.rates.len() > 1 {
            c.extend((0..d.rates.len()).step_by(ACROSS).map(|k| Line::Rates(i, k)));
        }
        let h = c.iter().map(Line::h).sum::<f32>();
        v.push(Line::Name(i, 46.0 + h + 6.0));
        v.extend(c);
        v.extend([Line::Gap, Line::Gap]);
    }
    v.push(Line::Foot);
    v
}

/// Full and visible height.
pub fn height(st: &Island) -> (f32, f32) {
    let all = lines(st).iter().map(Line::h).sum::<f32>().max(40.0);
    (all, all.min(SOUND_H))
}

/// A monitor on its foot. `k` 1 is 15 wide.
pub fn sign(g: &Gfx, x: f32, y: f32, k: f32, c: Rgb, a: f32) {
    let w = 1.5 * k.max(0.9);
    g.frame_line(Rect::new(x - 7.5 * k, y - 6.6 * k, 15.0 * k, 10.2 * k), 2.4 * k, w, c, a);
    g.line(&[(x, y + 3.8 * k), (x, y + 6.4 * k)], w, c, a);
    g.line(&[(x - 3.4 * k, y + 6.6 * k), (x + 3.4 * k, y + 6.6 * k)], w, c, a);
}

/// A sun whose rays grow with the light.
pub fn sun(g: &Gfx, x: f32, y: f32, k: f32, part: f32, c: Rgb, a: f32) {
    g.dot(x, y, 3.3 * k, c, a);
    let to = (6.6 + 1.8 * part) * k;
    for i in 0..8 {
        let (s, o) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        g.line(&[(x + 5.3 * k * o, y + 5.3 * k * s), (x + to * o, y + to * s)], 1.5 * k.max(0.9), c, a * (0.55 + 0.45 * part));
    }
}

/// A bar to drag from `x` on, `w` wide, with a number behind it.
pub fn bar(g: &mut Gfx, v: &View, r: Rect, part: f32, says: &str, act: impl Fn(f32, f32) -> Act, hits: &mut Vec<Hit>) {
    let cy = r.y + r.h / 2.0;
    let b = Rect::new(r.x, cy - 2.5, r.w - 42.0, 5.0);
    let grab = Rect::new(b.x - 6.0, cy - 12.0, b.w + 12.0, 24.0);
    let b = if hot(v, grab) { Rect::new(b.x, cy - 3.5, b.w, 7.0) } else { b };
    g.fill(b, 4.0, v.pal.fg, 0.16);
    if part > 0.0 {
        g.sweep(Rect { w: (b.w * part).max(b.h), ..b }, 4.0, v.pal.accent, v.pal.second, 1.0);
    }
    g.dot(b.x + b.w * part, cy, 6.0, v.pal.fg, 1.0);
    g.text(says, Font::Small, Rect::new(r.x + r.w - 38.0, r.y, 38.0, r.h), v.pal.fg, 0.7, Align::Right);
    hits.push(Hit { r: grab, act: act(b.x, b.w), swipe: None });
}

fn percent(p: f32) -> String {
    format!("{}%", (p * 100.0).round())
}

/// The row on the open island: brightness, the night light, and the way to the rest.
pub fn row(g: &mut Gfx, v: &View, r: Rect, hits: &mut Vec<Hit>) {
    let (s, cy) = (&v.st.screens, r.y + r.h / 2.0);
    let lit = s.lit(v.cfg.light_all, &v.cfg.display);
    let mut right = r.x + r.w;
    let mut round = |g: &mut Gfx, on: bool, act: Act, hits: &mut Vec<Hit>| {
        let b = Rect::new(right - 32.0, r.y, 32.0, 32.0);
        g.dot(b.centre().0, cy, 15.0, if on { v.pal.accent } else { v.pal.fg }, match (on, hot(v, b)) { (true, h) => if h { 0.34 } else { 0.24 }, (_, true) => 0.22, _ => 0.11 });
        hits.push(Hit { r: b, act, swipe: None });
        right -= 38.0;
        b.centre().0
    };
    let x = round(g, false, Act::Page(Page::Screens), hits);
    sign(g, x, cy, 0.95, v.pal.fg, 0.92);
    if let Some(n) = s.night {
        let x = round(g, n.on, Act::NightLight, hits);
        bulb(g, x, cy, if n.on { v.pal.accent } else { v.pal.fg }, 0.95);
    }
    let end = right;
    match lit.first().and_then(|d| Some((d.id.clone(), d.light()?))) {
        Some((id, p)) => {
            sun(g, r.x + 9.0, cy, 1.0, p, v.pal.fg, 0.95);
            let id = if lit.len() > 1 { String::new() } else { id };
            bar(g, v, Rect::new(r.x + 34.0, r.y, end - r.x - 34.0 - 4.0, r.h), p, &percent(p), |x, w| Act::Dial(id.clone(), Dial::Brightness, x, w), hits);
        }
        None => {
            let b = Rect::new(r.x - 8.0, r.y + 2.0, end - r.x, r.h - 4.0);
            if hot(v, b) {
                g.fill(b, 12.0, v.pal.fg, 0.08);
            }
            let n = s.list.len();
            let t = if n > 1 { format!("{n} displays") } else { s.list.first().map_or(String::new(), |d| d.about()) };
            g.text(&t, Font::Small, Rect::new(r.x, r.y, end - r.x - 12.0, r.h), v.pal.fg, 0.75, Align::Left);
            hits.push(Hit { r: b, act: Act::Page(Page::Screens), swipe: None });
        }
    }
}

/// The night light: a moon with a warm glow beside it.
pub fn bulb(g: &Gfx, x: f32, y: f32, c: Rgb, a: f32) {
    moon(g, x - 1.5, y + 0.5, 5.6, c, a);
    for (dx, dy) in [(5.0, -5.0), (7.4, 0.0)] {
        g.dot(x + dx, y + dy, 1.2, c, a * 0.9);
    }
}

pub fn page(g: &mut Gfx, v: &View, hits: &mut Vec<Hit>) {
    let (r, s) = (v.r, &v.st.screens);
    let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
    let one = s.opened().filter(|_| v.st.page == Page::Screen);
    heading(g, v, one.map_or("Displays", |d| &d.name), w - 28.0, hits);
    let (full, seen) = height(v.st);
    let port = Rect::new(r.x, r.y + 50.0, r.w, seen);
    hits.push(Hit { r: port, act: Act::Nothing, swipe: None });
    g.clip_rect(port, |g| {
        let mut y = port.y - v.scroll;
        for l in lines(v.st) {
            let row = Rect::new(x, y, w, l.h());
            y += row.h;
            let deep = if let Line::Name(_, h) = l { h } else { row.h };
            if row.y + deep <= port.y || row.y >= port.y + port.h {
                continue;
            }
            let mut mine = vec![];
            line(g, v, &l, row, one, &mut mine);
            hits.extend(in_view(mine, port));
        }
    });
    scrollbar(g, v, port, full);
}

fn line(g: &mut Gfx, v: &View, l: &Line, r: Rect, one: Option<&Display>, hits: &mut Vec<Hit>) {
    let (s, fg, cy) = (&v.st.screens, v.pal.fg, r.y + r.h / 2.0);
    match l {
        Line::Gap => {}
        Line::Trial => {
            let Some(t) = &s.trial else { return };
            let b = Rect::new(r.x - 6.0, r.y, r.w + 12.0, r.h - 8.0);
            g.fill(b, 15.0, v.pal.accent, 0.16);
            let (cy, left) = (b.centre().1, (t.until - v.now).max(0.0));
            g.text(&format!("Keep {} Hz?", t.hz), Font::Title, Rect::new(r.x + 8.0, cy - 18.0, 190.0, 18.0), fg, 1.0, Align::Left);
            g.text(&format!("Back to {} Hz in {} s", t.before, left.ceil()), Font::Small, Rect::new(r.x + 8.0, cy + 1.0, 190.0, 16.0), fg, 0.7, Align::Left);
            button(g, v, Rect::new(r.x + r.w - 148.0, cy - 15.0, 68.0, 30.0), "Back", false, Act::KeepRate(false), hits);
            button(g, v, Rect::new(r.x + r.w - 74.0, cy - 15.0, 72.0, 30.0), "Keep", true, Act::KeepRate(true), hits);
        }
        Line::Trouble(t) => g.text(t, Font::Small, Rect { h: 22.0, ..r }, v.pal.accent, 1.0, Align::Left),
        Line::Night => {
            let on = s.night.is_some_and(|n| n.on);
            let b = Rect::new(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 4.0);
            if hot(v, b) {
                g.fill(b, 14.0, fg, 0.08);
            }
            let cy = b.centre().1;
            bulb(g, r.x + 11.0, cy, if on { v.pal.accent } else { fg }, 0.95);
            g.text("Night light", Font::Title, Rect::new(r.x + 34.0, cy - 17.0, 200.0, 18.0), fg, 0.96, Align::Left);
            g.text("Warmer colours for the evening", Font::Small, Rect::new(r.x + 34.0, cy + 1.0, 230.0, 16.0), fg, 0.55, Align::Left);
            switch(g, v, r.x + r.w - 40.0, cy, on);
            hits.push(Hit { r: b, act: Act::NightLight, swipe: None });
        }
        Line::Warmth => {
            let p = s.night.map_or(0.0, |n| n.warmth);
            g.text("Strength", Font::Body, Rect::new(r.x + 34.0, r.y, 70.0, r.h), fg, 0.85, Align::Left);
            bar(g, v, Rect { x: r.x + 108.0, w: r.w - 108.0, ..r }, p, &percent(p), |x, w| Act::Dial(String::new(), Dial::Warmth, x, w), hits);
        }
        Line::Name(i, h) => {
            let d = &s.list[*i];
            g.fill(Rect::new(r.x - 8.0, r.y, r.w + 16.0, *h), 17.0, fg, 0.055);
            let b = Rect::new(r.x - 4.0, r.y + 3.0, r.w + 8.0, r.h - 6.0);
            if hot(v, b) {
                g.fill(b, 14.0, fg, 0.08);
            }
            let cy = b.centre().1;
            sign(g, r.x + 11.0, cy, 1.05, v.pal.accent, 1.0);
            g.text(&d.name, Font::Title, Rect::new(r.x + 34.0, cy - 17.0, r.w - 60.0, 18.0), fg, 0.96, Align::Left);
            g.text(&d.about(), Font::Small, Rect::new(r.x + 34.0, cy + 1.0, r.w - 60.0, 16.0), fg, 0.6, Align::Left);
            let ax = r.x + r.w - 8.0;
            g.path(&[(ax - 2.2, cy - 4.5), (ax + 2.2, cy), (ax - 2.2, cy + 4.5)], 1.7, fg, 0.6);
            hits.push(Hit { r: b, act: Act::Screen(d.id.clone()), swipe: None });
        }
        Line::Light(i) => {
            let d = &s.list[*i];
            let Some(p) = d.light() else {
                return g.text(NO_LIGHT, Font::Small, Rect::new(r.x + 34.0, r.y, r.w - 34.0, r.h), fg, 0.5, Align::Left);
            };
            sun(g, r.x + 11.0, cy, 1.0, p, fg, 0.95);
            bar(g, v, Rect { x: r.x + 36.0, w: r.w - 38.0, ..r }, p, &percent(p), |x, w| Act::Dial(d.id.clone(), Dial::Brightness, x, w), hits);
        }
        Line::Rates(i, from) => {
            let d = &s.list[*i];
            let n = d.rates.len().min(ACROSS);
            let cw = (r.w - 2.0 - 5.0 * (n - 1) as f32) / n as f32;
            for (k, hz) in d.rates.iter().skip(*from).take(ACROSS).enumerate() {
                let b = Rect::new(r.x + (cw + 5.0) * k as f32, r.y + 2.0, cw, 29.0);
                // The unit only where there is room for it.
                let t = if n <= 4 { format!("{hz} Hz") } else { hz.to_string() };
                button(g, v, b, &t, *hz == d.hz, Act::Rate(d.id.clone(), *hz), hits);
            }
        }
        Line::Foot => {
            for (t, at, link) in [("Night light schedule", 0.0, "ms-settings:nightlight"), ("Display settings", r.w / 2.0, "ms-settings:display")] {
                let tw = g.text_width(t, Font::Small) + 4.0;
                let b = Rect::new(if at == 0.0 { r.x } else { r.x + r.w - tw }, r.y + 8.0, tw, 22.0);
                g.text(t, Font::Small, b, if hot(v, b) { fg } else { v.pal.accent }, 1.0, if at == 0.0 { Align::Left } else { Align::Right });
                hits.push(Hit { r: b, act: Act::Link(link), swipe: None });
            }
        }
        Line::Note(t) => g.text_lines(t, Font::Small, Rect { y: r.y + 4.0, h: r.h - 6.0, ..r }, fg, 0.6, Align::Left, true),
        Line::Head(t) => g.text(t, Font::Small, Rect { y: r.y + 8.0, h: 18.0, ..r }, v.pal.accent, 0.95, Align::Left),
        Line::Hdr(on) => {
            let Some(d) = one else { return };
            let b = Rect::new(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
            if hot(v, b) {
                g.fill(b, 12.0, fg, 0.08);
            }
            g.text("HDR", Font::Body, Rect { w: r.w - 60.0, ..r }, fg, 0.9, Align::Left);
            switch(g, v, r.x + r.w - 40.0, cy, *on);
            hits.push(Hit { r: b, act: Act::Hdr(d.id.clone()), swipe: None });
        }
        Line::Slide(k) => {
            let Some((d, l)) = one.and_then(|d| Some((d, d.levels.get(k)?))) else { return };
            let p = if *k == Dial::White { white_part(l.now) } else { l.part() };
            let sx = r.x + 9.0;
            match k {
                Dial::Brightness | Dial::White => sun(g, sx, cy, 1.0, p, fg, 0.95),
                Dial::Contrast => {
                    g.ring(sx, cy, 6.6, 1.0, 1.5, fg, 0.95);
                    g.ring(sx, cy, 3.2, 0.5, 6.4, fg, 0.95);
                }
                Dial::Volume => speaker_in(g, fg, sx - 2.0, cy, p),
                Dial::Red => g.dot(sx, cy, 5.5, Rgb(1.0, 0.36, 0.34), 1.0),
                Dial::Green => g.dot(sx, cy, 5.5, Rgb(0.28, 0.82, 0.42), 1.0),
                _ => g.dot(sx, cy, 5.5, Rgb(0.34, 0.58, 1.0), 1.0),
            }
            g.text(k.name(), Font::Body, Rect::new(r.x + 28.0, r.y, 92.0, r.h), fg, 0.85, Align::Left);
            bar(g, v, Rect { x: r.x + 126.0, w: r.w - 126.0, ..r }, p, &percent(p), |x, w| Act::Dial(d.id.clone(), *k, x, w), hits);
        }
        Line::Choice(k, from) => {
            let Some(d) = one else { return };
            let all = s.choices(d, *k);
            let n = all.len().min(4);
            let cw = (r.w - 6.0 * (n - 1) as f32) / n as f32;
            let now = d.levels.get(k).map(|l| l.now);
            for (i, (c, name)) in all.iter().skip(*from).take(4).enumerate() {
                let sure = *k == Dial::Input && s.sure.is_some_and(|x| x.0 == *c && v.now < x.1);
                let b = Rect::new(r.x + (cw + 6.0) * i as f32, r.y + 1.0, cw, 30.0);
                button(g, v, b, if sure { "Switch?" } else { name }, now == Some(*c) || sure, Act::Choose(d.id.clone(), *k, *c), hits);
            }
        }
        Line::Factory => if let Some(d) = one {
            button(g, v, Rect::new(r.x, r.y + 6.0, 132.0, 28.0), "Factory colours", false, Act::Choose(d.id.clone(), Dial::Factory, 1), hits);
        }
    }
}
