//! Sennheiser Momentum 4, Accentum and others of that generation. The framing is Qualcomm's GAIA,
//! version 3: `FF`, version, flags, length, vendor, command and data.
use super::*;

const VENDOR: [u8; 2] = [0x04, 0x95];
const BATTERY: u16 = 0x0603;
const CHARGING: u16 = 0x0602;
const CANCELLING: u16 = 0x1a05;
const HEARING: u16 = 0x1805;
const WEAR: u16 = 0x080d;
const BASS: u16 = 0x1009;

#[derive(Default)]
pub struct Sennheiser {
    b: Base,
    charging: bool,
    cancelling: Option<bool>,
    hearing: Option<bool>,
}

fn message(command: u16, data: &[u8]) -> Vec<u8> {
    let mut b = vec![0xff, 3, 0, data.len() as u8, VENDOR[0], VENDOR[1]];
    b.extend(command.to_be_bytes());
    b.extend(data);
    b
}

/// Where the vendor starts and how long the data is.
fn head(b: &[u8]) -> Option<(usize, usize)> {
    if b.get(2)? & 2 != 0 {
        Some((5, u16::from_be_bytes([*b.get(3)?, *b.get(4)?]) as usize))
    } else {
        Some((4, *b.get(3)? as usize))
    }
}

fn cut(b: &[u8]) -> Cut {
    if b[0] != 0xff || b.get(1).is_some_and(|v| !(1..=4).contains(v)) {
        return Cut::Junk;
    }
    match head(b) {
        Some((at, n)) => Cut::Message(at + 4 + n + (b[2] & 1) as usize),
        None => Cut::More,
    }
}

impl Sennheiser {
    fn say(&mut self, command: u16, data: &[u8]) {
        self.b.out.push_back(message(command, data));
    }
}

impl Driver for Sennheiser {
    fn start(&mut self, all: bool) {
        self.say(CHARGING, &[]);
        self.say(BATTERY, &[]);
        if all {
            for c in [CANCELLING, HEARING, WEAR, BASS] {
                self.say(c, &[]);
            }
        }
    }

    fn take(&mut self, bytes: &[u8]) {
        for m in self.b.frames(bytes, cut) {
            let Some((at, n)) = head(&m) else { continue };
            // Failures have both bits set and carry nothing of use.
            if m[at..at + 2] != VENDOR || m[at + 2] & 1 == 0 || (m[at + 2] & 1 == 1 && m[at + 3] & 0x80 != 0) {
                continue;
            }
            let command = u16::from_be_bytes([m[at + 2] & !1, m[at + 3]]);
            let Some(v) = m[at + 4..at + 4 + n].first().copied() else { continue };
            let st = &mut self.b.state;
            match command {
                CHARGING => {
                    self.charging = v != 0;
                    if let Some(p) = &mut st.power.whole {
                        p.charging = self.charging;
                    }
                }
                BATTERY => st.power.whole = Power::new(v, self.charging).or(st.power.whole),
                CANCELLING => self.cancelling = Some(v != 0),
                HEARING => self.hearing = Some(v != 0),
                WEAR => st.turn(Switch::Wear, v != 0),
                BASS => st.turn(Switch::Bass, v != 0),
                _ => {}
            }
            if let (Some(c), Some(h)) = (self.cancelling, self.hearing) {
                // Transparency only works while noise cancelling is on.
                let now = if !c { OFF } else if h { HEAR } else { CANCEL };
                st.offer(Topic::Noise, &[(CANCEL, "Noise cancelling"), (HEAR, "Transparency"), (OFF, "Off")], Some(now));
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        self.b.out.pop_front()
    }

    fn set(&mut self, s: Set) {
        match s {
            Set::Pick(Topic::Noise, id @ (OFF | CANCEL | HEAR)) => {
                self.say(0x1a04, &[(id != OFF) as u8]);
                self.say(0x1804, &[(id == HEAR) as u8]);
                self.say(CANCELLING, &[]);
                self.say(HEARING, &[]);
            }
            Set::Turn(Switch::Wear, on) => {
                self.say(0x080c, &[on as u8]);
                self.say(WEAR, &[]);
            }
            Set::Turn(Switch::Bass, on) => {
                self.say(0x1008, &[on as u8]);
                self.say(BASS, &[]);
            }
            _ => {}
        }
    }

    fn state(&self) -> &State {
        &self.b.state
    }
}

#[test]
fn answers_and_changes() {
    let mut d = Sennheiser::default();
    d.start(true);
    assert_eq!(sent(&mut d)[1], [0xff, 3, 0, 0, 4, 0x95, 6, 3]);
    d.take(&message(0x0702, &[1]));
    d.take(&message(0x0703, &[64]));
    assert_eq!(d.state().power.worn(), Power::new(64, true));
    d.take(&message(0x1b05, &[1]));
    assert!(d.state().choices.is_empty());
    d.take(&message(0x1905, &[1]));
    assert_eq!(d.state().now(Topic::Noise), Some(HEAR));
    // A refusal changes nothing, nor does our own question coming back.
    d.take(&message(0x1185, &[1]));
    d.take(&message(0x1009, &[1]));
    assert_eq!(d.state().is_on(Switch::Bass), None);
    // With a checksum and a long length.
    d.take(&[0xff, 3, 3, 0, 1, 4, 0x95, 0x11, 0x09, 1, 0x00]);
    assert_eq!(d.state().is_on(Switch::Bass), Some(true));
    d.set(Set::Pick(Topic::Noise, CANCEL));
    assert_eq!(sent(&mut d)[..2], [message(0x1a04, &[1]), message(0x1804, &[0])]);
    survives(|| Box::new(Sennheiser::default()), &message(0x0703, &[64]));
}
