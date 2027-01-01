//! How Logitech's, Razer's and Sony's wireless devices report their battery over USB receivers. Only the conversation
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
    /// The last input report, asked for by number.
    fn get_input(&mut self, _number: u8, _len: usize) -> Option<Vec<u8>> { None }
    /// An ordinary report over the control channel, which some chips insist on.
    fn set_output(&mut self, _frame: &[u8]) -> bool { false }
    fn pause(&mut self, ms: u32);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    Level { percent: u8, charging: bool },
    /// The receiver answered that the device is off.
    Off,
    /// It is there and has no battery, or doesn't tell.
    Present,
    /// No answer: asleep, out of reach, or busy with its own software.
    Silent,
}

pub const LOGITECH: u16 = 0x046d;
pub const RAZER: u16 = 0x1532;
pub const SONY: u16 = 0x054c;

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

// ---- Razer: one 90-byte feature report for everything ----

pub fn razer(pid: u16) -> Option<&'static (u16, u8, &'static str, Class)> {
    razer::MODELS.iter().find(|m| m.0 == pid)
}

fn razer_ask(p: &mut dyn Port, transaction: u8, command: u8) -> Option<u8> {
    razer_call(p, transaction, 0x07, command, &[0, 0]).map(|a| a[1])
}

/// The answer to one question or order, without what is around it.
pub(super) fn razer_call(p: &mut dyn Port, transaction: u8, class: u8, command: u8, args: &[u8]) -> Option<Vec<u8>> {
    let mut r = [0u8; 91]; // Byte 0 is the report number.
    (r[2], r[6], r[7], r[8]) = (transaction, args.len() as u8, class, command);
    r[9..9 + args.len()].copy_from_slice(args);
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
                2 if (a[7], a[8]) == (class, command) => return Some(a[9..89].to_vec()),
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

pub(super) fn hidpp(p: &mut dyn Port, device: u8, index: u8, function: u8, params: &[u8]) -> Option<Vec<u8>> {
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

pub(super) fn feature(p: &mut dyn Port, device: u8, id: u16) -> Option<u8> {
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
    fn short_and_foreign_frames_never_panic() {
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
}
