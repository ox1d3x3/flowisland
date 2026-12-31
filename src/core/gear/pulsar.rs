//! Pulsar X3: 64 bytes each way as a feature report, with a sum at the end.
use super::*;

const ASK: u8 = 0x80;
const RATE: [u8; 2] = [1, 9];
const PROFILE: [u8; 2] = [2, 6];
const DPI: [u8; 2] = [5, 4];
const CODES: [(u8, u32); 7] = [(1, 125), (2, 250), (4, 500), (8, 1000), (0x10, 2000), (0x20, 4000), (0x40, 8000)];
/// Its number, then both directions.
const ROW: usize = 5;

pub fn known(pid: u16) -> bool {
    matches!(pid, 0x3409 | 0x3410 | 0x5402 | 0x5403)
}

pub fn frame(c: [u8; 2], len: u8, profile: u8, data: &[u8]) -> [u8; 65] {
    let mut f = [0; 65]; // The first one is the report's number.
    (f[2], f[3], f[4], f[7]) = (c[0], c[1], len, profile);
    f[8..8 + data.len()].copy_from_slice(data);
    let sum: u16 = f[1..63].iter().map(|b| *b as u16).sum();
    f[63..].copy_from_slice(&sum.to_le_bytes());
    f
}

fn ask(p: &mut dyn Port, c: [u8; 2], len: u8, profile: u8) -> Option<Vec<u8>> {
    let c = [c[0], c[1] | ASK];
    if !p.set_feature(&frame(c, len, profile, &[])) {
        return None;
    }
    p.pause(50);
    for _ in 0..40 {
        let a = p.get_feature(0, 65)?;
        if a.len() >= 65 && a[1] == 1 && a[2..4] == c && (profile == 0 || a[7] == profile) {
            return Some(a[7..].to_vec());
        }
        p.pause(20);
    }
    None
}

fn tell(p: &mut dyn Port, c: [u8; 2], len: u8, profile: u8, data: &[u8]) -> Option<()> {
    if !p.set_feature(&frame(c, len, profile, data)) {
        return None;
    }
    p.get_feature(0, 65); // The receiver only acts once it is asked.
    p.pause(300); // And forgets what follows sooner.
    Some(())
}

fn rate(p: &mut dyn Port) -> Option<u32> {
    let code = ask(p, RATE, 2, 0)?[1];
    CODES.iter().find(|c| c.0 == code).map(|c| c.1)
}

/// The profile in use and its DPI: the stage from 1, their number, and a row for each.
fn dpi(p: &mut dyn Port) -> Option<(u8, Vec<u8>)> {
    let a = ask(p, PROFILE, 1, 0)?;
    let profile = if a[1] != 0 { a[1] } else { a[0] };
    if !(1..=6).contains(&profile) {
        return None;
    }
    let mut b = ask(p, DPI, 0x15, profile)?[1..].to_vec();
    let (at, count) = (b[0], b[1]);
    if !(1..=6).contains(&count) || !(1..=count).contains(&at) {
        return None;
    }
    b.truncate(2 + count as usize * ROW);
    b[2..].chunks_exact(ROW).all(|r| (50..=32_000).contains(&across(r))).then_some((profile, b))
}

fn across(row: &[u8]) -> u16 {
    u16::from_le_bytes([row[1], row[2]])
}

pub fn read(p: &mut dyn Port) -> Option<State> {
    let mut s = State::default();
    if let Some(hz) = rate(p) {
        // Not every receiver can do more, and it doesn't tell.
        offer_rates(&mut s, |x| x <= hz.max(1000), Some(hz));
    }
    if let Some((_, b)) = dpi(p) {
        s.offer_named(Topic::Dpi, b[2..].chunks_exact(ROW).enumerate().map(|(i, r)| (i as u8, across(r).to_string().into())).collect(), Some(b[0] - 1));
        offer_steps(&mut s);
    }
    s.has_controls().then_some(s)
}

pub fn set(p: &mut dyn Port, topic: Topic, n: u8) -> Option<()> {
    if topic == Topic::Rate {
        let hz = *RATES.get(n as usize)?;
        if hz > rate(p)?.max(1000) {
            return None;
        }
        tell(p, RATE, 2, 0, &[CODES.iter().find(|c| c.1 == hz)?.0])?;
        return (rate(p)? == hz).then_some(());
    }
    let (profile, mut b) = dpi(p)?;
    match topic {
        Topic::Dpi if n < b[1] => b[0] = n + 1,
        Topic::DpiStep => {
            let row = 2 + (b[0] as usize - 1) * ROW;
            let to = (across(&b[row..]) as i32 / 50 * 50 + STEPS.get(n as usize)?).clamp(50, 26_000) as u16;
            let to = to.to_le_bytes();
            b[row + 1..row + ROW].copy_from_slice(&[to[0], to[1], to[0], to[1]]);
        }
        _ => return None,
    }
    tell(p, DPI, 0x21, profile, &b)?;
    (dpi(p)?.1 == b).then_some(())
}
