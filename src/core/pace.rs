//! Turns uneven wake-ups into the even steps the monitor really shows.

/// Moments are read from a clock that jitters, while pictures appear once per refresh.
/// Stepping by whole refreshes keeps motion even at 60, 144, 240 Hz or anything else.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    period: f64,
    shown: f64,
}

impl Pace {
    pub fn new(hz: f64) -> Self {
        let mut p = Self { period: 1.0 / 60.0, shown: 0.0 };
        p.refresh(hz);
        p
    }

    /// The island moved to a monitor with another refresh rate.
    pub fn refresh(&mut self, hz: f64) {
        self.period = 1.0 / if (20.0..=2000.0).contains(&hz) { hz } else { 60.0 };
    }

    /// Motion begins now: the first step is one refresh.
    pub fn start(&mut self, now: f64) {
        self.shown = now - self.period;
    }

    /// Seconds to advance the animation by.
    pub fn step(&mut self, now: f64) -> f32 {
        let raw = (now - self.shown).max(0.0);
        let n = (raw / self.period).round();
        let even = n * self.period;
        // Monitors with a variable rate, or one reported wrongly, are followed as they are.
        let dt = if (1.0..=6.0).contains(&n) && (raw - even).abs() < 0.3 * self.period { even } else { raw };
        self.shown += dt;
        // Leans towards the clock, so that rounding never adds up.
        self.shown += (now - self.shown) * 0.05;
        dt as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a second of motion with uneven wake-ups. Gives the steps taken.
    fn play(told: f64, real: f64) -> Vec<f32> {
        let mut p = Pace::new(told);
        p.start(0.0);
        (0..real as usize).map(|i| p.step(i as f64 / real + if i % 3 == 0 { 0.0 } else { 0.15 / real } * (i % 2) as f64)).collect()
    }

    #[test]
    fn even_at_any_refresh_rate() {
        for hz in [30.0, 60.0, 75.0, 120.0, 144.0, 165.0, 240.0, 360.0, 540.0] {
            let s = play(hz, hz);
            assert!(s.iter().all(|d| (d * hz as f32 - 1.0).abs() < 1e-3), "{hz}");
        }
    }

    #[test]
    fn keeps_time_when_the_rate_is_not_as_told() {
        for (told, real) in [(60.0, 120.0), (240.0, 60.0), (59.0, 59.94), (240.0, 143.0), (0.0, 240.0), (f64::NAN, 60.0)] {
            let all: f32 = play(told, real).iter().sum();
            assert!((all - 1.0).abs() < 0.05, "{told} {real}: {all}");
        }
    }

    #[test]
    fn a_missed_refresh_is_caught_up() {
        let mut p = Pace::new(240.0);
        p.start(0.0);
        p.step(0.0);
        assert!((p.step(3.0 / 240.0) * 240.0 - 3.0).abs() < 1e-3);
    }
}
