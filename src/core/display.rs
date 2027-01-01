//! The displays of this PC and what can be changed about them. No Windows calls.
use std::collections::BTreeMap;

/// What a display can be told. The numbers are those of MCCS, the standard monitors follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dial {
    Brightness,
    Contrast,
    Volume,
    Red,
    Green,
    Blue,
    /// The colour temperatures a monitor has ready.
    Preset,
    /// Picture modes, such as film or games.
    Picture,
    /// The socket whose picture is shown.
    Input,
    /// Puts the colours back to how they left the factory. Can only be set.
    Factory,
    /// How bright ordinary windows are while HDR is on. Kept by Windows, not by the monitor.
    White,
    /// Strength of the night light, the same for all displays.
    Warmth,
}

impl Dial {
    /// What is read from a monitor once its page is opened. Brightness is read from the start.
    pub const MORE: [Dial; 8] = [Dial::Contrast, Dial::Volume, Dial::Preset, Dial::Red, Dial::Green, Dial::Blue, Dial::Picture, Dial::Input];

    /// Its number on the wire, where it has one.
    pub fn code(self) -> Option<u8> {
        Some(match self {
            Dial::Brightness => 0x10,
            Dial::Contrast => 0x12,
            Dial::Volume => 0x62,
            Dial::Red => 0x16,
            Dial::Green => 0x18,
            Dial::Blue => 0x1A,
            Dial::Preset => 0x14,
            Dial::Picture => 0xDC,
            Dial::Input => 0x60,
            Dial::Factory => 0x08,
            Dial::White | Dial::Warmth => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Dial::Brightness => "Brightness",
            Dial::Contrast => "Contrast",
            Dial::Volume => "Volume",
            Dial::Red => "Red",
            Dial::Green => "Green",
            Dial::Blue => "Blue",
            Dial::Preset => "Colour temperature",
            Dial::Picture => "Picture mode",
            Dial::Input => "Input",
            Dial::Factory => "Factory colours",
            Dial::White => "Windows in HDR",
            Dial::Warmth => "Warmth",
        }
    }

    /// The values that have a meaning of their own. A monitor is asked for one when it is chosen,
    /// and those it doesn't take are left out from then on. Its own list would tell, but reading
    /// that list can bring down Windows itself with some monitors (a fault in win32kfull.sys).
    pub fn choices(self) -> &'static [(u32, &'static str)] {
        match self {
            Dial::Preset => &[(1, "sRGB"), (2, "Native"), (4, "5000 K"), (5, "6500 K"), (6, "7500 K"), (8, "9300 K"), (11, "My own")],
            Dial::Picture => &[(0, "Standard"), (1, "Work"), (3, "Film"), (5, "Games")],
            Dial::Input => &[(15, "DisplayPort 1"), (16, "DisplayPort 2"), (17, "HDMI 1"), (18, "HDMI 2"), (27, "USB-C")],
            _ => &[],
        }
    }

    /// Whether it goes from nothing to all, rather than being one of a few.
    pub fn slides(self) -> bool {
        self.choices().is_empty() && self != Dial::Factory
    }

    /// Only the low byte of these counts; some monitors put other things in the high one.
    pub fn clean(self, v: u32) -> u32 {
        if self.slides() { v & 0xFFFF } else { v & 0xFF }
    }
}

/// A value and the highest it can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub now: u32,
    pub most: u32,
}

impl Level {
    pub fn part(self) -> f32 {
        (self.now as f32 / self.most.max(1) as f32).clamp(0.0, 1.0)
    }
    pub fn at(self, part: f32) -> Self {
        Self { now: (part.clamp(0.0, 1.0) * self.most as f32).round() as u32, ..self }
    }
}

/// How bright white windows are in HDR: Windows counts from 80 to 480 nits, in thousandths of 80.
pub const WHITE: (u32, u32) = (1000, 6000);

pub fn white(part: f32) -> u32 {
    WHITE.0 + ((WHITE.1 - WHITE.0) as f32 * part.clamp(0.0, 1.0)).round() as u32
}

pub fn white_part(v: u32) -> f32 {
    (v.saturating_sub(WHITE.0) as f32 / (WHITE.1 - WHITE.0) as f32).clamp(0.0, 1.0)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Display {
    /// Stays the same for this monitor on this socket.
    pub id: String,
    /// What Windows calls the place in its desktop, such as `\\.\DISPLAY1`.
    pub gdi: String,
    pub name: String,
    pub size: (i32, i32),
    pub main: bool,
    pub hz: u32,
    /// What it can do at this size, slowest first.
    pub rates: Vec<u32>,
    pub levels: BTreeMap<Dial, Level>,
    /// Whether HDR is on, where there is any.
    pub hdr: Option<bool>,
    /// `levels` has everything there is, not only the brightness.
    pub asked: bool,
}

impl Display {
    pub fn about(&self) -> String {
        format!("{} × {} · {} Hz{}", self.size.0, self.size.1, self.hz, if self.hdr == Some(true) { " · HDR" } else { "" })
    }
    pub fn light(&self) -> Option<f32> {
        self.levels.get(&Dial::Brightness).map(|l| l.part())
    }
    /// What a kept refresh rate is remembered by.
    pub fn key(&self, hz: u32) -> String {
        format!("{} {}x{} {hz}", self.id, self.size.0, self.size.1)
    }
}

/// A new refresh rate that goes back by itself unless it is kept: the screen may have gone dark.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub id: String,
    pub before: u32,
    pub hz: u32,
    pub until: f64,
}

/// Seconds to say that a new refresh rate works.
pub const TRIAL: f64 = 15.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Night {
    pub on: bool,
    /// 0 is hardly any, 1 the warmest.
    pub warmth: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Displays {
    pub list: Vec<Display>,
    pub night: Option<Night>,
    /// The one whose page is open.
    pub open: String,
    pub trial: Option<Trial>,
    /// An input that was pressed once. Another press switches to it.
    pub sure: Option<(u32, f64)>,
    /// What each display didn't take, by its id.
    pub refused: Vec<(String, Dial, u32)>,
    /// What went wrong with the last thing asked for.
    pub trouble: Option<&'static str>,
    /// When something was last changed here. What was read before that is old.
    pub touched: f64,
}

impl Displays {
    pub fn get(&self, id: &str) -> Option<&Display> {
        self.list.iter().find(|d| d.id == id)
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Display> {
        self.list.iter_mut().find(|d| d.id == id)
    }
    pub fn opened(&self) -> Option<&Display> {
        self.get(&self.open)
    }

    /// Whose brightness the slider on the open island changes: all, or the one the island is on.
    pub fn lit(&self, all: bool, here: &str) -> Vec<&Display> {
        let can = || self.list.iter().filter(|d| d.light().is_some());
        if all {
            return can().collect();
        }
        can().find(|d| d.gdi == here).or_else(|| can().find(|d| d.main)).or_else(|| can().next()).into_iter().collect()
    }

    /// Takes a fresh look over, without what the user is changing right now.
    pub fn take(&mut self, mut list: Vec<Display>, now: f64) {
        let fresh = now - self.touched > 2.0;
        for d in &mut list {
            let Some(old) = self.list.iter().find(|o| o.id == d.id) else { continue };
            if !fresh {
                for (k, l) in &old.levels {
                    d.levels.insert(*k, *l);
                }
            }
            if old.asked && !d.asked {
                for (k, l) in &old.levels {
                    d.levels.entry(*k).or_insert(*l);
                }
                d.asked = true;
            }
        }
        self.list = list;
    }

    /// Those values of a choice that this display hasn't turned down.
    pub fn choices(&self, d: &Display, what: Dial) -> Vec<(u32, String)> {
        let Some(l) = d.levels.get(&what) else { return vec![] };
        let mut v: Vec<(u32, String)> = what.choices().iter().filter(|c| !self.refused.iter().any(|r| r.0 == d.id && r.1 == what && r.2 == c.0)).map(|c| (c.0, c.1.to_string())).collect();
        if !v.iter().any(|c| c.0 == l.now) {
            v.insert(0, (l.now, "As it is".into())); // Something of its own.
        }
        v
    }
}

/// The refresh rates worth a button: each once, without the television twins such as 59 beside 60.
pub fn rates(mut all: Vec<u32>, now: u32) -> Vec<u32> {
    all.push(now);
    all.retain(|h| *h > 1); // 0 and 1 stand for "whatever the hardware likes".
    all.sort_unstable();
    all.dedup();
    let twin = |h: u32| h != now && ((h + 1) % 6 == 0 || (h + 1) % 5 == 0) && all.contains(&(h + 1));
    let fast = all.iter().any(|h| *h >= 48);
    all.iter().copied().filter(|h| !twin(*h) && (*h == now || !fast || *h >= 48)).collect()
}

/// The same monitor in Windows' two ways of writing it: `\\?\DISPLAY#GSM5B09#5&1&0&UID4352#{..}` here
/// and `DISPLAY\GSM5B09\5&1&0&UID4352_0` there.
pub fn same(path: &str, instance: &str) -> bool {
    let mut p = path.trim_start_matches(r"\\?\").split('#');
    let Some(there) = instance.rsplit_once('_').map(|i| i.0) else { return false };
    let mut i = there.split('\\');
    (0..3).all(|_| matches!((p.next(), i.next()), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b)))
}

/// Windows' night light. There is no official way to switch it, so this changes the two values in
/// which Windows itself keeps it, and Windows follows. They are in Bond, Microsoft's format for
/// data: fields with a number and a kind. Everything not known here is kept as it is.
pub mod night {
    #[derive(Clone, Debug, PartialEq)]
    struct Field {
        id: u16,
        kind: u8,
        raw: Vec<u8>,
    }

    const BOOL: u8 = 2;
    const BYTE: u8 = 3;
    const U64: u8 = 6;
    const STRUCT: u8 = 10;
    const LIST: u8 = 11;
    const I8: u8 = 14;
    const I16: u8 = 15;
    const I32: u8 = 16;
    const HEAD: [u8; 4] = [0x43, 0x42, 1, 0];
    /// Kelvin at full strength and at none.
    const WARMEST: f32 = 1200.0;
    const COLDEST: f32 = 6500.0;
    const USUAL: u16 = 4000;

    fn number(b: &[u8], at: &mut usize) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let x = *b.get(*at)?;
            *at += 1;
            v |= ((x & 0x7F) as u64).checked_shl(7 * i)?;
            if x & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }

    fn put(out: &mut Vec<u8>, mut v: u64) {
        while v > 0x7F {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    /// Moves past one value.
    fn skip(b: &[u8], at: &mut usize, kind: u8, deep: u8) -> Option<()> {
        match kind {
            BOOL | BYTE | I8 => *at += 1,
            4..=6 | I16..=17 => { number(b, at)?; }
            7 => *at += 4,
            8 => *at += 8,
            9 | 18 => {
                let n = (number(b, at)? as usize).checked_mul(if kind == 9 { 1 } else { 2 })?;
                *at = at.checked_add(n)?;
            }
            STRUCT => { fields(b, at, deep + 1)?; }
            LIST | 12 => {
                let k = *b.get(*at)?;
                *at += 1;
                let n = number(b, at)?;
                if n > b.len() as u64 {
                    return None;
                }
                for _ in 0..n {
                    skip(b, at, k & 31, deep)?;
                }
            }
            _ => return None,
        }
        (*at <= b.len()).then_some(())
    }

    fn fields(b: &[u8], at: &mut usize, deep: u8) -> Option<Vec<Field>> {
        if deep > 8 {
            return None;
        }
        let mut v = vec![];
        loop {
            let h = *b.get(*at)?;
            *at += 1;
            let kind = h & 31;
            if kind == 0 {
                return Some(v);
            }
            let id = match h >> 5 {
                6 => { *at += 1; *b.get(*at - 1)? as u16 }
                7 => { *at += 2; u16::from_le_bytes([*b.get(*at - 2)?, *b.get(*at - 1)?]) }
                n => n as u16,
            };
            let from = *at;
            skip(b, at, kind, deep)?;
            v.push(Field { id, kind, raw: b[from..*at].to_vec() });
        }
    }

    fn write(v: &[Field]) -> Vec<u8> {
        let mut out = vec![];
        for f in v {
            match f.id {
                0..=5 => out.push((f.id as u8) << 5 | f.kind),
                6..=255 => out.extend([6 << 5 | f.kind, f.id as u8]),
                _ => { out.push(7 << 5 | f.kind); out.extend(f.id.to_le_bytes()); }
            }
            out.extend(&f.raw);
        }
        out.push(0);
        out
    }

    fn find(v: &[Field], id: u16) -> Option<&Field> {
        v.iter().find(|f| f.id == id)
    }

    /// Puts a field in its place, or takes it out.
    fn set(v: &mut Vec<Field>, id: u16, kind: u8, raw: Option<Vec<u8>>) {
        v.retain(|f| f.id != id);
        if let Some(raw) = raw {
            let at = v.iter().position(|f| f.id > id).unwrap_or(v.len());
            v.insert(at, Field { id, kind, raw });
        }
    }

    fn whole(b: &[u8]) -> Option<Vec<Field>> {
        let mut at = HEAD.len();
        (b.get(..at)? == HEAD).then_some(())?;
        let v = fields(b, &mut at, 0)?;
        (at == b.len()).then_some(v)
    }

    /// One of Windows' values: when it was written, and what is in it.
    struct Value {
        outer: Vec<Field>,
        time: u64,
        inner: Vec<Field>,
    }

    fn open(b: &[u8]) -> Option<Value> {
        let outer = whole(b)?;
        let cell = fields(&find(&outer, 1)?.raw, &mut 0, 0)?;
        let time = number(&find(&cell, 0)?.raw, &mut 0)?;
        let data = fields(&find(&cell, 1)?.raw, &mut 0, 0)?;
        let list = &find(&data, 1).filter(|f| f.kind == LIST)?.raw;
        let mut at = 1;
        let n = number(list, &mut at)? as usize;
        let inner = whole(list.get(at..)?)?;
        (list.len() - at == n).then_some(Value { outer, time, inner })
    }

    fn close(mut v: Value, unix: u64) -> Option<Vec<u8>> {
        let body = [&HEAD[..], &write(&v.inner)].concat();
        let mut list = vec![I8];
        put(&mut list, body.len() as u64);
        list.extend(body);
        let mut cell = fields(&find(&v.outer, 1)?.raw, &mut 0, 0)?;
        let mut data = fields(&find(&cell, 1)?.raw, &mut 0, 0)?;
        set(&mut data, 1, LIST, Some(list));
        set(&mut cell, 1, STRUCT, Some(write(&data)));
        // Windows takes back what isn't newer than what it has.
        let mut time = vec![];
        put(&mut time, unix.max(v.time + 2));
        set(&mut cell, 0, U64, Some(time));
        set(&mut v.outer, 1, STRUCT, Some(write(&cell)));
        Some([&HEAD[..], &write(&v.outer)].concat())
    }

    /// What Windows writes where nobody ever used it.
    fn blank(inner: &[u8]) -> Vec<u8> {
        let mut b = vec![0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0, 0x2A, 0x2B, 0x0E, inner.len() as u8 + 4];
        b.extend(HEAD);
        b.extend(inner);
        b.extend([0, 0, 0]);
        b
    }

    pub fn blank_state() -> Vec<u8> {
        blank(&[0xC6, 0x14, 0, 0])
    }

    pub fn blank_settings() -> Vec<u8> {
        // On by hand only, from 21:00 to 7:00 should a schedule be chosen.
        blank(&[0xCA, 0x14, 0x0E, 21, 0, 0xCA, 0x1E, 0x0E, 7, 0, 0xCA, 0x32, 0, 0xCA, 0x3C, 0, 0])
    }

    pub fn is_on(state: &[u8]) -> Option<bool> {
        Some(find(&open(state)?.inner, 0).is_some())
    }

    /// The same value with the light on or off, as if chosen by hand just now.
    pub fn switched(state: &[u8], on: bool, unix: u64) -> Option<Vec<u8>> {
        let mut v = open(state)?;
        set(&mut v.inner, 0, I32, on.then(|| vec![0]));
        set(&mut v.inner, 10, I32, Some(vec![2]));
        let mut t = vec![];
        put(&mut t, (unix + 11_644_473_600) * 10_000_000); // Counted from 1601, in tenths of a microsecond.
        set(&mut v.inner, 20, U64, Some(t));
        close(v, unix)
    }

    pub fn warmth(settings: &[u8]) -> Option<f32> {
        let v = open(settings)?;
        let k = match find(&v.inner, 40) {
            Some(f) => number(&f.raw, &mut 0)? as f32 / 2.0,
            None => USUAL as f32,
        };
        Some(((COLDEST - k) / (COLDEST - WARMEST)).clamp(0.0, 1.0))
    }

    /// `look` while the strength is being changed: without it Windows follows only the next time
    /// the light goes on.
    pub fn warmed(settings: &[u8], part: f32, look: bool, unix: u64) -> Option<Vec<u8>> {
        let mut v = open(settings)?;
        let k = COLDEST - (COLDEST - WARMEST) * part.clamp(0.0, 1.0);
        let mut raw = vec![];
        put(&mut raw, k.round() as u64 * 2);
        set(&mut v.inner, 40, I16, Some(raw));
        set(&mut v.inner, 70, BOOL, look.then(|| vec![1]));
        close(v, unix)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        // As Windows 11 wrote them.
        const OFF: [u8; 38] = [0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xAE, 0x81, 0xD2, 0xA9, 6, 0x2A, 0x2B, 0x0E, 0x10, 0x43, 0x42, 1, 0, 0xC6, 0x14, 0xE6, 0xFD, 0x92, 0xD6, 0xA9, 0x91, 0x81, 0xED, 1, 0, 0, 0, 0];
        const ON: [u8; 43] = [0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xAE, 0x81, 0xD2, 0xA9, 6, 0x2A, 0x2B, 0x0E, 0x15, 0x43, 0x42, 1, 0, 0x10, 0, 0xD0, 0x0A, 2, 0xC6, 0x14, 0xE6, 0xFD, 0x92, 0xD6, 0xA9, 0x91, 0x81, 0xED, 1, 0, 0, 0, 0];
        const FULL: [u8; 67] = [
            0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xFE, 0xCF, 0xEE, 0xA9, 6, 0x2A, 0x2B, 0x0E, 0x2D, 0x43, 0x42, 1, 0, 2, 1, 0xC2, 0x0A, 0, 0xCA, 0x14, 0x0E, 8, 0x2E, 0x0F, 0, 0xCA, 0x1E, 0x0E, 0x0E, 0x2E, 0x1E, 0, 0xCF, 0x28, 0xF8, 0x29,
            0xCA, 0x32, 0x0E, 0x15, 0x2E, 3, 0, 0xCA, 0x3C, 0x0E, 6, 0x2E, 0x14, 0, 0xC2, 0x46, 1, 0, 0, 0, 0,
        ];

        #[test]
        fn switches_as_windows_does() {
            assert_eq!((is_on(&OFF), is_on(&ON)), (Some(false), Some(true)));
            let unix = 1_800_000_000;
            let on = switched(&OFF, true, unix).unwrap();
            assert_eq!((on.len(), is_on(&on)), (43, Some(true)));
            // All but the two times is byte for byte what Windows wrote.
            assert!(on[..10] == ON[..10] && on[15..30] == ON[15..30] && on[39..] == ON[39..]);
            assert_eq!(open(&on).unwrap().time, unix);
            let off = switched(&on, false, unix).unwrap();
            assert_eq!((off.len(), is_on(&off), open(&off).unwrap().time), (41, Some(false), unix + 2));
            assert_eq!(is_on(&switched(&blank_state(), true, unix).unwrap()), Some(true));
        }

        #[test]
        fn changes_only_the_warmth() {
            assert!((warmth(&FULL).unwrap() - (6500.0 - 2684.0) / 5300.0).abs() < 1e-4);
            let a = warmed(&FULL, 0.5, true, 5).unwrap();
            assert_eq!(a.len(), FULL.len());
            assert!(a[..10] == FULL[..10] && a[15..44] == FULL[15..44] && a[46..] == FULL[46..]);
            assert!((warmth(&a).unwrap() - 0.5).abs() < 1e-3);
            let b = warmed(&FULL, 1.0, false, 5).unwrap();
            assert_eq!((b.len(), warmth(&b)), (FULL.len() - 3, Some(1.0)));
            let c = warmed(&blank_settings(), 0.25, false, 5).unwrap();
            assert!((warmth(&blank_settings()).unwrap() - 0.4717).abs() < 1e-3 && (warmth(&c).unwrap() - 0.25).abs() < 1e-3);
        }

        #[test]
        fn leaves_alone_what_it_does_not_know() {
            for n in 0..ON.len() {
                assert_eq!(switched(&ON[..n], false, 9), None);
                let mut b = ON;
                for x in [0u8, 0x7F, 0xFF] {
                    b[n] = x;
                    let _ = (switched(&b, false, 9), warmed(&b, 0.2, true, 9)); // No panic.
                }
            }
            for n in 0..FULL.len() {
                let mut b = FULL;
                b[n] ^= 0xFF;
                let _ = warmed(&b, 0.2, true, 9);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: &str, light: Option<u32>) -> Display {
        Display { id: id.into(), gdi: format!("g{id}"), levels: light.map(|now| (Dial::Brightness, Level { now, most: 100 })).into_iter().collect(), ..Default::default() }
    }

    #[test]
    fn rates_worth_a_button() {
        assert_eq!(rates(vec![240, 60, 59, 120, 119, 60, 144, 24, 23, 30, 239, 100, 165, 1, 0], 240), [60, 100, 120, 144, 165, 240]);
        assert_eq!(rates(vec![60, 59], 59), [59, 60]); // In use, so it has to be there.
        assert_eq!(rates(vec![24, 30, 29], 30), [24, 30]);
        assert_eq!(rates(vec![], 75), [75]);
        assert_eq!(rates(vec![143, 144, 60], 60), [60, 144]);
    }

    #[test]
    fn levels() {
        let l = Level { now: 20, most: 80 };
        assert_eq!((l.part(), l.at(0.5).now, l.at(7.0).now, Level::default().part()), (0.25, 40, 80, 0.0));
        assert_eq!((white(0.0), white(1.0), white_part(3500), white_part(0)), (1000, 6000, 0.5, 0.0));
        assert_eq!((Dial::Input.clean(0x0F11), Dial::Brightness.clean(0x1_0064)), (0x11, 0x64));
    }

    #[test]
    fn the_same_monitor() {
        assert!(same(r"\\?\DISPLAY#BOE0900#4&2a&0&UID8388688#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}", r"DISPLAY\BOE0900\4&2A&0&UID8388688_0"));
        assert!(!same(r"\\?\DISPLAY#BOE0900#4&2a&0&UID8388688#{e}", r"DISPLAY\BOE0900\4&2a&0&UID1_0"));
        assert!(!same("", "") && !same("a", "b_0"));
    }

    #[test]
    fn whose_brightness() {
        let mut s = Displays { list: vec![one("a", None), one("b", Some(10)), one("c", Some(20))], ..Default::default() };
        let ids = |v: Vec<&Display>| v.iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(s.lit(true, "ga")), ["b", "c"]);
        assert_eq!((ids(s.lit(false, "gc")), ids(s.lit(false, "ga"))), (vec!["c".into()], vec!["b".into()]));
        s.list[2].main = true;
        assert_eq!(ids(s.lit(false, "ga")), ["c"]);
    }

    #[test]
    fn an_old_look_does_not_undo_a_change() {
        let mut s = Displays { list: vec![one("a", Some(70))], touched: 10.0, ..Default::default() };
        s.take(vec![one("a", Some(30))], 11.0);
        assert_eq!(s.list[0].light(), Some(0.7));
        s.list[0].levels.insert(Dial::Contrast, Level { now: 1, most: 2 });
        s.list[0].asked = true;
        s.take(vec![one("a", Some(30)), one("b", None)], 13.0);
        assert!(s.list[0].light() == Some(0.3) && s.list[0].asked && s.list[0].levels.len() == 2 && !s.list[1].asked);
    }

    #[test]
    fn choices_that_were_refused_are_gone() {
        let mut s = Displays { list: vec![one("a", None)], ..Default::default() };
        s.list[0].levels.insert(Dial::Picture, Level { now: 0xF0, most: 5 });
        s.refused.push(("a".into(), Dial::Picture, 3));
        let v = s.choices(&s.list[0], Dial::Picture);
        assert_eq!(v.iter().map(|c| c.0).collect::<Vec<_>>(), [0xF0, 0, 1, 5]);
        assert!(s.choices(&s.list[0], Dial::Input).is_empty());
    }
}
