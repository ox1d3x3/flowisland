//! Samsung Galaxy Buds from 2020 on. `FD`, a length, a message number, the data, a CRC-16 and `DD`.
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Noise {
    /// Off, cancelling, ambient and, on some, adaptive.
    Full(bool),
    /// Buds and Buds+ only have ambient sound, Buds Live only cancelling.
    None,
}

pub struct Samsung {
    b: Base,
    noise: Noise,
}

fn message(id: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![0xfd];
    b.extend((data.len() as u16 + 3).to_le_bytes());
    b.push(id);
    b.extend(data);
    let c = xmodem(&b[3..]);
    b.extend(c.to_le_bytes());
    b.push(0xdd);
    b
}

fn cut(b: &[u8]) -> Cut {
    match b {
        [0xfd, lo, hi, ..] => {
            let n = (u16::from_le_bytes([*lo, *hi]) & 0x3ff) as usize;
            match b.get(..n + 4) {
                _ if n < 3 => Cut::Junk,
                Some(m) if m[n + 3] != 0xdd || xmodem(&m[3..n + 1]).to_le_bytes() != m[n + 1..n + 3] => Cut::Junk,
                _ => Cut::Message(n + 4),
            }
        }
        [0xfd, ..] => Cut::More,
        _ => Cut::Junk,
    }
}

impl Samsung {
    pub fn new(name: &str) -> Self {
        let n = name.to_lowercase().replace(' ', "");
        let noise = if ["buds3pro", "buds4pro"].iter().any(|m| n.contains(m)) {
            Noise::Full(true)
        } else if ["budspro", "buds2", "budsfe", "buds3", "buds4"].iter().any(|m| n.contains(m)) {
            Noise::Full(false)
        } else {
            Noise::None
        };
        Self { b: Base::default(), noise }
    }

    fn say(&mut self, id: u8, data: &[u8]) {
        self.b.out.push_back(message(id, data));
    }

    fn power(&mut self, l: u8, r: u8, case: u8) {
        // 0 is a side that isn't connected.
        let part = |v| Power::new(v, false).filter(|p| p.level > 0);
        self.b.state.power = Powers { left: part(l), right: part(r), case: part(case), whole: None };
    }

    fn show_noise(&mut self, v: u8) {
        let Noise::Full(adaptive) = self.noise else { return };
        let mut o = vec![(CANCEL, "Noise cancelling"), (HEAR, "Ambient"), (OFF, "Off")];
        if adaptive {
            o.insert(1, (ADAPT, "Adaptive"));
            o[0].1 = "Cancelling";
        }
        // The buds' own numbers are the same as ours.
        if o.iter().any(|x| x.0 == v) {
            self.b.state.offer(Topic::Noise, &o, Some(v));
        }
    }
}

impl Driver for Samsung {
    fn start(&mut self, _: bool) {
        self.say(0x26, &[]); // They answer with everything at once.
    }

    fn take(&mut self, bytes: &[u8]) {
        for m in self.b.frames(bytes, cut) {
            let d = &m[4..m.len() - 3];
            match (m[3], d) {
                (0x61, d) if d.len() > 12 => {
                    self.power(d[2], d[3], d[7]);
                    if d[9] <= 5 {
                        let names = [(0, "Normal"), (1, "Bass boost"), (2, "Soft"), (3, "Dynamic"), (4, "Clear"), (5, "Treble boost")];
                        self.b.state.offer(Topic::Sound, &names, Some(d[9]));
                    }
                    self.show_noise(d[12]);
                }
                (0x60, d) if d.len() > 6 => self.power(d[1], d[2], d[6]),
                (0x77, [v, ..]) => self.show_noise(*v),
                _ => {}
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        self.b.out.pop_front()
    }

    fn set(&mut self, s: Set) {
        match s {
            Set::Pick(Topic::Noise, id @ 0..=3) if self.noise != Noise::None => self.say(0x78, &[id]),
            Set::Pick(Topic::Sound, id @ 0..=5) => self.say(0x86, &[id]),
            _ => return,
        }
        self.say(0x26, &[]);
    }

    fn state(&self) -> &State {
        &self.b.state
    }
}

#[test]
fn status_and_noise() {
    let mut d = Samsung::new("Galaxy Buds2 Pro (1A2B)");
    d.start(true);
    assert_eq!(sent(&mut d), [message(0x26, &[])]);
    d.take(&message(0x61, &[11, 0, 80, 75, 1, 0, 0x11, 60, 0, 3, 0, 0, 1, 0, 0]));
    assert_eq!((d.state().power.worn(), d.state().power.case), (Power::new(75, false), Power::new(60, false)));
    assert_eq!((d.state().now(Topic::Noise), d.state().now(Topic::Sound)), (Some(CANCEL), Some(3)));
    d.take(&message(0x77, &[2]));
    assert_eq!(d.state().now(Topic::Noise), Some(HEAR));
    d.take(&message(0x77, &[9]));
    assert_eq!(d.state().now(Topic::Noise), Some(HEAR));
    d.set(Set::Pick(Topic::Noise, OFF));
    assert_eq!(sent(&mut d)[0], message(0x78, &[0]));
    let mut plus = Samsung::new("Galaxy Buds+ (1A2B)");
    plus.take(&message(0x61, &[11, 0, 80, 75, 1, 0, 0x11, 60, 0, 3, 0, 0, 1, 0, 0]));
    assert_eq!(plus.state().now(Topic::Noise), None);
    survives(|| Box::new(Samsung::new("Galaxy Buds3 Pro")), &message(0x60, &[0, 80, 75, 1, 0, 0x11, 60]));
}
