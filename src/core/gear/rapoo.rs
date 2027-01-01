//! Rapoo's 4K and HSDM mice: a small memory, asked for over the control channel.
use super::*;
use crate::core::battery::Reading;

const REPORT: u8 = 0xba;
const RATE: u16 = 0x0880;
/// Seven values, then their number less one.
const ACROSS: u16 = 0x0888;
const UP: u16 = 0x08c8;
const STAGE: u16 = 0x0898;
const CODES: [(u8, u32); 7] = [(8, 125), (4, 250), (2, 500), (1, 1000), (0x84, 2000), (0x82, 4000), (0x81, 8000)];

pub struct Model {
    cable: bool,
    /// The later ones count their commands from another number.
    base: u8,
    most: u16,
}

pub fn model(pid: u16) -> Option<Model> {
    let cable = match pid >> 8 {
        0x12 => false,
        0x44 => true,
        _ => return None,
    };
    let base = match pid as u8 {
        0x00 | 0x02 | 0x03 | 0x05 | 0x07 | 0x10..=0x15 | 0x33 | 0x34 | 0x44 => 0xa0,
        0x17 | 0x21 | 0x23..=0x29 | 0x30 | 0x31 | 0x35 | 0x36 => 0xb0,
        _ => return None,
    };
    Some(Model { cable, base, most: if matches!(pid as u8, 0x33..=0x36 | 0x44) { 45_000 } else { 26_000 } })
}

/// What follows the status, or None while the mouse sleeps. Only questions are asked again.
fn ask(p: &mut dyn Port, m: &Model, command: u8, more: &[u8], again: bool) -> Option<Vec<u8>> {
    let mut f = vec![REPORT, if m.cable { 0xff } else { 0xa5 }, m.base + command];
    f.extend_from_slice(more);
    f.resize(32, 0);
    for _ in 0..if again { 3 } else { 1 } {
        p.pause(if m.cable { 5 } else { 35 });
        if !p.set_output(&f) {
            continue;
        }
        p.pause(if m.cable { 5 } else { 35 });
        for _ in 0..6 {
            let mut a = p.get_input(REPORT, 32)?;
            if a.first() == Some(&REPORT) {
                a.remove(0);
            }
            match a.first() {
                Some(1) if a.len() >= 28 => return Some(a[1..].to_vec()),
                Some(0 | 2) => p.pause(25),
                _ => break,
            }
        }
    }
    None
}

fn load(p: &mut dyn Port, m: &Model, address: u16, len: u8) -> Option<Vec<u8>> {
    let a = address.to_le_bytes();
    ask(p, m, 4, &[len, a[0], a[1], 0, 0], true).map(|b| b[3..3 + len as usize].to_vec())
}

fn store(p: &mut dyn Port, m: &Model, address: u16, data: &[u8]) -> Option<()> {
    let a = address.to_le_bytes();
    // Its answer may get lost on the way. What counts is what is read back.
    ask(p, m, 5, &[&[data.len() as u8, a[0], a[1], 0, 0], data].concat(), false);
    (load(p, m, address, data.len() as u8)? == data).then_some(())
}

struct Now {
    rate: u32,
    stages: Vec<u16>,
    at: u8,
}

/// None if the memory isn't laid out as expected, and then nothing is written either.
fn now(p: &mut dyn Port, m: &Model) -> Option<Now> {
    let code = load(p, m, RATE, 4)?[0];
    let b = load(p, m, ACROSS, 20)?;
    let rate = CODES.iter().find(|c| c.0 == code)?.1;
    let count = b[14] as usize + 1;
    let at = b[16];
    if count > 7 || at as usize >= count {
        return None;
    }
    let stages: Vec<u16> = b[..count * 2].chunks_exact(2).map(|w| u16::from_le_bytes([w[0], w[1]])).collect();
    stages.iter().all(|d| (10..=m.most).contains(d)).then_some(Now { rate, stages, at })
}

pub fn read(p: &mut dyn Port, pid: u16) -> Option<State> {
    let m = model(pid)?;
    let now = now(p, &m)?;
    let mut s = State::default();
    offer_rates(&mut s, |hz| hz <= if m.cable { 1000 } else { 4000 }, Some(now.rate));
    s.offer_named(Topic::Dpi, now.stages.iter().enumerate().map(|(i, d)| (i as u8, d.to_string().into())).collect(), Some(now.at));
    offer_steps(&mut s);
    Some(s)
}

pub fn set(p: &mut dyn Port, pid: u16, topic: Topic, n: u8) -> Option<()> {
    let m = model(pid)?;
    let now = now(p, &m)?;
    match topic {
        Topic::Rate => {
            let hz = *RATES.get(n as usize)?;
            if hz > if m.cable { 1000 } else { 4000 } {
                return None;
            }
            let mut b = load(p, &m, RATE, 4)?;
            b[0] = CODES.iter().find(|c| c.1 == hz)?.0;
            if m.cable {
                b[2] = b[0];
            }
            store(p, &m, RATE, &b)
        }
        Topic::Dpi if (n as usize) < now.stages.len() => {
            let mut b = load(p, &m, STAGE, 4)?;
            b[0] = n;
            store(p, &m, STAGE, &b)
        }
        Topic::DpiStep => {
            let to = (now.stages[now.at as usize] as i32 / 50 * 50 + STEPS.get(n as usize)?).clamp(50, m.most as i32) as u16;
            // Written by fours, so its neighbour goes along unchanged.
            let (four, half) = (now.at as u16 / 2 * 4, now.at as usize % 2 * 2);
            for table in [UP, ACROSS] {
                let mut b = load(p, &m, table + four, 4)?;
                b[half..half + 2].copy_from_slice(&to.to_le_bytes());
                store(p, &m, table + four, &b)?;
            }
            Some(())
        }
        _ => None,
    }
}

pub fn level(p: &mut dyn Port, pid: u16) -> Reading {
    match model(pid).and_then(|m| ask(p, &m, 10, &[], true)) {
        Some(a) if a[1] <= 100 => Reading::Level { percent: a[1], charging: a[0] > 1 },
        _ => Reading::Silent,
    }
}
