//! Mice and keyboards whose receivers use a chip that many brands share: ATK, VXE, VGN,
//! Pulsar, G-Wolves, DAREU, Redragon, AULA, Royal Kludge and more.
//!
//! What each receiver expects was collected by Battery Hub (MIT, see NOTICE.md).
use super::battery::{exchange, Port, Reading};
use super::device::Class;

const ATK: u16 = 0x373b;
const VGN: u16 = 0x391d;
const COMPX: u16 = 0x3554;
const PULSAR: u16 = 0x3710;
const DAREU: u16 = 0x260d;
const CORSAIR: u16 = 0x1b1c;
/// Sold to many brands under one number.
const AREON: u16 = 0x25a7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The usual Compx mouse chip. `answers` is the collection that replies, where it is another one.
    Mouse { answers: Option<usize> },
    /// The Compx keyboard chip.
    Keyboard,
    Holtek { cable: bool },
    BitMouse,
}

/// A receiver this file can read, and which of its collections to talk to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub at: usize,
}

impl Found {
    pub fn class(&self) -> Class {
        if self.kind == Kind::Keyboard { Class::Keyboard } else { Class::Mouse }
    }
}

const KEYBOARDS: &[(u16, &[u16])] = &[
    (0x41e4, &[0x2001, 0x2004]),
    (0x3837, &[0x201b]),
    (VGN, &[0x2a01, 0x2a02]),
    (0x258a, &[0x027b, 0x024f, 0x027f, 0x0150, 0x0233, 0x01bb]),
    (0x379a, &[0xa006]),
];

/// These makers use other chips too, so each product is named.
const MICE: &[(u16, &[u16])] = &[
    (VGN, &[0x1005, 0x1a05, 0x101d, 0x1a1a, 0x1032, 0x102d, 0x1034, 0x1a2f, 0x1035, 0x1a30, 0x1036, 0x1a31, 0x1038, 0x1a32, 0x1039, 0x1a33]),
    (PULSAR, &[
        0x5406, 0x3414, 0x3510, 0x3527, 0x5504, 0x7507, 0x5501, 0x5502, 0x5503, 0x5407, 0x5601, 0x5603, 0x3415, 0x3501, 0x3502, 0x3503, 0x3504, 0x3505, 0x3506,
        0x3507, 0x3508, 0x3509, 0x3511, 0x3512, 0x3513, 0x3514, 0x3515, 0x3516, 0x3517, 0x3518, 0x3519, 0x3520, 0x3521, 0x3522, 0x3523, 0x3524, 0x3525, 0x3526,
        0x3528, 0x3529, 0x3601, 0x3603, 0x3604, 0x3605, 0x3606, 0x3607, 0x3608, 0x3609, 0x3610, 0x3611, 0x3612, 0x3613, 0x3614, 0x3615, 0x3618, 0x3619, 0x7501,
        0x7502, 0x7503, 0x7504, 0x7505, 0x7506, 0x7508, 0x7509, 0x7510, 0x7601, 0x7602, 0x7603, 0x7604, 0x7605, 0x9502, 0x9503, 0x9601,
    ]),
    (0x33e4, &[
        0x3854, 0x3850, 0x2791, 0x5391, 0x3591, 0x5618, 0x5619, 0x5418, 0x5419, 0x5219, 0x4718, 0x4719, 0x3619, 0x3519, 0x1619, 0x2719, 0x2619, 0x4219, 0x2119,
        0x1719, 0x9929,
    ]),
    (DAREU, &[
        0x1074, 0x1084, 0x1108, 0x1107, 0x1114, 0x1115, 0x1112, 0x1117, 0x1118, 0x1283, 0x1135, 0x1134, 0x1136, 0x1154, 0x1153, 0x1185, 0x1196, 0x1217, 0x1156,
        0x1155, 0x1165, 0x1168, 0x1181, 0x1182, 0x1163, 0x1298, 0x1305, 0x1319, 0x1335, 0x1175, 0x1174, 0x1193, 0x1244, 0x1271, 0x1219, 0x1218, 0x1220, 0x1233,
        0x1235, 0x1287, 0x1304, 0x1328, 0x1227, 0x1226, 0x1238, 0x1237, 0x1295, 0x1316, 0x1337, 0x1246, 0x1245, 0x1259, 0x1284, 0x1286, 0x1302, 0x1303, 0x1329,
        0x1257, 0x1250, 0x1258, 0x1289, 0x1261, 0x1260, 0x1264, 0x1265, 0x1299, 0x1330, 0x1334, 0x1288, 0x1301, 0x1333, 0x1332, 0x1090,
    ]),
    (0x379a, &[
        0x3308, 0x3307, 0x3319, 0x3318, 0x3322, 0x3321, 0x0cf0, 0x0cef, 0x3331, 0x3330, 0x3328, 0x3327, 0x3608, 0x3607, 0x3901, 0x3900, 0x3904, 0x3903, 0x3907,
        0x3906, 0x3930, 0x3929, 0x0cec, 0x0ceb,
    ]),
    (0x35bb, &[0xd3fb, 0xd3fc, 0xd018, 0xd013, 0xd012, 0xd017, 0xd016, 0xd011, 0xd010, 0xd3fa, 0xd3fd]),
    (0x3770, &[0x0200, 0x0100]),
    (0x3299, &[0x00a7, 0x00a6]),
    (0x3367, &[0x1961, 0x1960, 0x1962]),
    (0x14a5, &[0xc009, 0xc010]),
    (0x046a, &[0x0330, 0x0332]),
    (0x3662, &[0x2012, 0x2011]),
    (CORSAIR, &[0x2b2a, 0x2b34, 0x2b35, 0x2b28, 0x2b29, 0x2b25]),
];

const HOLTEK: &[u16] = &[0x10f0, 0x10f1, 0x1178, 0x100f, 0x1010];
const HOLTEK_CABLES: &[u16] = &[0x10d8, 0x10ec, 0x112d, 0x100d, 0x10c6];
/// Other ATK products with a protocol of their own.
const ATK_OTHERS: &[u16] = &[0x1147, 0x1148, 0x1196, 0x1282, 0x1283, 0x108b, 0x108c, 0x1179, 0x11b5, 0x1156, 0x1242, 0x1244, 0x1255];
/// These count to ten without saying so.
const TENTHS: &[u16] = &[0xfa3f, 0xfa07, 0xfa08, 0xfa4a, 0xfa55, 0xfa56];
/// The makers' own software works these out from the voltage.
const BY_VOLTAGE: &[u16] = &[0xf54c, 0xf54f, 0xf54d, 0xf517, 0xf5f4, 0xf5f7, 0xf515, 0xf5f6];

fn listed(list: &[(u16, &[u16])], vid: u16, pid: u16) -> bool {
    list.iter().any(|(v, p)| *v == vid && p.contains(&pid))
}

/// Recognises a receiver by its numbers and the pages and usages of its collections.
pub fn find(vid: u16, pid: u16, places: &[(u16, u16)]) -> Option<Found> {
    let at = |page, usage| places.iter().position(|p| *p == (page, usage));
    let command = at(0xff02, 2).or_else(|| places.iter().position(|p| vid == COMPX && p.0 == 0xff02));
    let found = |kind, at: Option<usize>| at.map(|at| Found { kind, at });
    if (vid, pid) == (COMPX, 0xfa09) || listed(KEYBOARDS, vid, pid) {
        return found(Kind::Keyboard, command);
    }
    if vid == ATK {
        if HOLTEK.contains(&pid) || HOLTEK_CABLES.contains(&pid) {
            return found(Kind::Holtek { cable: HOLTEK_CABLES.contains(&pid) }, at(0xff10, 1));
        }
        if ATK_OTHERS.contains(&pid) {
            return None;
        }
    }
    let answers = places.iter().position(|p| p.0 == 0xff01);
    let mouse = match vid {
        COMPX => pid != 0xfa0a, // A keyboard with a flag of its own.
        // The whole layout is what tells this chip from the others these numbers are used for.
        ATK | 0x379a if at(0xff04, 2).is_some() => true,
        AREON => at(0xff04, 2).is_some() || answers.is_some(),
        DAREU if at(0xff04, 2).is_some() => true,
        _ => listed(MICE, vid, pid),
    };
    if mouse && command.is_some() {
        return found(Kind::Mouse { answers }, command);
    }
    if vid == ATK { found(Kind::BitMouse, at(0xff05, 1)) } else { None }
}

/// What to call it. Receivers often only say "2.4G Receiver", which helps nobody.
pub fn name(vid: u16, product: &str, class: Class) -> String {
    let brand = match vid {
        ATK => "ATK",
        VGN => "VGN",
        PULSAR => "Pulsar",
        DAREU => "DAREU",
        CORSAIR => "Corsair",
        0x33e4 => "G-Wolves",
        0x379a => "HATOR",
        0x35bb => "HECATE",
        0x3770 => "Hitscan",
        0x3299 => "ENDORFY",
        0x3367 => "Endgame Gear",
        0x14a5 => "iRocks",
        0x046a => "CHERRY",
        0x24ae => "Rapoo",
        0x0b05 => "ASUS",
        0x3434 => "Keychron",
        0x31e3 => "Wooting",
        0x372e => "AULA",
        0x3662 => "Pwnage",
        0x41e4 | 0x3837 => "MCHOSE",
        _ => "",
    };
    telling_name(brand, product, class)
}

/// The name a device gives itself, if that says anything, with its maker's in front.
pub fn telling_name(brand: &str, product: &str, class: Class) -> String {
    const PLAIN: &[&str] = &["dongle", "receiver", "nano", "usb", "2.4g", "2.4ghz", "1k", "2k", "4k", "8k", "wireless", "device", "hid", "compx", "gen.2"];
    let words: Vec<&str> = product.split([' ', '_']).filter(|w| !w.is_empty() && !PLAIN.contains(&w.to_lowercase().as_str())).collect();
    let kind = match class { Class::Keyboard => "keyboard", Class::Controller => "controller", Class::Headset => "headset", _ => "mouse" };
    let telling = words.iter().any(|w| !w.eq_ignore_ascii_case(brand) && !["mouse", "keyboard", "gaming", "controller", "headset"].contains(&w.to_lowercase().as_str()));
    let known = words.join(" ");
    match (telling, brand) {
        (true, b) if known.to_lowercase().contains(&b.to_lowercase()) => known,
        (true, b) => format!("{b} {known}"),
        (false, "") => format!("Wireless {kind}"),
        (false, b) => format!("{b} {kind}"),
    }
}

/// `answers` is the second collection of a `Kind::Mouse` that has one.
pub fn read(f: Found, vid: u16, pid: u16, main: &mut dyn Port, answers: Option<&mut dyn Port>) -> Reading {
    match f.kind {
        Kind::Keyboard => match keyboard(main) {
            // Some mice sit behind the same number.
            Reading::Silent if vid == COMPX => mouse(main, answers, vid, pid),
            r => r,
        },
        Kind::Mouse { .. } => mouse(main, answers, vid, pid),
        Kind::Holtek { cable } => holtek(main, cable),
        Kind::BitMouse => bitmouse(main),
    }
}

// ---- Compx mice: 17 bytes that add up to 0x55 ----

const LEVEL: u8 = 4;
const PRESENT: u8 = 3;

fn compx(command: u8) -> [u8; 17] {
    let mut f = [0; 17];
    (f[0], f[1], f[16]) = (8, command, 0x55 - 8 - command);
    f
}

#[derive(Debug, PartialEq)]
enum Said {
    Present(bool),
    Level { percent: u8, charging: bool, mv: u16 },
}

fn compx_said(f: &[u8], tenths: bool, two: bool) -> Option<Said> {
    if f.len() < 10 {
        return None;
    }
    match (f[0], f[1]) {
        (8 | 9, PRESENT) if f.len() >= 17 && f[6] < 2 => {
            let sum = f[..16].iter().fold(0u8, |a, b| a.wrapping_add(*b));
            (0x55u8.wrapping_sub(sum) == f[16]).then_some(Said::Present(f[6] == 1))
        }
        (8, LEVEL) => {
            // An empty frame means "not ready yet".
            let level = if tenths && f[6] <= 10 { f[6] * 10 } else { f[6] };
            let charging = level < 100 && (f[7] == 1 || two && f[7] == 2);
            (1..=100).contains(&level).then_some(Said::Level { percent: level, charging, mv: u16::from_be_bytes([f[8], f[9]]) })
        }
        (9, LEVEL) => {
            let l = f[6] & 0x7f;
            let level = if (tenths || f[5] == 1 || f[4] == 10) && l <= 10 { l * 10 } else { l };
            (1..=100).contains(&level).then_some(Said::Level { percent: level, charging: level < 100 && (f[7] != 0 || f[6] & 0x80 != 0), mv: 0 })
        }
        _ => None,
    }
}

/// 5 % per step, the way Pulsar's own software counts.
fn by_voltage(mv: u16, charging: bool) -> Option<u8> {
    const STEPS: [u16; 21] = [
        3050, 3420, 3480, 3540, 3600, 3660, 3720, 3760, 3800, 3840, 3880, 3920, 3940, 3960, 3980, 4000, 4020, 4040, 4060, 4080, 4110,
    ];
    let Some(i) = STEPS.iter().position(|s| mv < *s) else { return Some(if charging { 99 } else { 100 }) };
    let low = STEPS[i.checked_sub(1)?];
    let level = (i as f32 - 1.0) * 5.0 + (mv - low) as f32 * 5.0 / (STEPS[i] - low) as f32;
    Some((level.round() as u8).max(1))
}

/// Ways to put a question to the receiver.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Report,
    Feature,
}

fn mouse(main: &mut dyn Port, answers: Option<&mut dyn Port>, vid: u16, pid: u16) -> Reading {
    let tenths = vid == AREON && TENTHS.contains(&pid);
    let two = matches!(vid, DAREU | CORSAIR);
    let r = if main.listens() {
        talk(&mut |c, way| if way == Way::Report { main.send(&compx(c)).then(|| main.read(120)) } else { None }, tenths, two)
    } else if let Some(answers) = answers {
        while answers.read(0).is_some() {}
        talk(&mut |c, way| {
            let ask = compx(c);
            let sent = if way == Way::Feature { main.set_feature(&ask) } else { main.send(&ask) };
            sent.then(|| answers.read(120))
        }, tenths, two)
    } else {
        talk(&mut |c, way| {
            let ask = compx(c);
            if way == Way::Report || !main.set_feature(&ask) {
                return None;
            }
            for _ in 0..4 {
                main.pause(60);
                match main.get_feature(8, 17) {
                    // Our own question read back is no answer.
                    Some(f) if f.starts_with(&ask) => {}
                    f => return Some(f),
                }
            }
            Some(None)
        }, tenths, two)
    };
    match r {
        Some((percent, charging, mv)) => {
            let voltage = vid == PULSAR || vid == COMPX && BY_VOLTAGE.contains(&pid);
            let percent = if voltage && mv > 0 { by_voltage(mv, charging).unwrap_or(percent) } else { percent };
            Reading::Level { percent, charging }
        }
        None => Reading::Silent,
    }
}

/// Asks whether the mouse is there and then for its level. The firmware misses many
/// questions, and says a sleeping mouse is absent, so one refusal is not believed.
fn talk(ask: &mut dyn FnMut(u8, Way) -> Option<Option<Vec<u8>>>, tenths: bool, two: bool) -> Option<(u8, bool, u16)> {
    let mut way = Way::Feature;
    let (mut absent, mut present) = (0, None);
    for turn in 0..20 {
        // Some never say whether the mouse is there: ask those for the level anyway.
        let command = if present == Some(true) || present.is_none() && turn % 2 == 1 { LEVEL } else { PRESENT };
        let first = match ask(command, way) {
            Some(f) => f,
            None => {
                way = if way == Way::Feature { Way::Report } else { return None };
                ask(command, way)?
            }
        };
        match first.and_then(|f| compx_said(&f, tenths, two)) {
            Some(Said::Level { percent, charging, mv }) => return Some((percent, charging, mv)),
            Some(Said::Present(true)) => (present, absent) = (Some(true), 0),
            Some(Said::Present(false)) => {
                present = Some(false);
                absent += 1;
                if absent == 3 { return None }
            }
            None => {}
        }
    }
    None
}

// ---- Compx keyboards: 20 bytes ending in their sum ----

fn keyboard(p: &mut dyn Port) -> Reading {
    let frame = |a: u8, b: u8| {
        let mut f = [0u8; 20];
        (f[0], f[1], f[2]) = (0x13, a, b);
        f[19] = 0x13u8.wrapping_add(a).wrapping_add(b);
        f
    };
    for (a, b) in [(5, 1), (0x4a, 1), (0x4a, 0), (0x4a, 1)] {
        if let Some(r) = exchange(p, &frame(a, b), 20, 350, keyboard_said) {
            return r;
        }
    }
    Reading::Silent
}

fn keyboard_said(f: &[u8]) -> Option<Reading> {
    if f.len() < 20 || f[0] != 0x13 || f[..19].iter().fold(0u8, |a, b| a.wrapping_add(*b)) != f[19] {
        return None;
    }
    let (level, flags) = match (f[1], f[2]) {
        (0x4a | 0xca, 1) if f[3..5] == [0, 2] => (f[5], f[6]),
        (0x0a, 1) if f[4..6] == [4, 5] => (f[6], f[7]),
        (0x0a, 1) if f[4..7] == [4, 2, 0] => return Some(Reading::Off),
        _ => return None,
    };
    (1..=100).contains(&level).then_some(Reading::Level { percent: level, charging: flags & 0xf0 != 0 && flags & 0x0f == 0 })
}

// ---- ATK's other two chips ----

fn holtek(p: &mut dyn Port, cable: bool) -> Reading {
    while p.read(0).is_some() {}
    if !p.set_feature(&[0, 0x82, 0, 0, 0, 0, 0, 0, 0]) {
        return Reading::Silent;
    }
    for _ in 0..15 {
        if let Some(r) = p.read(100).and_then(|f| holtek_said(&f, cable)) {
            return r;
        }
    }
    Reading::Silent
}

fn holtek_said(f: &[u8], cable: bool) -> Option<Reading> {
    if f.len() < 9 || f[0] != 0x82 {
        return None;
    }
    let level = f[8] & 0x7f;
    if !cable && f.get(9) == Some(&0) || !(1..=100).contains(&level) {
        return (!cable).then_some(Reading::Off);
    }
    Some(Reading::Level { percent: level, charging: f[8] & 0x80 != 0 })
}

fn bitmouse(p: &mut dyn Port) -> Reading {
    let mut ask = |command: u8| {
        let mut f = [0u8; 64];
        (f[0], f[2], f[3], f[5], f[6], f[7]) = (8, 0x72, 2, 1, command, 1);
        f[1] = f[2..].iter().fold(0, |a, b| a.wrapping_add(*b));
        // 2 is busy and ff an error.
        exchange(p, &f, 64, 800, |a| (a.len() > 7 && a[5] == command && !matches!(a[2], 2 | 0xff)).then(|| a[7]))
    };
    match ask(7) {
        Some(percent @ 1..=100) => Reading::Level { percent, charging: ask(15) == Some(1) },
        Some(_) => Reading::Off,
        None => Reading::Silent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Answers through `answer`; the flags say which kinds of report it takes.
    struct Fake<'a> {
        answer: &'a mut dyn FnMut(&[u8]) -> Option<Vec<u8>>,
        reports: bool,
        features: bool,
        queue: VecDeque<Vec<u8>>,
        feature: Option<Vec<u8>>,
    }
    impl Port for Fake<'_> {
        fn listens(&self) -> bool { self.reports }
        fn send(&mut self, f: &[u8]) -> bool {
            if self.reports { self.queue.extend((self.answer)(f)) }
            self.reports
        }
        fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.queue.pop_front() }
        fn set_feature(&mut self, f: &[u8]) -> bool {
            if self.features {
                self.feature = (self.answer)(f);
                self.queue.extend(self.feature.clone());
            }
            self.features
        }
        fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { self.feature.clone() }
        fn pause(&mut self, _: u32) {}
    }
    fn fake(answer: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>>, reports: bool, features: bool) -> Fake<'_> {
        Fake { answer, reports, features, queue: VecDeque::new(), feature: None }
    }
    const fn level(percent: u8, charging: bool) -> Reading {
        Reading::Level { percent, charging }
    }
    fn present(yes: u8) -> Vec<u8> {
        let mut f = compx(PRESENT).to_vec();
        f[6] = yes;
        f[16] = f[16].wrapping_sub(yes);
        f
    }
    fn charge(id: u8, percent: u8, charging: u8) -> Vec<u8> {
        let mut f = vec![id, 4, 0, 0, 0, 2, percent, charging, 0x0f, 0xf4];
        f.resize(17, 0);
        f
    }
    const MOUSE: Found = Found { kind: Kind::Mouse { answers: None }, at: 0 };
    const LAYOUT: &[(u16, u16)] = &[(1, 6), (0xff02, 2), (0xff04, 2)];

    #[test]
    fn requests_match_the_documented_ones() {
        assert_eq!((compx(LEVEL)[16], compx(PRESENT)[16]), (0x49, 0x4a));
    }

    #[test]
    fn mouse_awake_asleep_and_charging() {
        let mut turn = 0;
        // Misses the first question, as the real ones do.
        let mut awake = |f: &[u8]| { turn += 1; if turn == 1 { None } else if f[1] == 3 { Some(present(1)) } else { Some(charge(8, 85, 0)) } };
        assert_eq!(read(MOUSE, ATK, 0x1085, &mut fake(&mut awake, true, false), None), level(85, false));
        assert_eq!(read(MOUSE, ATK, 0x1085, &mut fake(&mut |f| (f[1] == 3).then(|| present(0)), true, false), None), Reading::Silent);
        assert_eq!(read(MOUSE, ATK, 0x1085, &mut fake(&mut |f| (f[1] == 4).then(|| charge(8, 40, 1)), true, false), None), level(40, true));
        assert_eq!(read(MOUSE, ATK, 0x1085, &mut fake(&mut |_| None, true, false), None), Reading::Silent);
        // On its cable at 100 % it is full, not charging.
        assert_eq!(read(MOUSE, ATK, 0x1085, &mut fake(&mut |_| Some(charge(8, 100, 1)), true, false), None), level(100, false));
    }

    #[test]
    fn mouse_through_features_and_a_second_collection() {
        let mut a = |f: &[u8]| Some(if f[1] == 3 { present(1) } else { charge(8, 61, 0) });
        assert_eq!(read(MOUSE, AREON, 0xfa7c, &mut fake(&mut a, false, true), None), level(61, false));
        struct Split(VecDeque<Vec<u8>>);
        let shared = std::cell::RefCell::new(Split(VecDeque::new()));
        let mut ask = |f: &[u8]| { shared.borrow_mut().0.extend((f[1] == 4).then(|| charge(9, 7, 0))); None };
        let mut main = fake(&mut ask, false, true);
        struct Second<'a>(&'a std::cell::RefCell<Split>);
        impl Port for Second<'_> {
            fn send(&mut self, _: &[u8]) -> bool { false }
            fn read(&mut self, _: u32) -> Option<Vec<u8>> { self.0.borrow_mut().0.pop_front() }
            fn set_feature(&mut self, _: &[u8]) -> bool { false }
            fn get_feature(&mut self, _: u8, _: usize) -> Option<Vec<u8>> { None }
            fn pause(&mut self, _: u32) {}
        }
        // fa07 counts to ten.
        assert_eq!(read(MOUSE, AREON, 0xfa07, &mut main, Some(&mut Second(&shared))), level(70, false));
    }

    #[test]
    fn keyboards() {
        let k = Found { kind: Kind::Keyboard, at: 0 };
        let sum = |mut f: Vec<u8>| { f.resize(19, 0); f.push(f.iter().fold(0u8, |a, b| a.wrapping_add(*b))); f };
        let push = sum(vec![0x13, 0x0a, 1, 0, 4, 5, 94, 0x10]);
        assert_eq!(read(k, COMPX, 0xfa09, &mut fake(&mut |f| (f[1] == 5).then(|| push.clone()), true, false), None), level(94, true));
        let reply = sum(vec![0x13, 0x4a, 1, 0, 2, 50, 0]);
        assert_eq!(read(k, 0x41e4, 0x2001, &mut fake(&mut |f| (f[1] == 0x4a).then(|| reply.clone()), true, false), None), level(50, false));
        let gone = sum(vec![0x13, 0x0a, 1, 0, 4, 2, 0]);
        assert_eq!(read(k, COMPX, 0xfa09, &mut fake(&mut |_| Some(gone.clone()), true, false), None), Reading::Off);
        // A mouse behind the keyboard receiver.
        assert_eq!(read(k, COMPX, 0xfa09, &mut fake(&mut |f| (f[0] == 8 && f[1] == 4).then(|| charge(8, 33, 0)), true, false), None), level(33, false));
    }

    #[test]
    fn other_atk_chips() {
        let h = Found { kind: Kind::Holtek { cable: false }, at: 0 };
        let mut a = |f: &[u8]| { assert_eq!(f[1], 0x82); Some(vec![0x82, 1, 2, 3, 4, 5, 6, 7, 0x80 | 72, 1]) };
        assert_eq!(read(h, ATK, 0x10f1, &mut fake(&mut a, true, true), None), level(72, true));
        assert_eq!(holtek_said(&[0x82, 1, 2, 3, 4, 5, 6, 7, 72, 0], false), Some(Reading::Off));
        assert_eq!(holtek_said(&[0x82, 1, 2, 3, 4, 5, 6, 7, 72, 0], true), Some(level(72, false)));
        let b = Found { kind: Kind::BitMouse, at: 0 };
        let mut a = |f: &[u8]| {
            assert_eq!(f[1], f[2..].iter().fold(0u8, |a, b| a.wrapping_add(*b)));
            Some(vec![8, 0, 0, 0, 1, f[6], 1, if f[6] == 7 { 85 } else { 0 }])
        };
        assert_eq!(read(b, ATK, 0x1040, &mut fake(&mut a, true, false), None), level(85, false));
    }

    #[test]
    fn recognises_receivers() {
        let kind = |vid, pid, places: &[(u16, u16)]| find(vid, pid, places).map(|f| f.kind);
        assert_eq!(kind(ATK, 0x1085, LAYOUT), Some(Kind::Mouse { answers: None }));
        assert_eq!(find(ATK, 0x1085, LAYOUT).unwrap().at, 1);
        assert_eq!(kind(ATK, 0x10f1, &[(0xff10, 1)]), Some(Kind::Holtek { cable: false }));
        assert_eq!(kind(ATK, 0x1111, &[(1, 2), (0xff05, 1)]), Some(Kind::BitMouse));
        assert_eq!(kind(ATK, 0x1147, LAYOUT), None);
        assert_eq!(kind(ATK, 0x1111, &[(1, 2)]), None);
        assert_eq!(kind(AREON, 0xfa07, &[(0xff02, 2), (0xff01, 0)]), Some(Kind::Mouse { answers: Some(1) }));
        assert_eq!(kind(AREON, 0x2420, &[(0xff02, 2)]), None);
        assert_eq!(kind(COMPX, 0xfa09, LAYOUT), Some(Kind::Keyboard));
        assert_eq!(kind(CORSAIR, 0x1b7f, LAYOUT), None);
    }

    #[test]
    fn names() {
        let n = |v, p| name(v, p, Class::Mouse);
        assert_eq!(n(ATK, "ATK Mouse 8K Dongle"), "ATK mouse");
        assert_eq!(n(ATK, "ATK A9 Nano Dongle"), "ATK A9");
        assert_eq!(n(ATK, "A9 Wireless"), "ATK A9");
        assert_eq!(n(COMPX, "2.4G Wireless Receiver"), "Wireless mouse");
        assert_eq!(n(COMPX, "VXE R1 Pro 1K Dongle"), "VXE R1 Pro");
        assert_eq!(name(0x41e4, "", Class::Keyboard), "MCHOSE keyboard");
    }

    #[test]
    fn voltage() {
        assert_eq!([3000, 3420, 3451, 4110, 4200].map(|v| by_voltage(v, false)), [None, Some(5), Some(8), Some(100), Some(100)]);
        assert_eq!(by_voltage(4200, true), Some(99));
        assert_eq!(by_voltage(3050, false), Some(1));
    }

    #[test]
    fn garbage_never_panics() {
        for len in 0..24 {
            for byte in [0u8, 1, 2, 5, 0x7f, 0x80, 0xff] {
                for head in [[8, 4], [9, 4], [8, 3], [0x13, 0x0a], [0x13, 0x4a], [0x82, 0]] {
                    let mut f = vec![byte; len];
                    for (a, b) in f.iter_mut().zip(head) { *a = b }
                    compx_said(&f, true, true);
                    keyboard_said(&f);
                    holtek_said(&f, false);
                }
            }
        }
    }
}
