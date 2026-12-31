//! How busy this PC is.
use std::collections::{HashMap, VecDeque};

/// Readings kept for the lines, one a second.
pub const KEEP: usize = 60;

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

#[derive(Default)]
pub struct Stats {
    pub last: VecDeque<Reading>,
}

impl Stats {
    pub fn push(&mut self, r: Reading) {
        if self.last.len() >= KEEP {
            self.last.pop_front();
        }
        self.last.push_back(r);
    }

    pub fn now(&self) -> Option<&Reading> {
        self.last.back()
    }

    /// The most that came in or went out in a second, so that the lines fill their space.
    pub fn most_net(&self) -> f32 {
        self.last.iter().map(|r| r.net.0.max(r.net.1)).fold(20_000.0, f32::max)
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
        for i in 0..100 {
            s.push(Reading { net: (i as f32 * 1000.0, 0.0), ..Default::default() });
        }
        assert_eq!((s.last.len(), s.most_net()), (KEEP, 99_000.0));
    }
}
