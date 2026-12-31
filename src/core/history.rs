//! How device batteries went, and from that how long they will still last.
use super::device::{Device, Link};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

/// What is kept, in seconds.
const KEEP: i64 = 30 * DAY;
/// A device that hasn't been seen for this long is forgotten.
const FORGET: i64 = 120 * DAY;
pub const DAY: i64 = 86400;
/// Between two readings further apart than this, nobody knows what happened.
const GAP: i64 = 300;
const MOST_POINTS: usize = 3000;
/// A pace counts once it was seen over this many percent and seconds.
const SURE: (f32, f32) = (2.0, 900.0);
/// Older readings count for at most this many percent, so that a pace can change.
const MEMORY: f32 = 25.0;

/// One reading. `cut` when it isn't known how the level got here.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub at: i64,
    pub level: u8,
    pub charging: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// How many seconds of use one percent takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Pace {
    per: f32,
    /// Percent and seconds it was seen over.
    seen: (f32, f32),
}

impl Pace {
    fn learn(&mut self, percent: f32, seconds: f32) {
        let old = self.seen.0.min(MEMORY);
        self.per = (self.per * old + seconds) / (old + percent);
        self.seen = (self.seen.0 + percent, self.seen.1 + seconds);
    }

    fn sure(&self) -> Option<f32> {
        (self.seen.0 >= SURE.0 && self.seen.1 >= SURE.1 && self.per > 0.0).then_some(self.per)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Track {
    points: Vec<Point>,
    drain: Pace,
    fill: Pace,
    /// Level at the last step and seconds of use since. Not exact until a step was seen.
    level: u8,
    used: f32,
    exact: bool,
    charging: bool,
    last: i64,
}

impl Track {
    fn note(&mut self, d: &Device, level: u8, t: i64) {
        let passed = t - self.last;
        let known = self.last > 0 && (0..=GAP).contains(&passed);
        self.last = t;
        let p = Point { at: t, level, charging: d.charging, cut: !known && !self.points.is_empty() };
        let same = |o: &Point| (o.level, o.charging) == (level, d.charging);
        match &mut self.points[..] {
            // The clock was set back.
            [.., b] if b.at > t => self.points.clear(),
            // Of a level that stays, the first and last reading are enough.
            [.., a, b] if !p.cut && !b.cut && same(a) && same(b) => b.at = t,
            _ => self.points.push(p),
        }
        let old = self.points.iter().take_while(|p| p.at < t - KEEP).count().max(self.points.len().saturating_sub(MOST_POINTS));
        self.points.drain(..old);

        if self.charging != d.charging || (!known && self.level != level) {
            (self.charging, self.level, self.used, self.exact) = (d.charging, level, 0.0, false);
            return;
        }
        if known && d.link == Link::On {
            self.used += passed as f32;
        }
        let step = if d.charging { level as i32 - self.level as i32 } else { self.level as i32 - level as i32 };
        // Levels waver by one.
        if step == 0 || step == -1 {
            return;
        }
        if step > 0 && self.exact {
            if d.charging { &mut self.fill } else { &mut self.drain }.learn(step as f32, self.used);
        }
        (self.level, self.used, self.exact) = (level, 0.0, step > 0);
    }

    fn left(&self) -> Option<f32> {
        let (pace, percent) = if self.charging { (self.fill, 100.0 - self.level as f32) } else { (self.drain, self.level as f32) };
        Some((pace.sure()? * percent - self.used).max(0.0)).filter(|_| percent > 0.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    devices: BTreeMap<String, Track>,
}

impl History {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string(self)?)?;
        fs::rename(tmp, path)
    }

    /// Takes a reading of every device, at `t` in Unix seconds.
    pub fn note<'a>(&mut self, all: impl Iterator<Item = &'a Device>, t: i64) {
        for d in all.filter(|d| d.link != Link::Off) {
            if let Some(b) = d.battery {
                self.devices.entry(d.id.clone()).or_default().note(d, b, t);
            }
        }
        self.devices.retain(|_, d| t - d.last < FORGET);
    }

    /// Seconds of use until empty, or until full while charging, once enough was seen.
    pub fn left(&self, d: &Device) -> Option<f32> {
        self.devices.get(&d.id).filter(|t| t.charging == d.charging && d.link != Link::Off)?.left()
    }

    /// Percent an hour of use takes, and the seconds a full battery lasts.
    pub fn usual(&self, id: &str) -> Option<(f32, f32)> {
        let per = self.devices.get(id)?.drain.sure()?;
        Some((3600.0 / per, per * 100.0))
    }

    /// The readings since `from`, in stretches without a break.
    pub fn stretches(&self, id: &str, from: i64) -> Vec<&[Point]> {
        let Some(t) = self.devices.get(id) else { return vec![] };
        let mut v = &t.points[..];
        // The one before belongs to the line that comes in from the left.
        if let Some(i) = v.iter().position(|p| p.at >= from) {
            v = &v[if i > 0 && !v[i].cut { i - 1 } else { i }..];
        } else {
            return vec![];
        }
        let mut out = Vec::new();
        let mut start = 0;
        for i in 1..=v.len() {
            if i == v.len() || v[i].cut {
                out.push(&v[start..i]);
                start = i;
            }
        }
        out
    }
}

/// "35 min", "5 h 20 min", "18 h". No more exact than such a guess can be.
pub fn span(seconds: f32) -> String {
    let m = seconds / 60.0;
    if m < 57.5 {
        return format!("{} min", ((m / 5.0).round() as u32 * 5).max(5));
    }
    let tens = (m / 10.0).round() as u32;
    let (h, rest) = (tens / 6, tens % 6 * 10);
    match h {
        0..=9 if rest > 0 => format!("{h} h {rest} min"),
        0..=9 => format!("{h} h"),
        _ => format!("{} h", (m / 60.0).round()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(level: u8, charging: bool, link: Link) -> Device {
        Device { id: "m".into(), battery: Some(level), charging, link, ..Default::default() }
    }

    /// `per` seconds for each percent, read every 15 seconds.
    fn run(h: &mut History, t: &mut i64, from: u8, to: u8, per: i64, link: Link) {
        let charging = to > from;
        let mut l = from;
        loop {
            for _ in 0..per / 15 {
                *t += 15;
                h.note([dev(l, charging, link)].iter(), *t);
            }
            if l == to {
                break;
            }
            l = if charging { l + 1 } else { l - 1 };
        }
    }

    #[test]
    fn learns_how_long_a_battery_lasts() {
        let (mut h, mut t) = (History::default(), 1_000_000);
        run(&mut h, &mut t, 80, 79, 600, Link::On);
        assert_eq!(h.left(&dev(79, false, Link::On)), None);
        run(&mut h, &mut t, 78, 70, 600, Link::On);
        // Ten minutes for each percent, and 70% nearly used up.
        let l = h.left(&dev(70, false, Link::On)).unwrap();
        assert!((l - 69.0 * 600.0).abs() < 60.0, "{l}");
        let (hour, full) = h.usual("m").unwrap();
        assert!((hour - 6.0).abs() < 0.1 && (full - 60000.0).abs() < 600.0);
        // Asleep it isn't in use.
        for _ in 0..400 {
            t += 15;
            h.note([dev(70, false, Link::Asleep)].iter(), t);
        }
        assert_eq!(h.left(&dev(70, false, Link::Asleep)), Some(l));
        // On the charger there is another pace to learn.
        run(&mut h, &mut t, 70, 80, 60, Link::On);
        assert_eq!(h.left(&dev(80, true, Link::On)), None);
        run(&mut h, &mut t, 81, 90, 60, Link::On);
        assert!((h.left(&dev(90, true, Link::On)).unwrap() - 9.0 * 60.0).abs() < 20.0);
        assert!(h.usual("m").unwrap().0 < 6.1);
    }

    #[test]
    fn a_switched_off_pc_teaches_nothing() {
        let (mut h, mut t) = (History::default(), 1_000_000);
        run(&mut h, &mut t, 80, 76, 600, Link::On);
        let was = h.usual("m");
        t += 50_000;
        run(&mut h, &mut t, 40, 40, 600, Link::On);
        assert_eq!(h.usual("m"), was);
        assert_eq!(h.stretches("m", 0).len(), 2);
        // Coarse levels, as from headsets that count in tens.
        let mut h = History::default();
        for l in [100, 90, 80] {
            for _ in 0..240 {
                t += 15;
                h.note([dev(l, false, Link::On)].iter(), t);
            }
        }
        assert!((h.usual("m").unwrap().0 - 10.0).abs() < 0.1);
    }

    #[test]
    fn keeps_a_month_and_few_points() {
        let (mut h, mut t) = (History::default(), 1_000_000);
        run(&mut h, &mut t, 80, 71, 600, Link::On);
        assert_eq!(h.devices["m"].points.len(), 20);
        assert_eq!(h.stretches("m", t - 1190)[0].len(), 5);
        h.note([Device { id: "x".into(), ..dev(5, false, Link::On) }].iter(), t + KEEP);
        h.note([dev(60, false, Link::On)].iter(), t + KEEP + 60);
        assert_eq!(h.devices["m"].points.len(), 1);
        assert!(h.stretches("m", t + KEEP + 61).is_empty());
        h.note([].iter(), t + KEEP + FORGET + 60);
        assert!(h.devices.is_empty());
        // The clock set back must not leave the future behind.
        h.note([dev(60, false, Link::On)].iter(), 5000);
        h.note([dev(60, false, Link::On)].iter(), 400);
        h.note([dev(60, false, Link::On)].iter(), 415);
        assert_eq!(h.devices["m"].points.len(), 1);
        let s = serde_json::to_string(&h).unwrap();
        assert_eq!(serde_json::from_str::<History>(&s).unwrap(), h);
    }

    #[test]
    fn spans() {
        assert_eq!([30.0, 2000.0, 3599.0, 19000.0, 65000.0, 700_000.0].map(span), ["5 min", "35 min", "1 h", "5 h 20 min", "18 h", "194 h"]);
    }
}
