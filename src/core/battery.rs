//! How wireless devices report their battery over USB receivers. Only the conversation
//! is here; `Port` hides how the bytes travel, so all of it can be tested anywhere.
//!
//! The protocols were worked out by the HeadsetControl, OpenRazer, Solaar and Linux
//! kernel projects, and collected for Windows by Battery Hub (MIT, see NOTICE.md).
use super::device::Class;
use super::razer;

/// One collection of a HID device. Frames follow the hidapi convention: a request starts
/// with its report number, an answer does too unless that number is zero.
pub trait Port {
    /// False for a collection that can never say anything by itself.
    fn listens(&self) -> bool { true }
    fn send(&mut self, frame: &[u8]) -> bool;
    /// Next report, or None when nothing arrives in time.
    fn read(&mut self, ms: u32) -> Option<Vec<u8>>;
    fn set_feature(&mut self, frame: &[u8]) -> bool;
    /// Starts with the report number, always.
    fn get_feature(&mut self, number: u8, len: usize) -> Option<Vec<u8>>;
    fn pause(&mut self, ms: u32);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    Level { percent: u8, charging: bool },
    /// The receiver answered that the device is off.
    Off,
    /// No answer: asleep, out of reach, or busy with its own software.
    Silent,
}

/// What one answer adds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Got {
    Level(u8),
    Full(u8, bool),
    Charging(bool),
    Off,
    Fine,
}

/// Page, usage and interface a collection must have. None matches anything.
#[derive(Clone, Copy)]
pub struct Place(pub Option<u16>, pub Option<u16>, pub Option<u8>);

impl Place {
    pub fn fits(&self, page: u16, usage: u16, interface: Option<u8>) -> bool {
        self.0.map_or(page >= 0xff00 || self.1.is_some() || self.2.is_some(), |p| p == page)
            && self.1.is_none_or(|u| u == usage)
            && self.2.is_none_or(|i| Some(i) == interface)
    }
}

type Parse = fn(&[u8], u16) -> Option<Got>;

struct Step {
    ask: &'static [u8],
    size: usize,
    parse: Parse,
    /// May stay unanswered.
    extra: bool,
}

pub struct Model {
    pub name: &'static str,
    pub class: Class,
    pub vid: u16,
    pub pids: &'static [u16],
    pub place: Place,
    steps: &'static [Step],
}

pub const LOGITECH: u16 = 0x046d;
pub const RAZER: u16 = 0x1532;
pub const SONY: u16 = 0x054c;
const STEELSERIES: u16 = 0x1038;
const HP: u16 = 0x03f0;
const KINGSTON: u16 = 0x0951;
const CORSAIR: u16 = 0x1b1c;
const ATK: u16 = 0x373b;

const VENDOR: Place = Place(None, None, None);
const NOVA: Place = Place(Some(0xffc0), Some(1), Some(3));

const fn step(ask: &'static [u8], size: usize, parse: Parse) -> Step {
    Step { ask, size, parse, extra: false }
}
const fn extra(ask: &'static [u8], size: usize, parse: Parse) -> Step {
    Step { ask, size, parse, extra: true }
}

fn starts(f: &[u8], head: &[u8], len: usize) -> bool {
    f.len() >= len && f.starts_with(head)
}
fn scale(v: u8, min: u8, max: u8) -> u8 {
    ((v.clamp(min, max) - min) as f32 * 100.0 / (max - min) as f32).round() as u8
}
fn percent(v: u8) -> u8 {
    v.min(100)
}

type Curve = [(u16, u8)];

/// Level of a lithium cell from its voltage in millivolts.
fn from_voltage(mv: u16, c: &Curve) -> u8 {
    if mv >= c[0].0 {
        return c[0].1;
    }
    for w in c.windows(2) {
        let ((hv, hp), (lv, lp)) = (w[0], w[1]);
        if mv >= lv {
            return (lp as f32 + (mv - lv) as f32 * (hp - lp) as f32 / (hv - lv) as f32).round() as u8;
        }
    }
    0
}

const CELL: &Curve = &[(4190, 100), (4060, 90), (3980, 80), (3920, 70), (3870, 60), (3830, 50), (3790, 40), (3760, 30), (3730, 20), (3690, 10), (3500, 0)];
const G533: &Curve = &[(4200, 100), (3850, 50), (3790, 30), (3750, 20), (3680, 5), (3330, 0)];
const G535: &Curve = &[(4175, 100), (3817, 50), (3766, 30), (3730, 20), (3664, 5), (3310, 0)];
const G633: &Curve = &[(4100, 100), (3950, 80), (3850, 60), (3750, 40), (3650, 20), (3500, 10), (3450, 5), (3300, 0)];
const G733: &Curve = &[(4175, 100), (4086, 90), (4001, 80), (3944, 70), (3875, 60), (3818, 50), (3783, 40), (3759, 30), (3725, 20), (3675, 10), (3341, 0)];
const G733_OLD: &Curve = &[(3871, 100), (3836, 90), (3814, 80), (3797, 70), (3783, 60), (3768, 50), (3745, 40), (3725, 30), (3688, 20), (3678, 10), (3460, 0)];
const GPRO: &Curve = &[(4150, 100), (3830, 50), (3780, 30), (3740, 20), (3670, 5), (3320, 0)];
const PROX: &Curve = &[(4102, 100), (3993, 90), (3916, 80), (3838, 70), (3789, 60), (3759, 50), (3736, 40), (3707, 30), (3661, 20), (3549, 10), (3293, 0)];
const FLIGHT: &Curve = &[(3975, 100), (3900, 80), (3800, 50), (3700, 25), (3648, 8), (0, 0)];

/// Logitech headsets answer with the cell voltage.
fn logi_volts(f: &[u8], a: u8, b: u8, c: &Curve) -> Option<Got> {
    if f.len() < 7 || !matches!(f[0], 0x10 | 0x11) {
        return None;
    }
    if f[2] == 0xff {
        return (f[3] == a && f[4] == b).then_some(Got::Off);
    }
    if (f[2], f[3]) != (a, b) {
        return None;
    }
    let mv = u16::from_be_bytes([f[4], f[5]]);
    Some(if mv < c[c.len() - 1].0 { Got::Off } else { Got::Full(from_voltage(mv, c), f[6] == 3) })
}

fn quarters(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[0xb0], 4) { return None }
    Some(if matches!(f[1], 1 | 2) { Got::Off } else { Got::Full(scale(f[2], 0, 4), f[3] == 1) })
}
fn nova5(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[0xb0], 5) { return None }
    Some(if f[1] != 3 { Got::Off } else { Got::Full(percent(f[3]), f[4] == 1) })
}
fn nova7(f: &[u8], pid: u16) -> Option<Got> {
    if !starts(f, &[0xb0], 4) { return None }
    if matches!(f[1], 1 | 2) || f[3] == 0 { return Some(Got::Off) }
    // Earlier firmware reports 0 to 4 instead of a percentage.
    let coarse = matches!(pid, 0x2202 | 0x2206 | 0x220a | 0x223a | 0x227a | 0x22a4);
    Some(Got::Full(if coarse { scale(f[2], 0, 4) } else { percent(f[2]) }, matches!(f[3], 1 | 2)))
}
fn nova_pro(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[0x06, 0xb0], 16) { return None }
    if f[15] == 1 { return Some(Got::Off) }
    if f[6] > 8 || (f[6] == 0 && f[15] == 0) { return None }
    Some(Got::Full(scale(f[6], 0, 8), f[15] == 2))
}
fn arctis7(f: &[u8], _: u16) -> Option<Got> {
    starts(f, &[0x06, 0x18], 3).then(|| if f[2] == 0 { Got::Off } else { Got::Level(percent(f[2])) })
}
fn arctis9(f: &[u8], _: u16) -> Option<Got> {
    if f.len() < 5 { return None }
    match f[0] {
        0x55 | 0x03 => Some(Got::Off),
        0xaa if f[1] != 1 || f[4] == 0xff => Some(Got::Off),
        0xaa => Some(Got::Full(scale(f[3], 0x64, 0x9a), f[4] == 1)),
        _ => None,
    }
}

/// 1 is charging and 2 is full. A 0 can be our own question coming back.
fn hyperx_charge(v: u8) -> Option<Got> {
    match v { 1 => Some(Got::Charging(true)), 2 => Some(Got::Charging(false)), _ => None }
}
fn cloud3(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[0x66, 0x89], 5) || f[2..5] == [0, 0, 0] { return None }
    Some(if f[4] > 100 { Got::Off } else { Got::Level(f[4]) })
}
fn cloud3s(f: &[u8], _: u16) -> Option<Got> {
    if f.len() < 9 || f[0] != 0x0c || f[5] != 6 || f[6..9] == [0, 0, 0] { return None }
    Some(if f[6] > 100 { Got::Off } else { Got::Level(f[6]) })
}
fn cloud2(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[0x06, 0xff, 0xbb, 0x02], 8) || f[5..8] == [0, 0, 0] || f[7] > 100 { return None }
    Some(Got::Level(f[7]))
}
fn flight(f: &[u8], _: u16) -> Option<Got> {
    if !matches!(f.len(), 15 | 20) { return None }
    let mv = u16::from_be_bytes([f[3], f[4]]);
    (mv >= 3000).then(|| Got::Full(from_voltage(mv, FLIGHT), mv > 0x100b))
}

/// Corsair answers in tenths of a percent. 5 is the receiver saying nobody is there.
fn tenths(lo: u8, hi: u8) -> Option<Got> {
    let v = u16::from_le_bytes([lo, hi]);
    (10..=1000).contains(&v).then(|| Got::Level(((v + 5) / 10) as u8))
}
fn bragi(f: &[u8], source: u8) -> Option<Result<(u8, u8), ()>> {
    if f.len() < 6 || f[0] != 1 || f[2] != 2 { return None }
    if f[3] == 5 { return Some(Err(())) }
    (f[1] == source && f[3] == 0).then_some(Ok((f[4], f[5])))
}
fn bragi_level(f: &[u8], _: u16) -> Option<Got> {
    match bragi(f, 1)? { Ok((a, b)) => tenths(a, b), Err(()) => Some(Got::Off) }
}
fn bragi_charge(f: &[u8], _: u16) -> Option<Got> {
    match bragi(f, 1)? { Ok((1, 0)) => Some(Got::Charging(true)), Ok((2 | 3, 0)) => Some(Got::Charging(false)), _ => None }
}
fn slipstream(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[1, 2], 5) { return None }
    match f[2] { 5 => Some(Got::Off), 0 => tenths(f[3], f[4]), _ => None }
}
fn void(f: &[u8], _: u16) -> Option<Got> {
    if !starts(f, &[100], 5) { return None }
    Some(if f[4] == 0 { Got::Off } else { Got::Full(percent(f[2] & 0x7f), matches!(f[4], 4 | 5)) })
}

const NOVA_ASK: &[u8] = &[0x00, 0xb0];
const LOGI: Place = Place(Some(0xff43), Some(0x0202), None);

macro_rules! volts {
    ($name:literal, $pids:expr, $a:literal, $b:literal, $curve:ident) => {
        Model { name: $name, class: Class::Headset, vid: LOGITECH, pids: $pids, place: LOGI, steps: &[step(&[0x11, 0xff, $a, $b], 20, |f, _| logi_volts(f, $a, $b, $curve))] }
    };
}
macro_rules! headset {
    ($name:literal, $vid:ident, $pids:expr, $place:expr, $steps:expr) => {
        Model { name: $name, class: Class::Headset, vid: $vid, pids: $pids, place: $place, steps: $steps }
    };
}

pub static MODELS: &[Model] = &[
    headset!("SteelSeries Arctis 1", STEELSERIES, &[0x12b3, 0x12b6, 0x12d5, 0x12d7], Place(Some(0xff43), Some(0x0202), Some(3)),
        &[step(&[0x06, 0x12], 2, |f, _| starts(f, &[0x06, 0x12], 4).then(|| if f[2] == 1 { Got::Off } else { Got::Level(percent(f[3])) }))]),
    headset!("SteelSeries Arctis 7", STEELSERIES, &[0x1252, 0x1260, 0x1280], Place(Some(0xff43), Some(0x0202), Some(5)), &[step(&[0x06, 0x18], 2, arctis7)]),
    headset!("SteelSeries Arctis 7", STEELSERIES, &[0x12ad], Place(Some(0xff43), Some(0x0202), Some(5)), &[
        extra(&[0x06, 0x14], 2, |f, _| starts(f, &[0x06, 0x14], 3).then(|| if f[2] == 3 { Got::Fine } else { Got::Off })),
        step(&[0x06, 0x18], 2, arctis7),
    ]),
    headset!("SteelSeries Arctis 7+", STEELSERIES, &[0x220e, 0x2212, 0x2216, 0x2236], NOVA, &[step(NOVA_ASK, 2, quarters)]),
    headset!("SteelSeries Arctis 9", STEELSERIES, &[0x12c2, 0x12c4], Place(None, None, Some(0)), &[step(&[0x00, 0x20], 2, arctis9)]),
    headset!("SteelSeries Arctis Nova 3P/5", STEELSERIES, &[0x2269, 0x226d, 0x2232, 0x2253, 0x2255, 0x2264], NOVA, &[step(NOVA_ASK, 2, nova5)]),
    headset!("SteelSeries Arctis Nova 7", STEELSERIES,
        &[0x22ab, 0x2202, 0x2206, 0x223a, 0x2258, 0x227a, 0x227e, 0x229e, 0x22a1, 0x22a4, 0x22a5, 0x22a9, 0x22ad, 0x220a, 0x22a7, 0x2298], NOVA, &[step(NOVA_ASK, 2, nova7)]),
    headset!("SteelSeries Arctis Nova Pro Wireless", STEELSERIES, &[0x12e0, 0x12e5, 0x225d], Place(Some(0xffc0), None, Some(4)), &[step(&[0x06, 0xb0], 2, nova_pro)]),
    headset!("HyperX Cloud Alpha Wireless", HP, &[0x098d], VENDOR, ALPHA),
    headset!("HyperX Cloud Alpha Wireless", KINGSTON, &[0x1743, 0x1765], VENDOR, ALPHA),
    headset!("HyperX Cloud Flight", KINGSTON, &[0x16c4, 0x1723, 0x1749], VENDOR, &[step(&[0x21, 0xff, 0x05], 20, flight)]),
    headset!("HyperX Cloud Flight", HP, &[0x0e90], VENDOR, &[step(&[0x21, 0xff, 0x05], 20, flight)]),
    headset!("HyperX Cloud III Wireless", HP, &[0x05b7, 0x0c9d, 0x0fcc], Place(Some(0xff13), Some(1), None), CLOUD3),
    headset!("HyperX Cloud II Core Wireless", HP, &[0x0995, 0x0795, 0x069f], VENDOR, CLOUD3),
    headset!("HyperX Cloud III S Wireless", HP, &[0x06be, 0x02cc], Place(Some(0x01c0), Some(1), None), &[
        step(&[0x0c, 0x02, 0x03, 0x01, 0x00, 0x06], 52, cloud3s),
        extra(&[0x0c, 0x02, 0x03, 0x01, 0x00, 0x48], 52, |f, _| if f.len() > 6 && f[0] == 0x0c && f[5] == 0x48 { hyperx_charge(f[6]) } else { None }),
    ]),
    headset!("HyperX Cloud II Wireless", HP, &[0x0696], Place(Some(0xff90), Some(0x0303), Some(0)), &[
        step(&[0x06, 0xff, 0xbb, 0x02], 52, cloud2),
        extra(&[0x06, 0xff, 0xbb, 0x03], 52, |f, _| starts(f, &[0x06, 0xff, 0xbb, 0x03], 5).then(|| Got::Charging(f[4] == 1))),
    ]),
    headset!("HyperX Cloud Stinger 2 Wireless", HP, &[0x0d93], Place(Some(0xff90), Some(0x0303), None), &[
        step(&[0x06, 0xff, 0xbb, 0x02], 20, cloud2),
        extra(&[0x06, 0xff, 0xbb, 0x03], 20, |f, _| starts(f, &[0x06, 0xff, 0xbb, 0x03], 5).then(|| Got::Charging(f[4] == 1))),
    ]),
    headset!("Corsair wireless headset", CORSAIR, &[0x2a08, 0x0a97, 0x2a02, 0x2a03, 0x2a0f, 0x2a0c, 0x2a05, 0x2a12, 0x2a1a], Place(Some(0xff42), Some(1), None), &[
        extra(&[0x02, 0x08, 0x02, 0x13], 64, |f, _| bragi(f, 0).map(|_| Got::Fine)),
        extra(&[0x02, 0x08, 0x02, 0x12], 64, |f, _| bragi(f, 0).map(|_| Got::Fine)),
        step(&[0x02, 0x09, 0x02, 0x12], 64, |f, _| bragi(f, 1).map(|r| if r.is_ok() { Got::Fine } else { Got::Off })),
        step(&[0x02, 0x09, 0x02, 0x0f], 64, bragi_level),
        extra(&[0x02, 0x09, 0x02, 0x10], 64, bragi_charge),
    ]),
    headset!("Corsair HS80 or Virtuoso", CORSAIR, &[0x0a3e, 0x0a3d, 0x0a40, 0x0a64, 0x0a6b, 0x0a3f, 0x0a42, 0x0a44, 0x0a73], Place(Some(0xff42), Some(1), None),
        &[step(&[0x02, 0x09, 0x02, 0x0f], 64, bragi_level)]),
    headset!("Corsair Void or Virtuoso", CORSAIR,
        &[0x1b1c, 0x1b27, 0x0a14, 0x0a16, 0x0a17, 0x0a1d, 0x0a1a, 0x1b2a, 0x1b23, 0x1b29, 0x0a55, 0x0a51, 0x0a52, 0x0a38, 0x0a4f, 0x0a2b, 0x0a75, 0x0a56],
        Place(Some(0xffc5), Some(1), Some(3)), &[step(&[0xc9, 0x64], 2, void)]),
    Model { name: "Corsair wireless mouse", class: Class::Mouse, vid: CORSAIR, pids: &[0x1bdc, 0x1b7f, 0x1ba6, 0x1b81, 0x1b66, 0x1b65, 0x2b00, 0x1b94],
        place: Place(Some(0xff42), None, None), steps: &[step(&[0x00, 0x09, 0x02, 0x0f], 65, slipstream)] },
    Model { name: "Corsair K65 Plus Wireless", class: Class::Keyboard, vid: CORSAIR, pids: &[0x2b07],
        place: Place(Some(0xff42), Some(1), None), steps: &[step(&[0x00, 0x09, 0x02, 0x0f], 65, slipstream)] },
    Model { name: "ATK A9 PRO MAX", class: Class::Mouse, vid: ATK, pids: &[0x1147, 0x1148, 0x1196], place: Place(Some(0xffa0), Some(2), None), steps: &[
        step(&[0x0b, 0x14], 64, |f, _| starts(f, &[0x0b, 0x14], 5).then(|| if f[4] == 0 { Got::Off } else { Got::Fine })),
        step(&[0x0b, 0x13], 64, |f, _| (starts(f, &[0x0b, 0x13], 19) && f[18] > 0).then(|| Got::Full(percent(f[18]), f[17] == 1))),
    ] },
    Model { name: "ATK NearLink mouse", class: Class::Mouse, vid: ATK, pids: &[0x108b, 0x108c, 0x1179, 0x11b5, 0x1156], place: Place(Some(0xffb2), None, None), steps: NEARLINK },
    volts!("Logitech G633/G933", &[0x0a5c, 0x0a89, 0x0a5b, 0x0a87], 0x08, 0x0a, G633),
    volts!("Logitech G733", &[0x0ab5, 0x0b1f], 0x08, 0x0a, G733),
    volts!("Logitech G733", &[0x0afe], 0x08, 0x0a, G733_OLD),
    volts!("Logitech G533", &[0x0a66], 0x07, 0x01, G533),
    volts!("Logitech G535", &[0x0ac4], 0x05, 0x0d, G535),
    volts!("Logitech G PRO headset", &[0x0aa7, 0x0aaa, 0x0afb, 0x0afc], 0x06, 0x0d, GPRO),
    volts!("Logitech PRO X Wireless", &[0x0aba], 0x06, 0x0d, PROX),
];

/// The report number depends on the dongle; Windows refuses the wrong one.
const NEARLINK: &[Step] = &[extra(&[0x04, 0x01, 0x00, 0x1a], 64, nearlink), extra(&[0x05, 0x01, 0x00, 0x1a], 64, nearlink)];
fn nearlink(f: &[u8], _: u16) -> Option<Got> {
    if f.len() < 10 || f[1..3] != [1, 0] { return None }
    Some(if f[8] == 0 { Got::Off } else { Got::Full(percent(f[8]), f[9] > 0) })
}

const ALPHA: &[Step] = &[
    step(&[0x21, 0xbb, 0x03], 31, |f, _| starts(f, &[0x21, 0xbb, 0x03], 4).then(|| if f[3] == 1 { Got::Off } else { Got::Fine })),
    step(&[0x21, 0xbb, 0x0c], 31, |f, _| starts(f, &[0x21, 0xbb, 0x0c], 4).then(|| Got::Charging(f[3] == 1))),
    // Reports 0 while charging, which is no reading.
    step(&[0x21, 0xbb, 0x0b], 31, |f, _| starts(f, &[0x21, 0xbb, 0x0b], 4).then(|| if f[3] == 0 { Got::Fine } else { Got::Level(percent(f[3])) })),
];
const CLOUD3: &[Step] = &[
    step(&[0x66, 0x89], 52, cloud3),
    extra(&[0x66, 0x8a], 52, |f, _| if f.len() > 2 && f[0] == 0x66 && matches!(f[1], 0x8a | 0x0c) { hyperx_charge(f[2]) } else { None }),
];

/// Makers of the devices this file can read.
pub fn vendors() -> impl Iterator<Item = u16> {
    [LOGITECH, RAZER, SONY].into_iter().chain(MODELS.iter().map(|m| m.vid))
}

pub fn model(vid: u16, pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.vid == vid && m.pids.contains(&pid))
}

/// Sends a request and waits for the report `accept` recognises; other software's traffic is skipped.
pub(super) fn exchange<T>(p: &mut dyn Port, ask: &[u8], size: usize, ms: u32, mut accept: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
    for _ in 0..64 {
        if p.read(0).is_none() { break } // A late answer to an old question is stale.
    }
    let mut frame = ask.to_vec();
    frame.resize(size.max(ask.len()), 0);
    if !p.send(&frame) {
        return None;
    }
    // Bounded by count as well, so a chatty device cannot hold us here.
    let mut left = ms;
    for _ in 0..200 {
        let slice = left.min(50);
        match p.read(slice) {
            Some(f) => if let Some(r) = accept(&f) { return Some(r) },
            None if left <= slice => return None,
            None => left -= slice,
        }
    }
    None
}

pub fn read_model(p: &mut dyn Port, m: &Model, pid: u16) -> Reading {
    let (mut level, mut charging) = (None, false);
    for s in m.steps {
        match exchange(p, s.ask, s.size, if s.extra { 400 } else { 1000 }, |f| (s.parse)(f, pid)) {
            Some(Got::Level(l)) => level = Some(l),
            Some(Got::Full(l, c)) => (level, charging) = (Some(l), c),
            Some(Got::Charging(c)) => charging = c,
            Some(Got::Off) if level.is_none() => return Reading::Off,
            None if !s.extra => return Reading::Silent,
            _ => {}
        }
    }
    level.map_or(Reading::Silent, |percent| Reading::Level { percent, charging })
}

// ---- Razer: one 90-byte feature report for everything ----

pub fn razer(pid: u16) -> Option<&'static (u16, u8, &'static str, Class)> {
    razer::MODELS.iter().find(|m| m.0 == pid)
}

fn razer_ask(p: &mut dyn Port, transaction: u8, command: u8) -> Option<u8> {
    let mut r = [0u8; 91]; // Byte 0 is the report number.
    (r[2], r[6], r[7], r[8]) = (transaction, 0x02, 0x07, command);
    r[89] = r[3..89].iter().fold(0, |a, b| a ^ b);
    for _ in 0..3 {
        if !p.set_feature(&r) {
            return None;
        }
        for _ in 0..8 {
            p.pause(40);
            let a = p.get_feature(0, 91)?;
            if a.len() < 91 {
                return None;
            }
            match a[1] {
                0 | 1 => continue, // Not handled yet, or busy.
                2 if (a[7], a[8]) == (0x07, command) => return Some(a[10]),
                2 | 3 => break, // Another program's answer, or a failure: ask again.
                _ => return None,
            }
        }
    }
    None
}

pub fn read_razer(p: &mut dyn Port, transaction: u8) -> Reading {
    match razer_ask(p, transaction, 0x80) {
        // A sleeping mouse answers through its receiver with an empty level.
        None | Some(0) => Reading::Silent,
        Some(l) => Reading::Level { percent: (l as f32 * 100.0 / 255.0).round() as u8, charging: razer_ask(p, transaction, 0x84).is_some_and(|c| c != 0) },
    }
}

// ---- Logitech HID++ 2.0: mice and keyboards ----

pub const DIRECT: u8 = 0xff;
const ME: u8 = 0x0b;

fn hidpp(p: &mut dyn Port, device: u8, index: u8, function: u8, params: &[u8]) -> Option<Vec<u8>> {
    let call = function << 4 | ME;
    let mut ask = vec![0x11, device, index, call];
    ask.extend(params);
    exchange(p, &ask, 20, 350, |f| {
        if f.len() < 6 || f[1] != device {
            return None;
        }
        if matches!(f[2], 0xff | 0x8f) {
            return ((f[3], f[4]) == (index, call)).then_some(None);
        }
        ((f[2], f[3]) == (index, call)).then(|| Some(f[4..].to_vec()))
    })
    .flatten()
    .filter(|a| a.len() >= 3)
}

fn feature(p: &mut dyn Port, device: u8, id: u16) -> Option<u8> {
    hidpp(p, device, 0, 0, &id.to_be_bytes()).map(|a| a[0]).filter(|i| *i != 0)
}

/// Where a Logitech device keeps its battery, found once and then reused.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub device: u8,
    index: u8,
    kind: u16,
    pub name: String,
    pub class: Class,
}

pub fn find_slot(p: &mut dyn Port, device: u8) -> Option<Slot> {
    // The first question tells an empty slot from a device without this feature.
    let first = hidpp(p, device, 0, 0, &0x1004u16.to_be_bytes())?;
    let (index, kind) = if first[0] != 0 { (first[0], 0x1004) } else { [0x1000u16, 0x1001].into_iter().find_map(|k| Some((feature(p, device, k)?, k)))? };
    let mut s = Slot { device, index, kind, name: String::new(), class: Class::Other };
    if let Some(n) = feature(p, device, 0x0005) {
        let len = hidpp(p, device, n, 0, &[]).map_or(0, |a| a[0]).min(48);
        let mut name = Vec::new();
        while name.len() < len as usize {
            let Some(a) = hidpp(p, device, n, 1, &[name.len() as u8]) else { break };
            name.extend(a.iter().take(16.min(len as usize - name.len())));
        }
        s.name = String::from_utf8_lossy(&name).trim_matches(['\0', ' ']).to_string();
        s.class = match hidpp(p, device, n, 2, &[]).map(|a| a[0]) {
            Some(0..=2) => Class::Keyboard,
            Some(3..=5) => Class::Mouse,
            Some(8) => Class::Headset,
            Some(11 | 12) => Class::Controller,
            _ => super::device::class_from_name(&s.name),
        };
    }
    if s.name.is_empty() {
        s.name = "Logitech device".into();
    } else if !s.name.to_lowercase().contains("logi") {
        s.name = format!("Logitech {}", s.name);
    }
    Some(s)
}

pub fn read_slot(p: &mut dyn Port, s: &Slot) -> Reading {
    let Some(a) = hidpp(p, s.device, s.index, (s.kind == 0x1004) as u8, &[]) else { return Reading::Silent };
    let (percent, charging) = match s.kind {
        0x1004 => {
            // Some devices only say full, good, low or critical.
            let level = if a[0] > 0 { a[0] } else { [(8, 100), (4, 50), (2, 20), (1, 5)].iter().find(|l| a[1] & l.0 != 0).map_or(0, |l| l.1) };
            (if a[2] == 3 { 100 } else { level }, matches!(a[2], 1..=3))
        }
        0x1000 => (if a[2] == 3 { 100 } else { a[0] }, matches!(a[2], 1..=4)),
        _ => {
            let charging = a[2] & 0x80 != 0 && a[2] & 7 < 2;
            (if charging && a[2] & 7 == 1 { 100 } else { from_voltage(u16::from_be_bytes([a[0], a[1]]), CELL) }, charging)
        }
    };
    // Many report 0 while they charge, which means unknown.
    if percent == 0 { Reading::Silent } else { Reading::Level { percent: percent.min(100), charging } }
}

// ---- Sony controllers: the level is inside the reports they send anyway ----

pub fn sony(pid: u16) -> Option<&'static str> {
    match pid {
        0x0ce6 => Some("DualSense"),
        0x0df2 => Some("DualSense Edge"),
        0x05c4 | 0x09cc => Some("DualShock 4"),
        _ => None,
    }
}

pub fn read_sony(p: &mut dyn Port, pid: u16, bluetooth: bool) -> Reading {
    for _ in 0..40 {
        let Some(f) = p.read(50) else { continue };
        if let Some((percent, charging)) = sony_report(&f, pid, bluetooth) {
            return Reading::Level { percent, charging };
        }
    }
    Reading::Silent
}

fn sony_report(f: &[u8], pid: u16, bluetooth: bool) -> Option<(u8, bool)> {
    let level = |units: u8| (units * 10 + 5).min(100);
    if matches!(pid, 0x0ce6 | 0x0df2) {
        let (id, at) = if bluetooth { (0x31, 54) } else { (0x01, 53) };
        let s = *f.get(at).filter(|_| f[0] == id)?;
        return match s >> 4 {
            0 => Some((level(s & 15), false)),
            1 => Some((level(s & 15), true)),
            2 => Some((100, true)),
            _ => None,
        };
    }
    let (id, at) = if bluetooth { (0x11, 32) } else { (0x01, 30) };
    let s = *f.get(at).filter(|_| f[0] == id)?;
    match (s & 0x10 != 0, s & 15) {
        (false, _) if !bluetooth && s == 0 => None, // A copy that reports nothing.
        (false, u) => Some((level(u.min(10)), false)),
        (true, u @ 0..=10) => Some((level(u), true)),
        (true, 11) => Some((100, true)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Answers each request from a script; `noise` arrives before every answer.
    struct Fake<F: FnMut(&[u8]) -> Option<Vec<u8>>> {
        answer: F,
        noise: Option<Vec<u8>>,
        queue: VecDeque<Vec<u8>>,
        feature: Option<Vec<u8>>,
    }
    fn fake<F: FnMut(&[u8]) -> Option<Vec<u8>>>(answer: F) -> Fake<F> {
        Fake { answer, noise: None, queue: VecDeque::new(), feature: None }
    }
    impl<F: FnMut(&[u8]) -> Option<Vec<u8>>> Port for Fake<F> {
        fn send(&mut self, f: &[u8]) -> bool {
            self.queue.extend(self.noise.clone());
            self.queue.extend((self.answer)(f));
            true
        }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.queue.pop_front() }
        fn set_feature(&mut self, f: &[u8]) -> bool { self.feature = (self.answer)(f); true }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { self.feature.clone() }
        fn pause(&mut self, _: u32) {}
    }
    const fn level(percent: u8, charging: bool) -> Reading {
        Reading::Level { percent, charging }
    }

    #[test]
    fn headsets() {
        let read = |vid, pid, a: &'static [u8]| read_model(&mut fake(|_| Some(a.to_vec())), model(vid, pid).unwrap(), pid);
        assert_eq!(read(STEELSERIES, 0x2202, &[0xb0, 3, 3, 3]), level(75, false));
        assert_eq!(read(STEELSERIES, 0x2258, &[0xb0, 3, 64, 1]), level(64, true));
        assert_eq!(read(STEELSERIES, 0x2202, &[0xb0, 1, 3, 3]), Reading::Off);
        assert_eq!(read(STEELSERIES, 0x2232, &[0xb0, 2, 0, 80, 0]), Reading::Off);
        assert_eq!(read(STEELSERIES, 0x12c2, &[0xaa, 1, 0, 0x9a, 0]), level(100, false));
        assert_eq!(read(HP, 0x05b7, &[0x66, 0x89, 0x0f, 0x10, 77]), level(77, false));
        assert_eq!(read(HP, 0x05b7, &[0x66, 0x89, 0, 0, 0]), Reading::Silent);
        assert_eq!(read(CORSAIR, 0x0a3e, &[1, 1, 2, 0, 0xac, 0x03]), level(94, false));
        assert_eq!(read(CORSAIR, 0x0a3e, &[1, 0, 2, 5, 0, 0]), Reading::Off);
        assert_eq!(read(CORSAIR, 0x1b7f, &[1, 2, 0, 0x26, 0x02]), level(55, false));
        assert_eq!(read(LOGITECH, 0x0aba, &[0x11, 0xff, 0x06, 0x0d, 0x0e, 0xaf, 3]), level(50, true));
        assert_eq!(read(LOGITECH, 0x0aba, &[0x11, 0xff, 0xff, 0x06, 0x0d, 5, 0]), Reading::Off);
    }

    #[test]
    fn atk_models() {
        let mut hechi = fake(|f| {
            let mut a = vec![0u8; 20];
            (a[0], a[1], a[4], a[18]) = (0x0b, f[1], 1, 85);
            Some(a)
        });
        assert_eq!(read_model(&mut hechi, model(ATK, 0x1148).unwrap(), 0x1148), level(85, false));
        let mut near = fake(|f| (f[0] == 5).then(|| vec![5, 1, 0, 0x1a, 0, 0, 0, 0, 71, 1]));
        assert_eq!(read_model(&mut near, model(ATK, 0x108c).unwrap(), 0x108c), level(71, true));
    }

    #[test]
    fn several_steps_and_noise() {
        let m = model(HP, 0x098d).unwrap();
        let mut p = fake(|f| Some(vec![0x21, 0xbb, f[2], match f[2] { 3 => 2, 0x0c => 1, _ => 42 }]));
        p.noise = Some(vec![0x21, 0xbb, 0x99, 7]);
        assert_eq!(read_model(&mut p, m, 0x098d), level(42, true));
        assert_eq!(read_model(&mut fake(|_| None), m, 0x098d), Reading::Silent);
    }

    #[test]
    fn short_and_foreign_frames_never_panic() {
        for m in MODELS {
            for len in 0..24 {
                for byte in [0u8, 1, 3, 0x06, 0x11, 0x66, 0xaa, 0xb0, 0xff] {
                    let mut f = vec![byte; len];
                    for s in m.steps {
                        (s.parse)(&f, m.pids[0]);
                        for (a, b) in f.iter_mut().zip(s.ask) { *a = *b }
                        (s.parse)(&f, m.pids[0]);
                    }
                }
            }
        }
        for len in 0..80 {
            for pid in [0x0ce6, 0x09cc] {
                for id in [1, 0x11, 0x31] {
                    let mut f = vec![0xffu8; len];
                    if let Some(b) = f.first_mut() { *b = id }
                    sony_report(&f, pid, id != 1);
                }
            }
        }
    }

    #[test]
    fn razer_checks_the_answer() {
        let reply = |status: u8, value: u8| move |f: &[u8]| {
            let mut a = f.to_vec();
            (a[1], a[10]) = (status, value);
            Some(a)
        };
        assert_eq!(read_razer(&mut fake(reply(2, 128)), 0x1f), level(50, true));
        assert_eq!(read_razer(&mut fake(reply(2, 0)), 0x1f), Reading::Silent);
        assert_eq!(read_razer(&mut fake(reply(4, 9)), 0x1f), Reading::Silent);
        // Checksum over bytes 2 to 87, as OpenRazer documents.
        let mut sent = vec![];
        read_razer(&mut fake(|f| { sent = f.to_vec(); None }), 0x1f);
        assert_eq!((sent.len(), sent[2], sent[89]), (91, 0x1f, 0x02 ^ 0x07 ^ 0x80));
        let mut ids: Vec<u16> = razer::MODELS.iter().map(|m| m.0).collect();
        ids.dedup();
        assert_eq!(ids.len(), razer::MODELS.len());
    }

    fn logitech(f: &[u8]) -> Option<Vec<u8>> {
        // A mouse in slot 2 with the unified battery at index 6 and its name at index 3.
        let mut a = vec![0x11, f[1], f[2], f[3]];
        if f[1] != 2 {
            return Some(vec![0x10, f[1], 0x8f, f[2], f[3], 0x08, 0]);
        }
        a.extend(match (f[2], f[3] >> 4) {
            (0, 0) => vec![match (f[4], f[5]) { (0x10, 0x04) => 6, (0, 5) => 3, _ => 0 }, 0, 0],
            (3, 0) => vec![19, 0, 0],
            (3, 1) => b"PRO X SUPERLIGHT 2 "[f[4] as usize..].iter().copied().take(16).chain([0; 3]).collect(),
            (3, 2) => vec![3, 0, 0],
            (6, 1) => vec![81, 8, 1, 0],
            _ => return None,
        });
        a.resize(20, 0);
        Some(a)
    }

    #[test]
    fn logitech_slots() {
        let mut p = fake(logitech);
        assert_eq!(find_slot(&mut p, 1), None);
        let s = find_slot(&mut p, 2).unwrap();
        assert_eq!((s.name.as_str(), s.class), ("Logitech PRO X SUPERLIGHT 2", Class::Mouse));
        assert_eq!(read_slot(&mut p, &s), level(81, true));
        assert_eq!(read_slot(&mut fake(|_| None), &s), Reading::Silent);
    }

    #[test]
    fn controllers() {
        let mut f = vec![0u8; 78];
        (f[0], f[53]) = (1, 0x07);
        assert_eq!(sony_report(&f, 0x0ce6, false), Some((75, false)));
        (f[0], f[54]) = (0x31, 0x1a);
        assert_eq!(sony_report(&f, 0x0ce6, true), Some((100, true)));
        (f[0], f[30]) = (1, 0x1b);
        assert_eq!(sony_report(&f, 0x09cc, false), Some((100, true)));
        assert_eq!(sony_report(&f, 0x09cc, true), None);
    }

    #[test]
    fn places() {
        assert!(VENDOR.fits(0xff00, 1, None) && !VENDOR.fits(1, 2, None));
        assert!(NOVA.fits(0xffc0, 1, Some(3)) && !NOVA.fits(0xffc0, 1, Some(4)) && !NOVA.fits(0xffc0, 1, None));
        assert!(Place(None, None, Some(0)).fits(0x0c, 1, Some(0)));
    }
}
