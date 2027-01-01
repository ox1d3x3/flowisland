//! How busy this PC is.
use std::collections::{HashMap, VecDeque};

/// Seconds the lines show.
pub const SPAN: f64 = 60.0;
/// The lines trail the present by this much, so that the next reading is known before it has to be drawn.
const BEHIND: f64 = 1.3;
/// Readings further apart than this are not joined: nobody looked in between.
const APART: f64 = 5.0;

/// What can stay on the closed island.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Load {
    Cpu,
    Gpu,
    Memory,
    Net,
}

impl Load {
    pub const ALL: [(&'static str, Load); 4] = [("Processor", Load::Cpu), ("Graphics", Load::Gpu), ("Memory", Load::Memory), ("Network", Load::Net)];
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// 0 to 1.
    pub cpu: f32,
    pub gpu: Option<f32>,
    /// Bytes, used and all there is.
    pub memory: (u64, u64),
    pub disk: (u64, u64),
    /// Bytes a second, in and out.
    pub net: (f32, f32),
    /// Seconds since the PC started.
    pub up: u64,
}

impl Reading {
    pub fn memory_part(&self) -> f32 {
        part(self.memory)
    }
}

pub fn part((used, all): (u64, u64)) -> f32 {
    if all == 0 { 0.0 } else { (used as f64 / all as f64) as f32 }
}

#[derive(Clone, Default)]
pub struct Stats {
    last: VecDeque<(f64, Reading)>,
    /// What the page shows: it runs after the newest reading instead of jumping to it.
    pub eased: Reading,
    /// Top of the network's lines.
    pub most: f32,
}

impl Stats {
    pub fn push(&mut self, r: Reading, t: f64) {
        while self.last.front().is_some_and(|f| t - f.0 > SPAN + BEHIND + APART) {
            self.last.pop_front();
        }
        if self.last.back().is_none_or(|b| t - b.0 > APART) {
            self.eased = r;
        }
        self.last.push_back((t, r));
    }

    pub fn now(&self) -> Option<&Reading> {
        self.last.back().map(|l| &l.1)
    }

    /// Whether two readings in a row since `from` are like this.
    pub fn held(&self, from: f64, f: impl Fn(&Reading) -> bool) -> bool {
        let mut before = false;
        self.last.iter().filter(|l| l.0 >= from).any(|l| std::mem::replace(&mut before, f(&l.1)) && before)
    }

    /// Moves the numbers on by `dt` seconds.
    pub fn ease(&mut self, dt: f32) {
        let k = 1.0 - (-dt * 7.0).exp();
        // So that the lines fill their space.
        let most = self.last.iter().map(|r| r.1.net.0.max(r.1.net.1)).fold(20_000.0, f32::max);
        self.most = if self.most < 1.0 { most } else { self.most + (most - self.most) * k };
        let Some(&(_, r)) = self.last.back() else { return };
        let e = &mut self.eased;
        let to = |a: &mut f32, b: f32| *a += (b - *a) * k;
        to(&mut e.cpu, r.cpu);
        to(&mut e.net.0, r.net.0);
        to(&mut e.net.1, r.net.1);
        e.gpu = r.gpu.map(|b| e.gpu.map_or(b, |a| a + (b - a) * k));
        (e.memory, e.disk, e.up) = (r.memory, r.disk, r.up);
    }

    /// One line, in unbroken pieces of (place from left to right, value), both 0 to 1. It glides along
    /// with the time instead of jumping at each reading.
    pub fn line(&self, t: f64, f: impl Fn(&Reading) -> Option<f32>) -> Vec<Vec<(f32, f32)>> {
        let (end, start) = (t - BEHIND, t - BEHIND - SPAN);
        let place = |at: f64| ((at - start) / SPAN) as f32;
        let mut all: Vec<Vec<(f32, f32)>> = vec![];
        let mut before: Option<(f64, f32)> = None;
        for (at, r) in &self.last {
            let Some(v) = f(r) else {
                before = None;
                continue;
            };
            let joined = before.filter(|b| at - b.0 <= APART);
            before = Some((*at, v));
            // Where the line meets an edge of the window between two readings.
            let cut = |b: (f64, f32), edge: f64| (place(edge), b.1 + (v - b.1) * ((edge - b.0) / (at - b.0).max(1e-6)) as f32);
            match joined {
                Some(b) if *at > start && b.0 < end => {
                    if b.0 < start {
                        all.push(vec![cut(b, start)]);
                    }
                    if let Some(l) = all.last_mut() {
                        l.push(if *at > end { cut(b, end) } else { (place(*at), v) });
                    }
                }
                None if (start..end).contains(at) => all.push(vec![(place(*at), v)]),
                _ => {}
            }
        }
        // The next reading is late: hold the last one.
        if let (Some(l), Some(b)) = (all.last_mut(), before.filter(|b| b.0 < end && end - b.0 <= APART)) {
            l.push((1.0, b.1));
        }
        all.retain(|l| l.len() > 1);
        all
    }
}

/// Share of processor time in use, from idle, kernel (with idle) and user time before and now.
pub fn cpu_part(a: (u64, u64, u64), b: (u64, u64, u64)) -> f32 {
    let all = b.1.saturating_sub(a.1) + b.2.saturating_sub(a.2);
    if all == 0 { 0.0 } else { (1.0 - b.0.saturating_sub(a.0) as f32 / all as f32).clamp(0.0, 1.0) }
}

/// Each program has its own share of each part of the graphics card. The busiest part counts, as in Task Manager.
/// Names are like "pid_4_luid_0x0_0xC0DE_phys_0_eng_3_engtype_3D", values in percent.
pub fn gpu_part<'a>(v: impl Iterator<Item = (&'a str, f64)>) -> f32 {
    let mut parts: HashMap<&str, f64> = HashMap::new();
    for (name, x) in v {
        *parts.entry(name.find("luid_").map_or(name, |i| &name[i..])).or_default() += x;
    }
    (parts.into_values().fold(0.0, f64::max) / 100.0).clamp(0.0, 1.0) as f32
}

/// "7.4 GB", in the units Windows shows.
pub fn bytes(n: f64) -> String {
    let (mut n, mut i) = (n.max(0.0), 0);
    while n >= 999.5 && i < 4 {
        n /= 1024.0;
        i += 1;
    }
    let unit = ["B", "KB", "MB", "GB", "TB"][i];
    if i > 0 && n < 9.95 { format!("{n:.1} {unit}") } else { format!("{n:.0} {unit}") }
}

/// "3 days 4 h", "5 h 12 min", "8 min".
pub fn since(s: u64) -> String {
    let (d, h, m) = (s / 86_400, s / 3600 % 24, s / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m} min"),
        (0, h) => format!("{h} h {m} min"),
        (1, h) => format!("1 day {h} h"),
        (d, h) => format!("{d} days {h} h"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares() {
        // Of 200 passed on all cores, 150 were idle.
        assert_eq!(cpu_part((100, 200, 50), (250, 380, 70)), 0.25);
        assert_eq!(cpu_part((1, 1, 1), (1, 1, 1)), 0.0);
        let v = [("pid_1_luid_0x0_0xA_phys_0_eng_0_engtype_3D", 20.0), ("pid_2_luid_0x0_0xA_phys_0_eng_0_engtype_3D", 15.0), ("pid_2_luid_0x0_0xA_phys_0_eng_5_engtype_VideoDecode", 30.0)];
        assert!((gpu_part(v.into_iter()) - 0.35).abs() < 1e-6);
        assert_eq!(gpu_part([].into_iter()), 0.0);
        assert_eq!(part((3, 0)), 0.0);
    }

    #[test]
    fn words() {
        assert_eq!([0.0, 900.0, 2048.0, 1_500_000.0, 17e9, 1e12].map(bytes), ["0 B", "900 B", "2.0 KB", "1.4 MB", "16 GB", "931 GB"]);
        assert_eq!([500, 19_000, 90_000, 280_000].map(since), ["8 min", "5 h 16 min", "1 day 1 h", "3 days 5 h"]);
    }

    #[test]
    fn keeps_a_minute() {
        let mut s = Stats::default();
        for i in 0..200 {
            s.push(Reading { net: (i as f32 * 1000.0, 0.0), ..Default::default() }, i as f64);
        }
        s.ease(0.1);
        assert!(s.last.len() < 70 && s.most == 199_000.0);
        let l = s.line(199.0, |r| Some(r.net.0));
        assert_eq!(l.len(), 1);
        let (a, b) = (l[0][0], l[0][l[0].len() - 1]);
        assert!(a.0.abs() < 1e-4 && (a.1 - 137_700.0).abs() < 10.0, "{a:?}");
        assert!((b.0 - 1.0).abs() < 1e-4 && (b.1 - 197_700.0).abs() < 10.0, "{b:?}");
    }

    #[test]
    fn lines_glide() {
        let mut s = Stats::default();
        for i in 0..20 {
            s.push(Reading { cpu: (i % 5) as f32 / 5.0, ..Default::default() }, i as f64);
        }
        // From one picture to the next every point moves by the same small step, and the end never jumps.
        let mut old = s.line(19.0, |r| Some(r.cpu));
        for i in 1..240 {
            let new = s.line(19.0 + i as f64 / 240.0, |r| Some(r.cpu));
            let (a, b) = (old[0].last().unwrap(), new[0].last().unwrap());
            assert!((new[0][0].0 - old[0][0].0 + 1.0 / 240.0 / 60.0).abs() < 1e-5);
            assert!((b.0 - 1.0).abs() < 1e-5 && (b.1 - a.1).abs() < 0.01, "{a:?} {b:?}");
            old = new;
        }
    }

    #[test]
    fn gaps_stay_open() {
        let mut s = Stats::default();
        for t in [0.0, 1.0, 2.0, 30.0, 31.0, 32.0] {
            s.push(Reading { gpu: (t != 1.0).then_some(0.5), ..Default::default() }, t);
        }
        assert_eq!(s.line(33.0, |r| Some(r.cpu)).len(), 2);
        // One value alone is no line.
        assert_eq!(s.line(33.0, |r| r.gpu).len(), 1);
        assert!(Stats::default().line(5.0, |r| r.gpu).is_empty());
    }

    #[test]
    fn numbers_run_after() {
        let mut s = Stats::default();
        s.push(Reading { cpu: 0.2, gpu: Some(0.1), ..Default::default() }, 0.0);
        s.push(Reading { cpu: 0.8, gpu: None, ..Default::default() }, 1.0);
        assert_eq!(s.eased.cpu, 0.2);
        s.ease(1.0 / 60.0);
        assert!(s.eased.cpu > 0.2 && s.eased.cpu < 0.4 && s.eased.gpu.is_none());
        (0..200).for_each(|_| s.ease(1.0 / 60.0));
        assert!((s.eased.cpu - 0.8).abs() < 1e-3);
    }
}
