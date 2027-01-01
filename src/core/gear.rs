//! Mice and keyboards whose own settings can be changed: the profile kept in the device, how often it
//! reports, and its DPI.
//!
//! What is offered is what the device tells about itself, and every change is read back. Nothing here
//! can pair, reset or update a device. What the commands mean comes from the projects in NOTICE.md.
use super::battery::{exchange, feature, hidpp, razer_call, Port, Reading, LOGITECH, RAZER};
use super::device::Class;
use super::headset::{Set, State, Topic};

mod asus;
mod keyboards;
mod pulsar;
mod rapoo;

const ASUS: u16 = 0x0b05;
const PULSAR: u16 = 0x3710;
const RAPOO: u16 = 0x24ae;

/// How to speak to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gear {
    /// The Compx chip of ATK, VXE, VGN and many others.
    Compx { vid: u16, pid: u16 },
    /// The number of the device behind its receiver.
    Logitech { device: u8 },
    /// The number each question carries.
    Razer { pid: u16, transaction: u8 },
    Asus { pid: u16 },
    Pulsar { pid: u16 },
    Rapoo { pid: u16 },
    Keyboard { vid: u16, pid: u16 },
}

impl Gear {
    /// Mice and keyboards that are known by their number alone.
    pub fn of(vid: u16, pid: u16) -> Option<Gear> {
        match vid {
            ASUS => asus::model(pid).map(|_| Gear::Asus { pid }),
            PULSAR => pulsar::known(pid).then_some(Gear::Pulsar { pid }),
            RAPOO => rapoo::model(pid).map(|_| Gear::Rapoo { pid }),
            _ => keyboards::of(vid, pid).map(|_| Gear::Keyboard { vid, pid }),
        }
    }

    pub fn class(&self) -> Class {
        if matches!(self, Gear::Keyboard { .. }) { Class::Keyboard } else { Class::Mouse }
    }

    /// Whether this collection of such a device takes the commands.
    pub fn listens_at(&self, page: u16, usage: u16, interface: Option<u8>) -> bool {
        match self {
            Gear::Asus { .. } => page == 0xff01,
            Gear::Pulsar { .. } => interface == Some(3),
            Gear::Rapoo { .. } => page >= 0xff00 && usage == 0x0e,
            Gear::Keyboard { vid, pid } => keyboards::of(*vid, *pid).is_some_and(|k| k.listens_at(page, usage, interface)),
            _ => false,
        }
    }

    /// The battery, or just that it is there, where nothing else can tell.
    pub fn level(&self, p: &mut dyn Port) -> Reading {
        match self {
            Gear::Rapoo { pid } => rapoo::level(p, *pid),
            _ if self.read(p).is_some() => Reading::Present,
            _ => Reading::Silent,
        }
    }

    pub fn vid(&self) -> u16 {
        match self {
            Gear::Compx { vid, .. } | Gear::Keyboard { vid, .. } => *vid,
            Gear::Logitech { .. } => LOGITECH,
            Gear::Razer { .. } => RAZER,
            Gear::Asus { .. } => ASUS,
            Gear::Pulsar { .. } => PULSAR,
            Gear::Rapoo { .. } => RAPOO,
        }
    }

    /// Everything that can be changed, or None without an answer.
    pub fn read(&self, p: &mut dyn Port) -> Option<State> {
        match self {
            Gear::Compx { pid, .. } => compx::read(p, *pid),
            Gear::Logitech { device } => logitech::read(p, *device),
            Gear::Razer { transaction, .. } => razer::read(p, *transaction),
            Gear::Asus { pid } => asus::read(p, *pid),
            Gear::Pulsar { .. } => pulsar::read(p),
            Gear::Rapoo { pid } => rapoo::read(p, *pid),
            Gear::Keyboard { vid, pid } => keyboards::of(*vid, *pid)?.read(p),
        }
    }

    /// Makes one change. False if the device didn't take it.
    pub fn set(&self, p: &mut dyn Port, s: Set) -> bool {
        let Set::Pick(topic, n) = s else { return false };
        match self {
            Gear::Compx { pid, .. } => compx::set(p, *pid, topic, n),
            Gear::Logitech { device } => logitech::set(p, *device, topic, n),
            Gear::Razer { transaction, .. } => razer::set(p, *transaction, topic, n),
            Gear::Asus { pid } => asus::set(p, *pid, topic, n),
            Gear::Pulsar { .. } => pulsar::set(p, topic, n),
            Gear::Rapoo { pid } => rapoo::set(p, *pid, topic, n),
            Gear::Keyboard { vid, pid } => keyboards::of(*vid, *pid).and_then(|k| k.set(p, topic, n)),
        }
        .is_some()
    }

    /// What it says it is, for the report.
    pub fn who(&self, p: &mut dyn Port) -> String {
        match self {
            Gear::Compx { .. } => compx::model(p).map_or("model not told".into(), |m| format!("model {},{}", m.0, m.1)),
            _ => String::new(),
        }
    }
}

/// Reports a second, by the number used for it here.
const RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// Steps for the DPI of the stage in use.
const STEPS: [i32; 4] = [-100, -50, 50, 100];

fn offer_rates(s: &mut State, can: impl Fn(u32) -> bool, now: Option<u32>) {
    let named = |hz: u32| if hz < 1000 { hz.to_string() } else { format!("{}K", hz / 1000) };
    let all = RATES.iter().enumerate().filter(|(_, hz)| can(**hz) || now == Some(**hz)).map(|(i, hz)| (i as u8, named(*hz).into())).collect();
    s.offer_named(Topic::Rate, all, now.and_then(|n| RATES.iter().position(|hz| *hz == n)).map(|i| i as u8));
}

fn offer_steps(s: &mut State) {
    s.offer(Topic::DpiStep, &[(0, "–100"), (1, "–50"), (2, "+50"), (3, "+100")], None);
}

/// Common values for mice without stages of their own.
const COMMON: [u16; 6] = [400, 800, 1200, 1600, 2400, 3200];

fn offer_common(s: &mut State, now: u16, can: impl Fn(u16) -> bool) {
    let mut all: Vec<u16> = COMMON.into_iter().filter(|d| can(*d)).collect();
    if !all.contains(&now) {
        // What is set takes the place of its nearest neighbour.
        match all.iter().enumerate().min_by_key(|(_, d)| d.abs_diff(now)).map(|x| x.0) {
            Some(i) => all[i] = now,
            None => all.push(now),
        }
        all.sort();
    }
    let at = all.iter().position(|d| *d == now).map(|i| i as u8);
    s.offer_named(Topic::Dpi, all.iter().enumerate().map(|(i, d)| (i as u8, d.to_string().into())).collect(), at);
}

/// The number shown on the chosen button.
fn labelled(s: &State, t: Topic, n: u8) -> Option<u16> {
    s.choices.iter().find(|c| c.topic == t)?.options.iter().find(|o| o.0 == n)?.1.parse().ok()
}

mod compx {
    //! 17 bytes that add up to 0x55, and a small memory whose values are stored beside their checksum.
    use super::*;

    const READ: u8 = 0x08;
    const WRITE: u8 = 0x07;
    const PROFILE: u8 = 0x0e;
    const CHOOSE: u8 = 0x0f;
    const MODEL: u8 = 0x10;
    const PROFILES: u8 = 4;
    /// Rate, number of stages, stage in use: each with its check.
    const SYSTEM: u16 = 0;
    const STAGES: u16 = 0x0c;

    pub fn frame(command: u8, address: u16, data: &[u8], len: u8) -> [u8; 17] {
        let mut f = [0; 17];
        (f[0], f[1], f[3], f[4], f[5]) = (8, command, (address >> 8) as u8, address as u8, len);
        f[6..6 + data.len()].copy_from_slice(data);
        f[16] = 0x55u8.wrapping_sub(sum(&f[..16]));
        f
    }

    fn sum(b: &[u8]) -> u8 {
        b.iter().fold(0, |a, x| a.wrapping_add(*x))
    }

    fn pair(v: u8) -> [u8; 2] {
        [v, 0x55u8.wrapping_sub(v)]
    }

    fn unpair(b: &[u8]) -> Option<u8> {
        (b.len() >= 2 && b[0].wrapping_add(b[1]) == 0x55).then(|| b[0])
    }

    /// The firmware misses many questions, so each is asked a few times.
    fn ask(p: &mut dyn Port, f: [u8; 17]) -> Option<Vec<u8>> {
        for _ in 0..5 {
            let same = |a: &[u8]| a.len() >= 17 && a[0] == 8 && a[1] == f[1] && a[2] == 0 && sum(&a[..17]) == 0x55 && (f[1] != READ || a[3..5] == f[3..5] && a[5] >= f[5]);
            if p.listens() {
                if let Some(a) = exchange(p, &f, 17, 180, |a| same(a).then(|| a[6..16].to_vec())) {
                    return Some(a);
                }
                continue;
            }
            // Some receivers only speak in feature reports.
            if !p.set_feature(&f) {
                return None;
            }
            for _ in 0..4 {
                p.pause(50);
                match p.get_feature(8, 17) {
                    // Our own question read back is no answer.
                    Some(a) if a.starts_with(&f) && f[1] != CHOOSE => {}
                    Some(a) if same(&a) => return Some(a[6..16].to_vec()),
                    _ => break,
                }
            }
        }
        None
    }

    fn load(p: &mut dyn Port, address: u16, len: u8) -> Option<Vec<u8>> {
        ask(p, frame(READ, address, &[], len)).map(|a| a[..len as usize].to_vec())
    }

    /// Writes and reads back.
    fn store(p: &mut dyn Port, address: u16, data: &[u8]) -> Option<()> {
        for _ in 0..3 {
            let f = frame(WRITE, address, data, data.len() as u8);
            if !(if p.listens() { p.send(&f) } else { p.set_feature(&f) }) {
                return None;
            }
            p.pause(60);
            if load(p, address, data.len() as u8)? == data {
                return Some(());
            }
        }
        None
    }

    fn profile(p: &mut dyn Port) -> Option<u8> {
        ask(p, frame(PROFILE, 0, &[], 0)).map(|a| a[0]).filter(|n| *n < PROFILES)
    }

    fn choose(p: &mut dyn Port, n: u8) -> Option<()> {
        for _ in 0..4 {
            ask(p, frame(CHOOSE, 0, &[n], 1))?;
            p.pause(170);
            if profile(p)? == n {
                return Some(());
            }
        }
        None
    }

    /// Some models only use new values once their profile is chosen again.
    fn apply(p: &mut dyn Port) -> Option<()> {
        let Some(now) = profile(p) else { return Some(()) };
        let went = choose(p, if now == 0 { 1 } else { 0 });
        let back = choose(p, now).or_else(|| choose(p, now));
        went.and(back)
    }

    pub fn model(p: &mut dyn Port) -> Option<(u8, u8)> {
        ask(p, frame(MODEL, 0, &[], 0)).map(|a| (a[0], a[1]))
    }

    /// How a sensor writes its DPI down.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum Sensor {
        /// Steps of 10, and of 50 above 10,000.
        Fine,
        /// Steps of 50.
        Coarse(u32),
    }

    /// Only models that are known for certain. The others keep their stages, without a number to them.
    fn sensor((c, m): (u8, u8)) -> Option<Sensor> {
        match (c, m) {
            (1, 3 | 21 | 26) | (2, 87 | 115) => Some(Sensor::Fine),
            (2, 83 | 85) => Some(Sensor::Coarse(26_000)),
            (2, 84 | 99) => Some(Sensor::Coarse(18_000)),
            _ => None,
        }
    }

    impl Sensor {
        fn range(self) -> (u32, u32) {
            match self {
                Sensor::Fine => (50, 30_000),
                Sensor::Coarse(most) => (100, most),
            }
        }

        fn decode(self, byte: u8, high: u8) -> u32 {
            let n = ((high >> 2 & 3) as u32) << 8 | byte as u32;
            let dpi = match self {
                Sensor::Fine if high & 2 != 0 => 10_050 + n * 50,
                Sensor::Fine => (n + 1) * 10,
                Sensor::Coarse(_) => (n + 1) * 50,
            };
            if high & 1 != 0 { dpi * 2 } else { dpi }
        }

        fn encode(self, dpi: u32) -> (u8, u8) {
            let (n, more) = match self {
                Sensor::Fine if dpi > 10_000 => ((dpi - 10_050) / 50, 2),
                Sensor::Fine => (dpi / 10 - 1, 0),
                Sensor::Coarse(_) => (dpi / 50 - 1, 0),
            };
            (n as u8, ((n >> 8) as u8 & 3) << 2 | more)
        }

        /// Across and up, or None if the bytes make no sense.
        pub fn stage(self, b: &[u8]) -> Option<(u32, u32)> {
            (b.len() == 4 && sum(b) == 0x55).then(|| (self.decode(b[0], b[2] & 15), self.decode(b[1], b[2] >> 4)))
        }

        pub fn row(self, dpi: u32) -> [u8; 4] {
            let (b, h) = self.encode(dpi);
            let both = h << 4 | h;
            [b, b, both, 0x55u8.wrapping_sub(sum(&[b, b, both]))]
        }
    }

    /// Reports a second a receiver can carry.
    fn fastest(pid: u16) -> u32 {
        match pid {
            0x101a | 0x104d | 0x1085 | 0x10c9 | 0x1216 | 0x133f | 0xf400 | 0xf50b | 0xf58a | 0xf58e => 1000,
            0x11a9 | 0xf505 | 0xf58d => 4000,
            0x1040 | 0x101b | 0x1031 | 0x111a | 0x111b | 0x1159 | 0x115e | 0x11a7 | 0x11c8 | 0x11cd | 0x11ce | 0x11d8 | 0x11d9 | 0x11f4 | 0x11fd | 0x11fe | 0x1278..=0x127b
            | 0x12cc | 0x12e9 | 0x1303 => 8000,
            _ => 0,
        }
    }

    const CODES: [(u8, u32); 7] = [(8, 125), (4, 250), (2, 500), (1, 1000), (0x10, 2000), (0x20, 4000), (0x40, 8000)];

    /// Rate, number of stages and the one in use, if the memory is laid out as expected.
    fn system(p: &mut dyn Port) -> Option<(u32, u8, u8)> {
        let b = load(p, SYSTEM, 6)?;
        let rate = CODES.iter().find(|c| Some(c.0) == unpair(&b))?.1;
        let (n, at) = (unpair(&b[2..])?, unpair(&b[4..])?);
        ((1..=8).contains(&n) && at < n).then_some((rate, n, at))
    }

    pub fn read(p: &mut dyn Port, pid: u16) -> Option<State> {
        let mut s = State::default();
        if let Some(n) = profile(p) {
            s.offer(Topic::Profile, &[(0, "1"), (1, "2"), (2, "3"), (3, "4")], Some(n));
        }
        let Some((rate, count, at)) = system(p) else { return s.has_controls().then_some(s) };
        let kind = model(p).and_then(sensor);
        // A mouse that isn't known for certain may be slower than its receiver.
        let most = match (fastest(pid), kind) {
            (0, _) => rate.max(1000),
            (n, Some(Sensor::Fine)) => n,
            (n, _) => rate.max(1000).min(n),
        };
        offer_rates(&mut s, |hz| hz <= most, Some(rate));
        let rows: Option<Vec<_>> = kind.and_then(|k| (0..count).map(|i| k.stage(&load(p, STAGES + 4 * i as u16, 4)?).filter(|d| d.0 <= 50_000)).collect());
        let names = (0..count).map(|i| (i, rows.as_ref().map_or(format!("Stage {}", i + 1), |r| r[i as usize].0.to_string()).into())).collect();
        s.offer_named(Topic::Dpi, names, Some(at));
        if rows.is_some() {
            offer_steps(&mut s);
        }
        Some(s)
    }

    pub fn set(p: &mut dyn Port, pid: u16, topic: Topic, n: u8) -> Option<()> {
        match topic {
            Topic::Profile if n < PROFILES => {
                choose(p, n)
            }
            Topic::Rate => {
                let hz = *RATES.get(n as usize)?;
                let offered = read(p, pid)?;
                offered.choices.iter().find(|c| c.topic == topic)?.options.iter().find(|o| o.0 == n)?;
                store(p, SYSTEM, &pair(CODES.iter().find(|c| c.1 == hz)?.0))?;
                apply(p)
            }
            Topic::Dpi => {
                let (_, count, _) = system(p)?;
                if n >= count {
                    return None;
                }
                store(p, SYSTEM + 4, &pair(n))?;
                apply(p)
            }
            Topic::DpiStep => {
                let kind = model(p).and_then(sensor)?;
                let (_, _, at) = system(p)?;
                let row = STAGES + 4 * at as u16;
                let (dpi, _) = kind.stage(&load(p, row, 4)?)?;
                let (least, most) = kind.range();
                let to = (dpi as i32 / 50 * 50 + STEPS.get(n as usize)?).clamp(least as i32, most as i32) as u32;
                store(p, row, &kind.row(to))?;
                apply(p)
            }
            _ => None,
        }
    }
}

mod logitech {
    //! HID++ 2.0. The mouse says itself what it has.
    use super::*;

    const DPI: u16 = 0x2201;
    /// Of newer gaming mice, with an axis and a lift-off height more.
    const DPI_TWO: u16 = 0x2202;
    const TWO_AXES: u8 = 1;
    const LIFT: u8 = 2;
    const RATE: u16 = 0x8060;
    const FAST: u16 = 0x8061;
    const ONBOARD: u16 = 0x8100;
    /// The settings come from here and last until the mouse is switched off.
    const CUSTOM: u8 = 0xff;

    /// Every value the sensor can do, from the packed list: single ones, or "from, step, to".
    pub fn values(b: &[u8]) -> Vec<u16> {
        let words: Vec<u16> = b.chunks_exact(2).map(|w| u16::from_be_bytes([w[0], w[1]])).take_while(|w| *w != 0).collect();
        let mut out: Vec<u16> = Vec::new();
        let mut i = 0;
        while i < words.len() {
            match (words[i] >> 13 == 7, out.last().copied(), words.get(i + 1)) {
                (true, Some(from), Some(to)) => {
                    let step = (words[i] & 0x1fff).max(1);
                    out.extend((from..=*to).step_by(step as usize).skip(1));
                    i += 1;
                }
                (true, ..) => {}
                _ => out.push(words[i]),
            }
            i += 1;
        }
        out
    }

    /// Where the DPI is kept: the feature's place, and whether it is the newer one.
    struct Dots {
        f: u8,
        two: bool,
    }

    impl Dots {
        fn find(p: &mut dyn Port, d: u8) -> Option<Dots> {
            match feature(p, d, DPI_TWO) {
                Some(f) => Some(Dots { f, two: true }),
                None => feature(p, d, DPI).map(|f| Dots { f, two: false }),
            }
        }

        fn can(&self, p: &mut dyn Port, d: u8) -> Vec<u16> {
            if !self.two {
                return hidpp(p, d, self.f, 1, &[0]).map(|a| values(&a[1..])).unwrap_or_default();
            }
            let mut all = Vec::new();
            for page in 0..16 {
                match hidpp(p, d, self.f, 2, &[0, 0, page]) {
                    Some(a) if a.len() >= 16 && a[..3] == [0, 0, page] => all.extend_from_slice(&a[3..16]),
                    _ => return vec![],
                }
                if all.chunks_exact(2).any(|w| w == [0, 0]) {
                    break;
                }
            }
            values(&all)
        }

        fn now(&self, p: &mut dyn Port, d: u8) -> Option<u16> {
            let a = hidpp(p, d, self.f, if self.two { 5 } else { 2 }, &[0])?;
            Some(u16::from_be_bytes([a[1], a[2]])).filter(|n| *n > 0)
        }

        fn put(&self, p: &mut dyn Port, d: u8, to: u16) -> Option<()> {
            let b = to.to_be_bytes();
            if self.two {
                // One order holds both axes and the height. What the mouse can't do has to stay zero,
                // and the height as it is.
                let can = hidpp(p, d, self.f, 1, &[0])?[2];
                let height = if can & LIFT != 0 { *hidpp(p, d, self.f, 5, &[0])?.get(9)? } else { 0 };
                let up = if can & TWO_AXES != 0 { b } else { [0, 0] };
                hidpp(p, d, self.f, 6, &[0, b[0], b[1], up[0], up[1], height])?;
            } else {
                hidpp(p, d, self.f, 3, &[0, b[0], b[1]])?;
            }
            (self.now(p, d)? == to).then_some(())
        }
    }

    /// The numbers of the profiles that are switched on in the mouse.
    fn profiles(p: &mut dyn Port, d: u8, f: u8) -> Vec<u8> {
        let most = hidpp(p, d, f, 0, &[]).and_then(|a| a.get(3).copied()).unwrap_or(0).min(5);
        let Some(list) = hidpp(p, d, f, 5, &[0, 0, 0, 0]) else { return vec![] };
        list.chunks_exact(4).take(most as usize).take_while(|e| e[0] != 0xff).filter(|e| e[0] == 0 && e[2] == 1).map(|e| e[1]).collect()
    }

    fn rate(p: &mut dyn Port, d: u8) -> Option<(Vec<u32>, u32)> {
        if let Some(f) = feature(p, d, FAST) {
            let mask = hidpp(p, d, f, 1, &[])?[1];
            let now = hidpp(p, d, f, 2, &[(d != 0xff) as u8, 0, 0])?[0];
            return Some((RATES.iter().enumerate().filter(|(i, _)| mask & 1 << i != 0).map(|r| *r.1).collect(), *RATES.get(now as usize)?));
        }
        let f = feature(p, d, RATE)?;
        let mask = hidpp(p, d, f, 0, &[])?[0];
        let now = hidpp(p, d, f, 1, &[])?[0];
        let hz = |ms: u8| 1000 / ms as u32;
        Some(([1, 2, 4, 8].into_iter().filter(|ms| mask & 1 << (ms - 1) != 0).map(hz).collect(), (now > 0).then(|| hz(now))?))
    }

    pub fn read(p: &mut dyn Port, d: u8) -> Option<State> {
        let mut s = State::default();
        if let Some(f) = feature(p, d, ONBOARD) {
            let mode = hidpp(p, d, f, 2, &[])?[0];
            let all = profiles(p, d, f);
            if !all.is_empty() {
                let now = if mode == 1 { hidpp(p, d, f, 4, &[]).map(|a| a[1]) } else { Some(CUSTOM) };
                let mut names: Vec<(u8, std::borrow::Cow<'static, str>)> = all.iter().map(|n| (*n, n.to_string().into())).collect();
                names.push((CUSTOM, "Custom".into()));
                s.offer_named(Topic::Profile, names, now);
            }
        }
        if let Some((all, now)) = rate(p, d) {
            offer_rates(&mut s, |hz| all.contains(&hz), Some(now));
        }
        if let Some(dots) = Dots::find(p, d) {
            let can = dots.can(p, d);
            if let Some(now) = dots.now(p, d) {
                offer_common(&mut s, now, |v| can.contains(&v));
                offer_steps(&mut s);
            }
        }
        s.has_controls().then_some(s)
    }

    /// In a mouse with profiles, rate and DPI belong to the profile. "Custom" takes them from here.
    fn take_over(p: &mut dyn Port, d: u8) -> Option<()> {
        let Some(f) = feature(p, d, ONBOARD) else { return Some(()) };
        if hidpp(p, d, f, 2, &[])?[0] != 2 {
            hidpp(p, d, f, 1, &[2, 0, 0])?;
        }
        Some(())
    }

    pub fn set(p: &mut dyn Port, d: u8, topic: Topic, n: u8) -> Option<()> {
        match topic {
            Topic::Profile if n == CUSTOM => take_over(p, d),
            Topic::Profile => {
                let f = feature(p, d, ONBOARD)?;
                if !profiles(p, d, f).contains(&n) {
                    return None;
                }
                hidpp(p, d, f, 1, &[1, 0, 0])?;
                hidpp(p, d, f, 3, &[0, n, 0]).map(|_| ())
            }
            Topic::Rate => {
                let hz = *RATES.get(n as usize)?;
                if !rate(p, d)?.0.contains(&hz) {
                    return None;
                }
                take_over(p, d)?;
                match feature(p, d, FAST) {
                    Some(f) => hidpp(p, d, f, 3, &[n, 0, 0])?,
                    None => {
                        let f = feature(p, d, RATE)?;
                        hidpp(p, d, f, 2, &[(1000 / hz) as u8, 0, 0])?
                    }
                };
                (rate(p, d)?.1 == hz).then_some(())
            }
            Topic::Dpi | Topic::DpiStep => {
                let dots = Dots::find(p, d)?;
                let can = dots.can(p, d);
                let to = if topic == Topic::Dpi {
                    labelled(&read(p, d)?, topic, n)?
                } else {
                    let want = dots.now(p, d)? as i32 + STEPS.get(n as usize)?;
                    *can.iter().min_by_key(|v| (**v as i32 - want).abs())?
                };
                if !can.contains(&to) {
                    return None;
                }
                take_over(p, d)?;
                dots.put(p, d, to)
            }
            _ => None,
        }
    }
}

mod razer {
    //! One 90-byte report for everything. DPI and rate are kept in the mouse.
    use super::*;

    const RATE: u8 = 0x05;
    const DPI: u8 = 0x05;
    const ASK: u8 = 0x80;
    /// Kept when the mouse is switched off.
    const KEEP: u8 = 1;

    fn dpi(p: &mut dyn Port, t: u8) -> Option<u16> {
        let a = razer_call(p, t, 4, DPI | ASK, &[KEEP, 0, 0, 0, 0, 0, 0])?;
        Some(u16::from_be_bytes([a[1], a[2]])).filter(|d| (50..=45_000).contains(d))
    }

    fn rate(p: &mut dyn Port, t: u8) -> Option<u32> {
        let a = razer_call(p, t, 0, RATE | ASK, &[0])?;
        matches!(a[0], 1 | 2 | 8).then(|| 1000 / a[0] as u32)
    }

    pub fn read(p: &mut dyn Port, t: u8) -> Option<State> {
        let mut s = State::default();
        if let Some(hz) = rate(p, t) {
            offer_rates(&mut s, |r| [125, 500, 1000].contains(&r), Some(hz));
        }
        if let Some(d) = dpi(p, t) {
            offer_common(&mut s, d, |_| true);
            offer_steps(&mut s);
        }
        s.has_controls().then_some(s)
    }

    pub fn set(p: &mut dyn Port, t: u8, topic: Topic, n: u8) -> Option<()> {
        match topic {
            Topic::Rate => {
                let hz = *RATES.get(n as usize)?;
                if ![125, 500, 1000].contains(&hz) || rate(p, t).is_none() {
                    return None;
                }
                razer_call(p, t, 0, RATE, &[(1000 / hz) as u8])?;
                (rate(p, t)? == hz).then_some(())
            }
            Topic::Dpi | Topic::DpiStep => {
                let now = dpi(p, t)?;
                let to = if topic == Topic::Dpi { labelled(&read(p, t)?, topic, n)? } else { (now as i32 / 50 * 50 + STEPS.get(n as usize)?).max(100) as u16 };
                let b = to.to_be_bytes();
                razer_call(p, t, 4, DPI, &[KEEP, b[0], b[1], b[0], b[1], 0, 0])?;
                (dpi(p, t)? == to).then_some(())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A mouse with a memory, as its answers show it. `deaf` counts the questions it misses.
    struct Mouse {
        memory: [Vec<u8>; 4],
        at: u8,
        model: (u8, u8),
        out: VecDeque<Vec<u8>>,
        deaf: u32,
        seen: Vec<u8>,
        /// Speaks in feature reports only.
        mute: bool,
        last: Vec<u8>,
    }
    impl Mouse {
        fn new(model: (u8, u8)) -> Self {
            let mut m = vec![0u8; 256];
            m[..6].copy_from_slice(&[1, 0x54, 3, 0x52, 1, 0x54]);
            for (i, d) in [400, 1600, 12_000].into_iter().enumerate() {
                m[12 + 4 * i..16 + 4 * i].copy_from_slice(&compx::Sensor::Fine.row(d));
            }
            Mouse { memory: [m.clone(), m.clone(), m.clone(), m], at: 0, model, out: VecDeque::new(), deaf: 0, seen: vec![], mute: false, last: vec![] }
        }
    }
    impl Port for Mouse {
        fn send(&mut self, f: &[u8]) -> bool {
            assert!(f.len() == 17 && f.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0x55);
            self.seen.push(f[1]);
            self.deaf = (self.deaf + 1) % 3;
            if self.deaf == 0 {
                return true;
            }
            let (a, n) = (f[4] as usize, f[5] as usize);
            let m = &mut self.memory[self.at as usize];
            let r = match f[1] {
                8 => compx::frame(8, a as u16, &m[a..a + n], n as u8),
                7 => { m[a..a + n].copy_from_slice(&f[6..6 + n]); return true }
                0x0e => compx::frame(0x0e, 0, &[self.at], 1),
                0x0f => { self.at = f[6]; compx::frame(0x0f, 0, &[self.at], 1) }
                0x10 => compx::frame(0x10, 0, &[self.model.0, self.model.1], 2),
                c => panic!("command {c}"),
            };
            self.out.extend([vec![8, 4, 0, 0, 0, 2, 80], r.to_vec()]); // Another program's answer first.
            true
        }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.out.pop_front() }
        fn listens(&self) -> bool { !self.mute }
        fn set_feature(&mut self, f: &[u8]) -> bool {
            self.out.clear();
            self.last = f.to_vec();
            self.mute && self.send(f)
        }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> {
            Some(self.out.pop_back().unwrap_or(self.last.clone()))
        }
        fn pause(&mut self, _: u32) {}
    }

    fn shown(s: &State, t: Topic) -> (Vec<String>, Option<u8>) {
        let c = s.choices.iter().find(|c| c.topic == t).unwrap();
        (c.options.iter().map(|o| o.1.to_string()).collect(), c.now)
    }

    #[test]
    fn atk() {
        [false, true].into_iter().for_each(atk_speaking);
    }

    fn atk_speaking(mute: bool) {
        let g = Gear::Compx { vid: 0x373b, pid: 0x11d9 };
        let mut m = Mouse { mute, ..Mouse::new((1, 21)) };
        let s = g.read(&mut m).unwrap();
        assert_eq!(shown(&s, Topic::Profile), (["1", "2", "3", "4"].map(String::from).to_vec(), Some(0)));
        assert_eq!(shown(&s, Topic::Rate), (["125", "250", "500", "1K", "2K", "4K", "8K"].map(String::from).to_vec(), Some(3)));
        assert_eq!(shown(&s, Topic::Dpi), (["400", "1600", "12000"].map(String::from).to_vec(), Some(1)));
        assert!(g.set(&mut m, Set::Pick(Topic::Profile, 2)) && m.at == 2);
        assert!(g.set(&mut m, Set::Pick(Topic::Rate, 5)) && m.at == 2 && m.memory[2][..2] == [0x20, 0x35]);
        assert!(g.set(&mut m, Set::Pick(Topic::Dpi, 0)) && g.set(&mut m, Set::Pick(Topic::DpiStep, 3)));
        assert_eq!(shown(&g.read(&mut m).unwrap(), Topic::Dpi), (["500", "1600", "12000"].map(String::from).to_vec(), Some(0)));
        // The other profiles keep theirs.
        assert!(m.memory[0][..2] == [1, 0x54] && m.memory[1][12..16] == compx::Sensor::Fine.row(400));
        assert!(m.seen.iter().all(|c| [7, 8, 14, 15, 16].contains(c)));
        for (t, n) in [(Topic::Profile, 4), (Topic::Rate, 7), (Topic::Dpi, 3), (Topic::DpiStep, 4), (Topic::Noise, 0)] {
            assert!(!g.set(&mut m, Set::Pick(t, n)));
        }
    }

    #[test]
    fn unknown_mice_are_not_guessed() {
        let mut m = Mouse::new((9, 9));
        let g = Gear::Compx { vid: 0x3554, pid: 0x11d9 };
        let s = g.read(&mut m).unwrap();
        assert_eq!(shown(&s, Topic::Dpi).0, ["Stage 1", "Stage 2", "Stage 3"]);
        assert_eq!(shown(&s, Topic::Rate).0, ["125", "250", "500", "1K"]);
        assert!(!g.set(&mut m, Set::Pick(Topic::DpiStep, 1)) && !g.set(&mut m, Set::Pick(Topic::Rate, 6)));
        // A memory laid out in another way: only the profiles.
        m.memory[0][1] = 0;
        assert_eq!(g.read(&mut m).unwrap().choices.len(), 1);
        assert!(!g.set(&mut m, Set::Pick(Topic::Dpi, 1)));
    }

    #[test]
    fn dpi_codes() {
        use compx::Sensor::*;
        for d in (50..=10_000).step_by(10).chain((10_050..=30_000).step_by(50)) {
            assert_eq!(Fine.stage(&Fine.row(d)), Some((d, d)));
        }
        for d in (100..=26_000).step_by(50) {
            assert_eq!(Coarse(26_000).stage(&Coarse(26_000).row(d)), Some((d, d)));
        }
        assert_eq!(Fine.row(800), [0x4f, 0x4f, 0, 0xb7]);
        assert_eq!(Fine.stage(&[1, 2, 3, 4]), None);
    }

    /// Answers as a mouse with two profiles, a list of rates and a range of DPI.
    struct Logi {
        mode: u8,
        profile: u8,
        ms: u8,
        dpi: u16,
        two: bool,
        out: VecDeque<Vec<u8>>,
    }
    impl Port for Logi {
        fn send(&mut self, f: &[u8]) -> bool {
            let (index, call, a) = (f[2], f[3] >> 4, &f[4..]);
            let r: Vec<u8> = match (index, call) {
                (0, 0) => vec![match [a[0], a[1]] { [0x22, 1] if !self.two => 5, [0x22, 2] if self.two => 8, [0x80, 0x60] => 6, [0x81, 0] => 7, _ => 0 }, 0, 0],
                (5, 1) => vec![0, 0, 100, 0xe0, 50, 0x64, 0x32, 0, 0],
                (5, 2) => [&[0][..], &self.dpi.to_be_bytes()[..], &[3, 32][..]].concat(),
                (5, 3) => { self.dpi = u16::from_be_bytes([a[1], a[2]]); vec![0, 0, 0] }
                (8, 1) => vec![0, 5, 0x03, 0],
                (8, 2) if a[2] == 0 => vec![0, 0, 0, 0, 100, 0xe0, 50, 0x07, 0xd0, 0xe0, 100, 0x27, 0x10, 0xe0, 200, 0xac],
                (8, 2) => vec![0, 0, 1, 0x44, 0, 0],
                (8, 5) => [&[0][..], &self.dpi.to_be_bytes()[..], &[3, 32, 3, 32, 3, 32, 2][..]].concat(),
                (8, 6) => { assert_eq!((a[1..3].to_vec(), a[5]), (a[3..5].to_vec(), 2)); self.dpi = u16::from_be_bytes([a[1], a[2]]); vec![0, 0, 0] }
                (6, 0) => vec![0x8b, 0, 0],
                (6, 1) => vec![self.ms, 0, 0],
                (6, 2) if self.mode == 1 => return { self.out.push_back(vec![0x11, f[1], 0xff, f[2], f[3], 2, 0]); true },
                (6, 2) => { self.ms = a[0]; vec![0, 0, 0] }
                (7, 0) => vec![1, 2, 1, 5, 1],
                (7, 1) => { self.mode = a[0]; vec![0, 0, 0] }
                (7, 2) => vec![self.mode, 0, 0],
                (7, 3) => { self.profile = a[1]; vec![0, 0, 0] }
                (7, 4) => vec![0, self.profile, 0],
                (7, 5) => vec![0, 1, 1, 0, 0, 2, 1, 0, 0, 3, 0, 0, 0xff, 0xff, 0xff, 0xff],
                x => panic!("{x:?}"),
            };
            let mut o = vec![0x11, f[1], f[2], f[3]];
            o.extend(r);
            o.resize(20, 0);
            self.out.push_back(o);
            true
        }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.out.pop_front() }
        fn set_feature(&mut self, _: &[u8]) -> bool { false }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { None }
        fn pause(&mut self, _: u32) {}
    }

    #[test]
    fn logitech() {
        let g = Gear::Logitech { device: 1 };
        let mut m = Logi { mode: 1, profile: 1, ms: 1, dpi: 1600, two: false, out: VecDeque::new() };
        let s = g.read(&mut m).unwrap();
        assert_eq!(shown(&s, Topic::Profile), (["1", "2", "Custom"].map(String::from).to_vec(), Some(1)));
        assert_eq!(shown(&s, Topic::Rate), (["125", "250", "500", "1K"].map(String::from).to_vec(), Some(3)));
        assert_eq!(shown(&s, Topic::Dpi).0, ["400", "800", "1200", "1600", "2400", "3200"]);
        assert!(g.set(&mut m, Set::Pick(Topic::Rate, 2)) && (m.mode, m.ms) == (2, 2));
        assert!(g.set(&mut m, Set::Pick(Topic::Dpi, 1)) && m.dpi == 800);
        assert!(g.set(&mut m, Set::Pick(Topic::DpiStep, 2)) && m.dpi == 850);
        let s = g.read(&mut m).unwrap();
        assert_eq!((shown(&s, Topic::Profile).1, shown(&s, Topic::Dpi).0[1].as_str()), (Some(0xff), "850"));
        assert!(g.set(&mut m, Set::Pick(Topic::Profile, 2)) && (m.mode, m.profile) == (1, 2));
        assert!(!g.set(&mut m, Set::Pick(Topic::Profile, 3)) && !g.set(&mut m, Set::Pick(Topic::Rate, 6)));
        // A newer one, whose list goes over two answers.
        let mut m = Logi { two: true, mode: 1, dpi: 1600, ..m };
        assert_eq!(shown(&g.read(&mut m).unwrap(), Topic::Dpi).0, ["400", "800", "1200", "1600", "2400", "3200"]);
        assert!(g.set(&mut m, Set::Pick(Topic::Dpi, 5)) && (m.mode, m.dpi) == (2, 3200) && g.set(&mut m, Set::Pick(Topic::DpiStep, 3)) && m.dpi == 3300);
        assert_eq!(logitech::values(&[1, 144, 3, 32, 6, 64, 0, 0]), [400, 800, 1600]);
    }

    /// A Keris Wireless AimPoint, or a Gladius II with its two values.
    struct Rog {
        n: usize,
        both: bool,
        dpi: Vec<[u16; 4]>,
        rate: u16,
        at: u8,
        saved: u32,
        asleep: bool,
        out: VecDeque<Vec<u8>>,
    }
    impl Port for Rog {
        fn send(&mut self, f: &[u8]) -> bool {
            assert!(f.len() == 65 && f[0] == 0);
            let mut a = vec![0u8; 64];
            a[..2].copy_from_slice(&f[1..3]);
            let words = |a: &mut Vec<u8>, w: &[u16]| for (i, w) in w.iter().enumerate() { a[4 + 2 * i..6 + 2 * i].copy_from_slice(&w.to_le_bytes()) };
            match (&f[1..3], f[3]) {
                _ if self.asleep => {}
                ([0x12, 0], _) => (a[10], a[11]) = (self.at, 2),
                ([0x12, 4], 2) => { assert!(self.both); let d = self.dpi[self.at as usize]; words(&mut a, &[d[0], d[0], d[1], d[1], d[2], d[2], d[3], d[3]]) }
                ([0x12, 4], 0) => { let d = [&self.dpi[self.at as usize][..self.n], &[self.rate, 7, 0]].concat(); words(&mut a, &d) }
                ([0x50, 2], n) => self.at = n,
                ([0x50, 3], _) => self.saved += 1,
                ([0x51, 0x31], n) if (n as usize) < self.n => self.dpi[self.at as usize][n as usize] = u16::from_le_bytes([f[5], f[6]]),
                ([0x51, 0x31], n) if n as usize == self.n => self.rate = f[5] as u16,
                c => panic!("{c:?}"),
            }
            self.out.extend([vec![0x33; 64], a]);
            true
        }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.out.pop_front() }
        fn set_feature(&mut self, _: &[u8]) -> bool { false }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { None }
        fn pause(&mut self, _: u32) {}
    }

    #[test]
    fn asus() {
        for (pid, n, both, step, profiles) in [(0x1a68, 4, false, 50, 5), (0x1a1a, 4, true, 100, 5), (0x1877, 2, false, 100, 3)] {
            let g = Gear::of(0x0b05, pid).unwrap();
            let word = |d: u16| d / step - 1;
            let mut m = Rog { n, both, dpi: vec![[400, 1600, 3200, 6400].map(word); 5], rate: 3, at: 1, saved: 0, asleep: false, out: VecDeque::new() };
            let s = g.read(&mut m).unwrap();
            assert_eq!((shown(&s, Topic::Profile).0.len(), shown(&s, Topic::Profile).1), (profiles, Some(1)));
            assert_eq!(shown(&s, Topic::Rate), (["125", "250", "500", "1K"].map(String::from).to_vec(), Some(3)));
            assert_eq!(shown(&s, Topic::Dpi), (["400", "800", "1200", "1600", "2400", "3200"].map(String::from).to_vec(), Some(3)));
            assert!(g.set(&mut m, Set::Pick(Topic::Dpi, 5)) && m.dpi[1] == [word(400), word(3200), word(3200), word(6400)]);
            assert!(g.set(&mut m, Set::Pick(Topic::DpiStep, 2)) && m.dpi[1][1] == word(3200) + 1);
            assert!(g.set(&mut m, Set::Pick(Topic::Rate, 2)) && m.rate == 2 && m.saved == 3);
            assert!(g.set(&mut m, Set::Pick(Topic::Profile, 0)) && m.at == 0 && !g.set(&mut m, Set::Pick(Topic::Profile, 5)));
            m.asleep = true;
            assert!(g.read(&mut m).is_none() && !g.set(&mut m, Set::Pick(Topic::Rate, 0)));
        }
        assert_eq!(Gear::of(0x0b05, 0x1ace), None); // Its receiver serves many models.
    }

    /// A Rapoo VT9 Pro 4K behind its receiver.
    struct Rap {
        memory: Vec<u8>,
        base: u8,
        busy: u8,
        out: Vec<u8>,
    }
    impl Port for Rap {
        fn send(&mut self, _: &[u8]) -> bool { panic!("ignored by the mouse") }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { None }
        fn set_feature(&mut self, _: &[u8]) -> bool { false }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { None }
        fn set_output(&mut self, f: &[u8]) -> bool {
            assert!(f.len() == 32 && f[..2] == [0xba, 0xa5]);
            let (n, at) = (f[3] as usize, u16::from_le_bytes([f[4], f[5]]) as usize);
            let mut a = vec![1u8, 0, 0, 0];
            match f[2] - self.base {
                4 => a.extend_from_slice(&self.memory[at..at + n]),
                5 => { assert!(n == 4 && at % 4 == 0); self.memory[at..at + 4].copy_from_slice(&f[8..12]) }
                10 => a[1..3].copy_from_slice(&[1, 66]),
                c => panic!("command {c}"),
            }
            a.resize(32, 0);
            (self.out, self.busy) = (a, 2);
            true
        }
        fn get_input(&mut self, n: u8, _: usize) -> Option<Vec<u8>> {
            assert_eq!(n, 0xba);
            self.busy = self.busy.saturating_sub(1);
            Some(if self.busy > 0 { vec![2; 32] } else { self.out.clone() })
        }
        fn pause(&mut self, _: u32) {}
    }

    #[test]
    fn rapoo() {
        for (pid, base) in [(0x1211, 0xa0), (0x1227, 0xb0)] {
            let mut memory = vec![0x77u8; 0x900];
            memory[0x880] = 1;
            for t in [0x888, 0x8c8] {
                for (i, d) in [400u16, 800, 1600, 3200].iter().enumerate() {
                    memory[t + 2 * i..t + 2 * i + 2].copy_from_slice(&d.to_le_bytes());
                }
                memory[t + 14] = 3;
            }
            memory[0x898] = 2;
            let mut m = Rap { memory, base, busy: 0, out: vec![] };
            let g = Gear::of(0x24ae, pid).unwrap();
            let s = g.read(&mut m).unwrap();
            assert_eq!(shown(&s, Topic::Dpi), (["400", "800", "1600", "3200"].map(String::from).to_vec(), Some(2)));
            assert_eq!(shown(&s, Topic::Rate), (["125", "250", "500", "1K", "2K", "4K"].map(String::from).to_vec(), Some(3)));
            assert!(g.set(&mut m, Set::Pick(Topic::Rate, 5)) && m.memory[0x880..0x884] == [0x82, 0x77, 0x77, 0x77]);
            assert!(!g.set(&mut m, Set::Pick(Topic::Rate, 6)) && !g.set(&mut m, Set::Pick(Topic::Dpi, 4)));
            assert!(g.set(&mut m, Set::Pick(Topic::Dpi, 1)) && m.memory[0x898..0x89a] == [1, 0x77]);
            assert!(g.set(&mut m, Set::Pick(Topic::DpiStep, 3)));
            assert_eq!(shown(&g.read(&mut m).unwrap(), Topic::Dpi).0, ["400", "900", "1600", "3200"]);
            assert_eq!(m.memory[0x888..0x890], m.memory[0x8c8..0x8d0]);
            assert_eq!(g.level(&mut m), Reading::Level { percent: 66, charging: false });
            m.memory[0x896] = 9; // Not the layout we know: nothing is written.
            let before = m.memory.clone();
            assert!(g.read(&mut m).is_none() && !g.set(&mut m, Set::Pick(Topic::Rate, 0)) && m.memory == before);
        }
        assert_eq!(Gear::of(0x24ae, 0x1417), None);
    }

    /// A Pulsar X3 on profile 2.
    struct Pul {
        dpi: Vec<u8>,
        rate: u8,
        busy: u8,
        out: [u8; 65],
    }
    impl Port for Pul {
        fn send(&mut self, _: &[u8]) -> bool { false }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { None }
        fn set_feature(&mut self, f: &[u8]) -> bool {
            assert!(f.len() == 65 && f[1..63].iter().map(|b| *b as u16).sum::<u16>() == u16::from_le_bytes([f[63], f[64]]));
            let (mut data, mut profile) = (vec![], f[7]);
            match (f[2], f[3]) {
                (1, 0x89) => data = vec![self.rate],
                (1, 9) => self.rate = f[8],
                (2, 0x86) => (data, profile) = (vec![2], 0),
                (5, 0x84) => { assert_eq!(profile, 2); data = self.dpi.clone() }
                (5, 4) => { assert_eq!((profile, f[4]), (2, 0x21)); self.dpi = f[8..8 + 2 + f[9] as usize * 5].to_vec() }
                c => panic!("{c:?}"),
            }
            self.out = pulsar::frame([f[2], f[3]], f[4], profile, &data);
            self.busy = 2;
            true
        }
        fn get_feature(&mut self, n: u8, _: usize) -> Option<Vec<u8>> {
            assert_eq!(n, 0);
            self.busy = self.busy.saturating_sub(1);
            self.out[1] = if self.busy > 0 { 2 } else { 1 };
            Some(self.out.to_vec())
        }
        fn pause(&mut self, _: u32) {}
    }

    #[test]
    fn pulsar() {
        let row = |n: u8, d: u16| { let [a, b] = d.to_le_bytes(); vec![n, a, b, a, b] };
        let mut m = Pul { dpi: [vec![1, 3], row(1, 800), row(2, 1600), row(3, 3200)].concat(), rate: 0x20, busy: 0, out: [0; 65] };
        let g = Gear::of(0x3710, 0x5402).unwrap();
        let s = g.read(&mut m).unwrap();
        assert_eq!(shown(&s, Topic::Dpi), (["800", "1600", "3200"].map(String::from).to_vec(), Some(0)));
        assert_eq!(shown(&s, Topic::Rate).1, Some(5));
        assert!(g.set(&mut m, Set::Pick(Topic::Dpi, 1)) && m.dpi[0] == 2 && g.set(&mut m, Set::Pick(Topic::DpiStep, 0)));
        assert_eq!(m.dpi, [vec![2, 3], row(1, 800), row(2, 1500), row(3, 3200)].concat());
        assert!(g.set(&mut m, Set::Pick(Topic::Rate, 3)) && m.rate == 8 && !g.set(&mut m, Set::Pick(Topic::Dpi, 3)));
    }

    /// A keyboard of each kind, as its answers show it.
    struct Keys {
        vid: u16,
        at: u8,
        chosen: u8,
        out: VecDeque<Vec<u8>>,
    }
    impl Port for Keys {
        fn send(&mut self, f: &[u8]) -> bool {
            self.out.push_back(vec![7; 64]); // Someone types.
            let mut a = vec![0u8; if self.vid == 0x3434 { 32 } else { 64 }];
            match self.vid {
                0x3434 => {
                    assert!(f.len() == 33 && f[..2] == [0, 0xa9]);
                    match f[2] { 0x10 => a[2..4].copy_from_slice(&[self.at, 3]), 0x11 => self.at = f[3], c => panic!("{c}") }
                    a[..2].copy_from_slice(&f[1..3]);
                }
                0x41e4 => {
                    let sum = |b: &[u8]| b.iter().fold(0u8, |a, b| a.wrapping_add(*b));
                    assert!(f.len() == 65 && f[1] == 0x55 && f[4] == sum(&f[5..]));
                    match f[2] {
                        4 => a[8..15].copy_from_slice(&[self.at, 3, 0, 2, 1, 3, 9]),
                        0x0e => { assert_eq!(f[10..16], [3, 0, 2, 1, 3, 9]); self.at = f[9]; a.copy_from_slice(&f[1..]) }
                        c => panic!("{c}"),
                    }
                    (a[0], a[1], a[4]) = (0xaa, f[2], 56);
                    a[3] = sum(&a[4..]);
                }
                _ => {
                    let id = keyboards::aula_frame(0x82, 1, &[], 6);
                    assert!(f != id || f[63] == 0x6c); // As written down from a real one.
                    a = match f[1] {
                        0x82 => keyboards::aula_frame(0x82, 1, &[0x12, 0, 0, 0, 0, 0x10], 6),
                        0x90 => keyboards::aula_frame(0x90, 0, &[self.at], 1),
                        0x10 => { self.at = f[7]; keyboards::aula_frame(0x10, 0, &[], 0) }
                        c => panic!("{c}"),
                    }.to_vec();
                }
            }
            self.out.push_back(a);
            true
        }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.out.pop_front() }
        fn set_feature(&mut self, f: &[u8]) -> bool {
            assert!(f.len() == 8 && f[..3] == [1, 0xd1, 0xda]);
            let mut a = vec![1, 0xd1, 0xda, f[3], 0x88, 0, 0, 0, 0, 0];
            match f[3] {
                0x0b => a[7] = self.at,
                0x37 => a[5] = if f[4] < 4 { 5 } else { 0 },
                0x21 => {}
                0x17 => self.chosen = f[4],
                0x26 => { assert_eq!(f[4], self.chosen); self.at = self.chosen }
                c => panic!("{c}"),
            }
            self.out.push_back(a);
            true
        }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { None }
        fn pause(&mut self, _: u32) {}
    }

    #[test]
    fn keyboard_profiles() {
        // The MCHOSE one keeps its profiles in the order 1, 3, 2.
        for (vid, pid, names, now, pick, at) in [(0x3434, 0x0b10, "123", 1, 2, 2), (0x31e3, 0x1322, "1234", 1, 3, 3), (0x41e4, 0x2132, "132", 2, 1, 2), (0x372e, 0x103e, "123", 1, 0, 0)] {
            let g = Gear::of(vid, pid).unwrap();
            let mut k = Keys { vid, at: 1, chosen: 0, out: VecDeque::new() };
            let s = g.read(&mut k).unwrap_or_else(|| panic!("{vid:x}"));
            assert_eq!(shown(&s, Topic::Profile), (names.chars().map(String::from).collect(), Some(now)));
            assert_eq!((s.choices.len(), g.level(&mut k), g.class()), (1, Reading::Present, Class::Keyboard));
            assert!(g.set(&mut k, Set::Pick(Topic::Profile, pick)) && k.at == at, "{vid:x}");
            assert!(!g.set(&mut k, Set::Pick(Topic::Profile, 6)) && k.at == at);
        }
        assert_eq!(Gear::of(0x31e3, 0x1100), None); // The first ones speak differently.
    }
}
