//! The music bars: how strong the sound is right now in four ranges, from bass to treble.
//!
//! Each range is two small filters in a row, run on sound thinned out to about 16,000 values a second.
//! That takes far less work than a full spectrum, and four bars couldn't show more.

pub const COUNT: usize = 4;
/// The middle of each range in Hz, and the decibels that music usually has less there than in the bass.
const RANGES: [(f32, f32); COUNT] = [(80.0, 0.0), (310.0, 4.0), (1200.0, 8.0), (4000.0, 13.0)];
const NARROW: f32 = 0.9;
/// From an empty bar to a full one, in decibels.
const SPAN: f32 = 26.0;
/// Quieter than this never fills a bar.
const FLOOR: f32 = -48.0;
/// A range may be this much weaker than the strongest one and still fill its bar. More would show
/// what isn't there: each filter lets a little of its neighbours through.
const APART: f32 = 5.0;
/// How fast a bar gets used to quieter music, in decibels a second.
const EASE: f32 = 4.0;
/// Seconds in which a bar falls to about a third.
const FALL: f32 = 0.13;

#[derive(Clone, Copy, Default)]
struct Filter {
    b: f32,
    a1: f32,
    a2: f32,
    s1: f32,
    s2: f32,
}

impl Filter {
    fn new(hz: f32, q: f32, rate: f32) -> Self {
        let w = std::f32::consts::TAU * hz / rate;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b: alpha / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - alpha) / a0, s1: 0.0, s2: 0.0 }
    }

    #[inline(always)]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b * x + self.s1;
        self.s1 = self.s2 - self.a1 * y;
        self.s2 = -self.b * x - self.a2 * y;
        y
    }
}

pub struct Bands {
    /// Of the thinned out sound.
    rate: f32,
    /// How many values of the original make one.
    thin: usize,
    sum: f32,
    have: usize,
    filters: [[Filter; 2]; COUNT],
    power: [f32; COUNT],
    count: u32,
    /// The strongest each range was lately.
    top: [f32; COUNT],
    pub at: [f32; COUNT],
}

impl Bands {
    pub fn new(rate: u32) -> Self {
        let thin = (rate / 16_000).max(1) as usize;
        let rate = rate as f32 / thin as f32;
        let filters = RANGES.map(|(hz, _)| [Filter::new(hz.min(rate * 0.4), NARROW, rate); 2]);
        Self { rate, thin, sum: 0.0, have: 0, filters, power: [0.0; COUNT], count: 0, top: [FLOOR; COUNT], at: [0.0; COUNT] }
    }

    /// Takes the next sound, with its channels side by side.
    pub fn hear(&mut self, sound: &[f32], channels: usize) {
        let channels = channels.max(1);
        // The first two say enough, also of surround sound.
        let second = usize::from(channels > 1);
        for f in sound.chunks_exact(channels) {
            self.sum += f[0] + f[second];
            self.have += 1;
            if self.have < self.thin {
                continue;
            }
            let x = self.sum / (2 * self.thin) as f32;
            (self.sum, self.have) = (0.0, 0);
            self.count += 1;
            for (f, p) in self.filters.iter_mut().zip(&mut self.power) {
                let y = f[0].run(x);
                let y = f[1].run(y);
                *p += y * y;
            }
        }
    }

    /// Moves the bars on by `dt` seconds with what was heard since the last time.
    pub fn step(&mut self, dt: f32) -> [f32; COUNT] {
        let n = std::mem::take(&mut self.count).max(1) as f32;
        let power = std::mem::take(&mut self.power);
        if !power.iter().all(|p| p.is_finite()) {
            *self = Self::new((self.rate * self.thin as f32) as u32);
            return self.at;
        }
        let mut db = power.map(|p| 10.0 * (p / n + 1e-10).log10());
        db.iter_mut().zip(RANGES).for_each(|(d, r)| *d += r.1);
        for (top, db) in self.top.iter_mut().zip(db) {
            *top = (*top - EASE * dt).max(db).max(FLOOR);
        }
        let most = self.top.iter().copied().fold(FLOOR, f32::max);
        let fall = (-dt / FALL).exp();
        for i in 0..COUNT {
            let full = self.top[i].max(most - APART);
            let to = ((db[i] - full) / SPAN + 1.0).clamp(0.0, 1.0);
            // Up at once, down gently.
            self.at[i] = to.max(self.at[i] * fall);
        }
        // Filters would go on for ever with numbers too small to matter, which are slow to work with.
        for s in self.filters.iter_mut().flatten() {
            if s.s1.abs() + s.s2.abs() < 1e-12 {
                (s.s1, s.s2) = (0.0, 0.0);
            }
        }
        self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(b: &mut Bands, rate: u32, secs: f32, channels: usize, f: impl Fn(f32) -> f32) -> [f32; COUNT] {
        let step = rate as usize / 60;
        let all: Vec<f32> = (0..(secs * rate as f32) as usize).flat_map(|i| vec![f(i as f32 / rate as f32); channels]).collect();
        for part in all.chunks(step * channels) {
            b.hear(part, channels);
            b.step(1.0 / 60.0);
        }
        b.at
    }
    fn tone(hz: f32, loud: f32) -> impl Fn(f32) -> f32 {
        move |t| loud * (std::f32::consts::TAU * hz * t).sin()
    }

    #[test]
    fn each_bar_has_its_own_range() {
        for (rate, channels) in [(44_100, 2), (48_000, 2), (48_000, 8), (96_000, 1), (192_000, 2), (16_000, 1), (8_000, 1)] {
            for (i, (hz, _)) in RANGES.iter().enumerate().take(if rate == 8_000 { 3 } else { 4 }) {
                let at = play(&mut Bands::new(rate), rate, 0.5, channels, tone(*hz, 0.3));
                assert!(at[i] > 0.85, "{rate} {hz}: {at:?}");
                assert!(at.iter().enumerate().all(|(n, a)| n == i || *a < 0.6), "{rate} {hz}: {at:?}");
            }
        }
    }

    #[test]
    fn follows_the_beat() {
        let mut b = Bands::new(48_000);
        assert_eq!(play(&mut b, 48_000, 0.3, 2, |_| 0.0), [0.0; COUNT]);
        // A steady high note, while a drum comes and goes.
        let high = tone(4000.0, 0.05);
        let with = |t: f32| tone(80.0, 0.5)(t) + high(t);
        let on = play(&mut b, 48_000, 0.2, 2, with);
        let off = play(&mut b, 48_000, 0.4, 2, &high);
        assert!(on[0] > 0.9 && off[0] < 0.1 && off[3] > 0.6, "{on:?} {off:?}");
        // Then silence, in which nothing arrives at all.
        for _ in 0..60 {
            b.step(1.0 / 60.0);
        }
        assert!(b.at.iter().all(|a| *a < 0.01));
    }

    #[test]
    fn quiet_music_still_moves_and_noise_does_not() {
        let mut b = Bands::new(48_000);
        assert!(play(&mut b, 48_000, 1.0, 2, tone(310.0, 0.02))[1] > 0.8);
        assert!(play(&mut Bands::new(48_000), 48_000, 1.0, 2, tone(310.0, 0.0002)).iter().all(|a| *a < 0.1));
        b.hear(&[f32::NAN; 96], 2);
        b.step(0.01);
        assert!(play(&mut b, 48_000, 0.3, 2, tone(310.0, 0.3))[1] > 0.8);
    }

    #[test]
    #[ignore = "a measurement: cargo test --release bands -- --ignored --nocapture"]
    fn cost() {
        let mut b = Bands::new(48_000);
        let sound: Vec<f32> = (0..96_000).map(|i| ((i * 7919) % 1000) as f32 / 1000.0 - 0.5).collect();
        let t = std::time::Instant::now();
        for _ in 0..100 {
            for p in sound.chunks(1600) {
                b.hear(p, 2);
                b.step(1.0 / 60.0);
            }
        }
        println!("{:.4}% of one core {:?}", t.elapsed().as_secs_f64(), b.at);
    }
}
