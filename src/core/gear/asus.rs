//! ASUS ROG and TUF: 64 bytes that start with the command, answered with the same start.
use super::*;

const PROFILE: [u8; 2] = [0x12, 0x00];
const SETTINGS: [u8; 2] = [0x12, 0x04];
const CHOOSE: [u8; 2] = [0x50, 0x02];
const SET: [u8; 2] = [0x51, 0x31];
const SAVE: [u8; 2] = [0x50, 0x03];

pub struct Model {
    profiles: u8,
    /// DPI values in a profile. The rate follows them.
    stages: u8,
    /// DPI by one step of the sensor.
    step: u32,
    most: u32,
    /// Keeps both directions apart.
    both: bool,
    /// Where the profile in use stands.
    at: usize,
}

pub fn model(pid: u16) -> Option<Model> {
    let m = |profiles, stages, step, most| Some(Model { profiles, stages, step, most, both: false, at: 10 });
    match pid {
        0x1816 => m(3, 2, 50, 8200),
        0x1846 => m(3, 2, 50, 7200),
        0x1845 => m(3, 2, 50, 12_000),
        0x1877 | 0x18cd => m(3, 2, 100, 12_000),
        0x1847 => m(1, 2, 50, 5000),
        0x18b4 => m(3, 2, 50, 7200).map(|x| Model { at: 9, ..x }),
        0x18e1 => m(3, 4, 50, 6200),
        0x18e3 | 0x18e5 | 0x1958 => m(3, 4, 100, 16_000).map(|x| Model { at: 9, ..x }),
        0x1947 | 0x1949 | 0x1a03 => m(3, 4, 50, 16_000),
        0x195c | 0x195e | 0x1960 => m(3, 4, 100, 16_000),
        0x1977 | 0x1979 => m(5, 4, 50, 19_000),
        0x1a18 | 0x1a1a => m(5, 4, 100, 36_000).map(|x| Model { both: true, ..x }),
        0x1a66 | 0x1a68 | 0x1a92 => m(5, 4, 50, 36_000),
        0x1a88 => m(3, 4, 50, 12_000),
        0x1a9b => m(3, 4, 50, 8000),
        0x1c56 | 0x1c57 => m(5, 4, 50, 12_000).map(|x| Model { both: true, ..x }),
        _ => None,
    }
}

fn ask(p: &mut dyn Port, command: [u8; 2], more: &[u8]) -> Option<Vec<u8>> {
    let mut f = vec![0, command[0], command[1]];
    f.extend_from_slice(more);
    exchange(p, &f, 65, 400, |a| match a {
        [0xff, 0xaa, ..] => Some(None), // Asleep, or not possible.
        _ if a.len() >= 48 && a[..2] == command => Some(Some(a.to_vec())),
        _ => None,
    })?
}

/// The profile and the DPI value in use. A sleeping mouse answers with zeros.
fn place(p: &mut dyn Port, m: &Model) -> Option<(u8, u8)> {
    let a = ask(p, PROFILE, &[])?;
    let stage = a[11].checked_sub(1)?;
    (a[m.at] < m.profiles && stage < m.stages).then_some((a[m.at], stage))
}

fn word(b: &[u8], at: usize) -> u32 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u32
}

fn dpi(p: &mut dyn Port, m: &Model, stage: u8) -> Option<u32> {
    let a = ask(p, SETTINGS, &[if m.both { 2 } else { 0 }])?;
    let dpi = (word(&a, 4 + stage as usize * if m.both { 4 } else { 2 }) + 1) * m.step;
    (dpi <= m.most).then_some(dpi)
}

fn rate(p: &mut dyn Port, m: &Model) -> Option<u32> {
    let a = ask(p, SETTINGS, &[0])?;
    RATES[..4].get(a[4 + 2 * m.stages as usize] as usize).copied()
}

pub fn read(p: &mut dyn Port, pid: u16) -> Option<State> {
    let m = model(pid)?;
    let (profile, stage) = place(p, &m)?;
    let mut s = State::default();
    if m.profiles > 1 {
        s.offer_named(Topic::Profile, (0..m.profiles).map(|n| (n, (n + 1).to_string().into())).collect(), Some(profile));
    }
    if let Some(hz) = rate(p, &m) {
        offer_rates(&mut s, |hz| hz <= 1000, Some(hz));
    }
    if let Some(now) = dpi(p, &m, stage) {
        offer_common(&mut s, now as u16, |d| d as u32 <= m.most);
        offer_steps(&mut s);
    }
    Some(s)
}

pub fn set(p: &mut dyn Port, pid: u16, topic: Topic, n: u8) -> Option<()> {
    let m = model(pid)?;
    let (_, stage) = place(p, &m)?;
    match topic {
        Topic::Profile if n < m.profiles => {
            ask(p, CHOOSE, &[n])?;
            return (place(p, &m)?.0 == n).then_some(());
        }
        Topic::Rate if n < 4 => {
            rate(p, &m)?; // Only where the answer looks as expected.
            ask(p, SET, &[m.stages, 0, n, 0])?;
            (rate(p, &m)? == RATES[n as usize]).then_some(())?;
        }
        Topic::Dpi | Topic::DpiStep => {
            let now = dpi(p, &m, stage)?;
            let to = if topic == Topic::Dpi {
                labelled(&read(p, pid)?, topic, n)? as u32
            } else {
                let by = *STEPS.get(n as usize)?;
                (now as i32 + by.signum() * by.abs().max(m.step as i32)).clamp(100, m.most as i32) as u32
            };
            let steps = (to / m.step).max(1);
            let b = (steps as u16 - 1).to_le_bytes();
            ask(p, SET, &[stage, 0, b[0], b[1]])?;
            (dpi(p, &m, stage)? == steps * m.step).then_some(())?;
        }
        _ => return None,
    }
    // Or it would be forgotten when the mouse is switched off.
    ask(p, SAVE, &[]).map(|_| ())
}
