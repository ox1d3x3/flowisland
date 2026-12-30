/// Linear 0..1 RGB, already lifted so it stays visible on black.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub f32, pub f32, pub f32);

pub const DEFAULT_ACCENT: Rgb = Rgb(0.36, 0.66, 1.0);

impl Rgb {
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Rgb(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2))
    }
    pub fn luma(self) -> f32 {
        0.2126 * self.0 + 0.7152 * self.1 + 0.0722 * self.2
    }
    /// Darkens light colours until they read clearly on white.
    pub fn on_white(self) -> Rgb {
        let k = (0.44 / self.luma().max(0.001)).min(1.0);
        Rgb(self.0 * k, self.1 * k, self.2 * k)
    }
    /// Brightens dark colours until they read clearly on black.
    pub fn readable(self) -> Rgb {
        let max = self.0.max(self.1).max(self.2);
        if max < 0.02 {
            return Rgb(0.8, 0.8, 0.85);
        }
        let k = 1.0 / max;
        let c = Rgb(self.0 * k, self.1 * k, self.2 * k);
        let l = c.luma();
        if l < 0.42 { c.mix(Rgb(1.0, 1.0, 1.0), (0.42 - l) / (1.0 - l)) } else { c }
    }
}

/// The two ends of the interface: text and background.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub fg: Rgb,
    pub bg: Rgb,
    pub accent: Rgb,
    /// 0 is the black theme, 1 is the white theme.
    pub tone: f32,
}

impl Palette {
    pub fn new(accent: Rgb, tone: f32) -> Self {
        let t = tone.clamp(0.0, 1.0);
        let (black, white) = (Rgb(0.0, 0.0, 0.0), Rgb(1.0, 1.0, 1.0));
        Self { fg: white.mix(Rgb(0.05, 0.05, 0.07), t), bg: black.mix(white, t), accent: accent.mix(accent.on_white(), t), tone: t }
    }
    /// A fixed colour such as battery green, adjusted for the background.
    pub fn fix(&self, c: Rgb) -> Rgb {
        c.mix(c.on_white(), self.tone)
    }
    /// Black or white text, whichever reads better on the accent.
    pub fn on_accent(&self) -> Rgb {
        if self.accent.luma() > 0.5 { Rgb(0.0, 0.0, 0.0) } else { Rgb(1.0, 1.0, 1.0) }
    }
}

/// Dominant vivid colour of premultiplied BGRA pixels, or None for grey or empty images.
pub fn dominant(bgra: &[u8]) -> Option<Rgb> {
    let mut bins = [(0f32, 0f32, 0f32, 0f32); 24];
    let step = (bgra.len() / 4 / 4096).max(1);
    let mut total = 0f32;
    for p in bgra.chunks_exact(4).step_by(step) {
        let a = p[3] as f32;
        if a < 128.0 {
            continue;
        }
        let (b, g, r) = (p[0] as f32 / a, p[1] as f32 / a, p[2] as f32 / a);
        let (max, min) = (r.max(g).max(b).min(1.0), r.min(g).min(b));
        let d = max - min;
        total += 1.0;
        if d < 0.12 || max < 0.15 {
            continue;
        }
        let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        let w = d * max;
        let bin = &mut bins[((h * 4.0) as usize).min(23)];
        *bin = (bin.0 + r * w, bin.1 + g * w, bin.2 + b * w, bin.3 + w);
    }
    let best = bins.iter().max_by(|a, b| a.3.total_cmp(&b.3))?;
    if total == 0.0 || best.3 < total * 0.01 {
        return None;
    }
    Some(Rgb(best.0 / best.3, best.1 / best.3, best.2 / best.3).readable())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_colour() {
        let mut px = vec![20u8, 20, 20, 255].repeat(100);
        px.extend([30u8, 30, 200, 255].repeat(60));
        let c = dominant(&px).unwrap();
        assert!(c.0 > c.1 && c.0 > c.2 && c.luma() > 0.4);
    }
    #[test]
    fn both_themes_are_legible() {
        for c in [Rgb(1.0, 0.9, 0.2), Rgb(0.2, 0.3, 1.0), Rgb(1.0, 0.4, 0.3), Rgb(0.8, 0.8, 0.85)] {
            let (b, w) = (Palette::new(c.readable(), 0.0), Palette::new(c.readable(), 1.0));
            assert!(b.accent.luma() > 0.4 && w.accent.luma() <= 0.45);
            assert!((b.fg.luma() - b.bg.luma()).abs() > 0.9 && (w.fg.luma() - w.bg.luma()).abs() > 0.9);
            for p in [b, w] {
                assert!((p.on_accent().luma() - p.accent.luma()).abs() > 0.4);
            }
        }
    }
    #[test]
    fn grey_empty_and_odd_sizes() {
        assert_eq!(dominant(&[]), None);
        assert_eq!(dominant(&[1, 2, 3]), None);
        assert_eq!(dominant(&[90u8, 90, 90, 255].repeat(50)), None);
        assert_eq!(dominant(&[0u8; 400]), None);
        assert!(Rgb(0.0, 0.0, 0.2).readable().luma() > 0.4);
    }
}
