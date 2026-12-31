use serde::{Deserialize, Serialize};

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
    /// Brightness as the eye sees it, for comparing text with its background.
    fn seen(self) -> f32 {
        let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2)
    }
    /// Contrast from 1, none, to 21, black on white.
    pub fn contrast(self, o: Rgb) -> f32 {
        let (a, b) = (self.seen(), o.seen());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// Whether dark text reads better on this than white.
    pub fn is_light(self) -> bool {
        self.seen() > 0.179
    }
    /// Moves towards the text colour until it stands out from `bg`.
    fn against(self, bg: Rgb, fg: Rgb) -> Rgb {
        (0..=10).map(|i| self.mix(fg, i as f32 / 10.0)).find(|c| c.contrast(bg) >= 3.0).unwrap_or(fg)
    }
    /// Hue, saturation and value, each 0 to 1.
    pub fn hsv(self) -> [f32; 3] {
        let (max, min) = (self.0.max(self.1).max(self.2), self.0.min(self.1).min(self.2));
        let d = max - min;
        let h = if d <= 0.0 { 0.0 } else if max == self.0 { ((self.1 - self.2) / d).rem_euclid(6.0) } else if max == self.1 { (self.2 - self.0) / d + 2.0 } else { (self.0 - self.1) / d + 4.0 };
        [h / 6.0, if max > 0.0 { d / max } else { 0.0 }, max]
    }
    pub fn from_hsv([h, s, v]: [f32; 3]) -> Rgb {
        let f = |n: f32| {
            let k = (n + h * 6.0).rem_euclid(6.0);
            v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        Rgb(f(5.0), f(3.0), f(1.0))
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
    /// Bars run from the accent into this, and it lights the lower edge. Often the accent itself.
    pub second: Rgb,
    /// 0 is the black theme, 1 is the white theme.
    pub tone: f32,
}

impl Palette {
    #[cfg(test)]
    fn new(accent: Rgb, tone: f32) -> Self {
        Self::over(Rgb(tone, tone, tone), accent, accent, tone)
    }
    /// Text and accents that can be read on `bg`. `tone` is 1 where the text must be dark.
    pub fn over(bg: Rgb, accent: Rgb, second: Rgb, tone: f32) -> Self {
        let t = tone.clamp(0.0, 1.0);
        let fg = Rgb(1.0, 1.0, 1.0).mix(Rgb(0.05, 0.05, 0.07), t);
        let fit = |c: Rgb| c.mix(c.on_white(), t).against(bg, fg);
        Self { fg, bg, accent: fit(accent), second: fit(second), tone: t }
    }
    /// A fixed colour such as battery green, adjusted for the background.
    pub fn fix(&self, c: Rgb) -> Rgb {
        c.mix(c.on_white(), self.tone).against(self.bg, self.fg)
    }
    /// Black or white text, whichever reads better on the accent.
    pub fn on_accent(&self) -> Rgb {
        if self.accent.luma() > 0.5 { Rgb(0.0, 0.0, 0.0) } else { Rgb(1.0, 1.0, 1.0) }
    }
}

/// A colour as it is saved and shown: `#RRGGBB`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Hex(pub u32);

impl Hex {
    pub fn read(s: &str) -> Option<Hex> {
        let s = s.trim().trim_start_matches('#');
        (s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(s, 16).ok().map(Hex))?
    }
    pub fn rgb(self) -> Rgb {
        let f = |n: u32| (self.0 >> n & 255) as f32 / 255.0;
        Rgb(f(16), f(8), f(0))
    }
}

impl From<Rgb> for Hex {
    fn from(c: Rgb) -> Self {
        let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        Hex(f(c.0) << 16 | f(c.1) << 8 | f(c.2))
    }
}
impl From<String> for Hex {
    /// A damaged colour turns black rather than losing every other setting.
    fn from(s: String) -> Self {
        Hex::read(&s).unwrap_or_default()
    }
}
impl From<Hex> for String {
    fn from(h: Hex) -> String {
        h.to_string()
    }
}
impl std::fmt::Display for Hex {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "#{:06X}", self.0)
    }
}

/// A combination of colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix {
    pub back: Hex,
    pub accent: Hex,
    pub second: Hex,
}

const fn mix(back: u32, accent: u32, second: u32) -> Mix {
    Mix { back: Hex(back), accent: Hex(accent), second: Hex(second) }
}

pub const THEMES: [(&str, Mix); 16] = [
    ("Midnight", mix(0x0B1020, 0x6EA8FF, 0xB28DFF)),
    ("Aurora", mix(0x05141A, 0x3EE6A8, 0x4CC9F0)),
    ("Sunset", mix(0x1B0B16, 0xFF8A5C, 0xFF4F9A)),
    ("Neon", mix(0x0D0221, 0xFF3FA4, 0x2DE2E6)),
    ("Ocean", mix(0x04141F, 0x35C6FF, 0x2AF5C8)),
    ("Forest", mix(0x0A1510, 0x7BD88F, 0xD6E264)),
    ("Lavender", mix(0x15111F, 0xC4A7FF, 0xFF9ECF)),
    ("Ember", mix(0x160A06, 0xFFA04A, 0xFF5252)),
    ("Gold", mix(0x110E06, 0xF5C451, 0xFF9E5E)),
    ("Cherry", mix(0x18060C, 0xFF5C7A, 0xFFB08A)),
    ("Graphite", mix(0x17181B, 0xD5DAE3, 0x8FA3BF)),
    ("Matrix", mix(0x000000, 0x4DF58A, 0x14C46A)),
    ("Rose", mix(0xFFF4F7, 0xD6336C, 0xF76707)),
    ("Sky", mix(0xF1F7FF, 0x1F6FEB, 0x0C8599)),
    ("Mint", mix(0xEFFAF5, 0x0B8A5F, 0x1C7ED6)),
    ("Sand", mix(0xFBF6EC, 0xA8620C, 0xC92A2A)),
];

impl Mix {
    /// The text form people can share.
    pub fn code(&self) -> String {
        format!("{} {} {}", self.back, self.accent, self.second)
    }
    /// Finds three colours in a text, in the order `code` writes them.
    pub fn read(s: &str) -> Option<Mix> {
        let mut c = s.split(|c: char| !c.is_ascii_alphanumeric()).filter_map(Hex::read);
        Some(Mix { back: c.next()?, accent: c.next()?, second: c.next()? })
    }
    /// Colours that go together, different for every seed.
    pub fn surprise(seed: u64) -> Mix {
        let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x ^= x >> 27;
            (x >> 40) as f32 / (1u64 << 24) as f32
        };
        let h = next();
        // Neighbours, a third apart, or opposite.
        let away = [0.09, -0.11, 0.33, 0.5][(next() * 4.0) as usize % 4];
        let back = [h, 0.35 + 0.4 * next(), 0.05 + 0.08 * next()];
        let c = |h: f32, s: f32| Hex::from(Rgb::from_hsv([h.rem_euclid(1.0), s, 1.0]));
        Mix { back: Rgb::from_hsv(back).into(), accent: c(h, 0.45 + 0.35 * next()), second: c(h + away, 0.5 + 0.3 * next()) }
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
    fn every_theme_can_be_read() {
        let mut all: Vec<Mix> = THEMES.iter().map(|t| t.1).collect();
        all.extend((0..200).map(Mix::surprise));
        // And whatever someone may pick.
        all.extend([mix(0xFF0000, 0xFF0000, 0x00FF00), mix(0x808080, 0x808080, 0x808080), mix(0xFFFF00, 0xFFFFFF, 0xFFFF00), mix(0, 0, 0)]);
        for m in all {
            let bg = m.back.rgb();
            let p = Palette::over(bg, m.accent.rgb(), m.second.rgb(), bg.is_light() as u8 as f32);
            assert!(p.fg.contrast(bg) >= 4.4, "{m:?}");
            for c in [p.accent, p.second, p.fix(Rgb(1.0, 0.38, 0.36))] {
                assert!(c.contrast(bg) >= 3.0, "{m:?} {c:?}");
            }
        }
        // The colours of the built-in ones are shown as they were chosen.
        for (n, m) in THEMES {
            let bg = m.back.rgb();
            assert_eq!(m.accent.rgb().against(bg, bg), m.accent.rgb(), "{n}");
        }
    }
    #[test]
    fn colours_there_and_back() {
        for n in [0u32, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0x123456, 0xFEDCBA, 0x7F7F7F, 0xFF00FE] {
            assert_eq!(Hex::from(Rgb::from_hsv(Hex(n).rgb().hsv())), Hex(n));
            assert_eq!(Hex::read(&Hex(n).to_string()), Some(Hex(n)));
        }
        assert_eq!(Hex::read("12345"), None);
        assert_eq!(Hex::read("+12345"), None);
        for (_, m) in THEMES {
            assert_eq!(Mix::read(&m.code()), Some(m));
        }
        assert_eq!(Mix::read("mine: 0b1020, #6ea8ff/b28dff!"), Some(THEMES[0].1));
        assert_eq!(Mix::read("#112233 #445566"), None);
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
