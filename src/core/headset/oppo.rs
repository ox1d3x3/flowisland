//! OnePlus, Oppo and Realme. `AA`, a length, two zeroes, a command, a counter, a length and the data.
use super::*;

const HELLO: u16 = 0x0100;
const BATTERY: u16 = 0x0106;
const NOISE: u16 = 0x010c;

pub struct Oppo {
    b: Base,
    count: u8,
    /// Realme numbers its noise modes in another way, so only the battery is read there.
    controls: bool,
}

fn message(command: u16, count: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![0xaa, data.len() as u8 + 7, 0, 0];
    b.extend(command.to_le_bytes());
    b.push(count);
    b.extend((data.len() as u16).to_le_bytes());
    b.extend(data);
    b
}

/// How many bytes the length takes and what it says. Seven bits a byte, the lowest first.
fn length(b: &[u8]) -> Option<(usize, usize)> {
    let a = *b.get(1)? as usize;
    if a < 0x80 { Some((1, a)) } else { Some((2, a & 0x7f | (*b.get(2)? as usize) << 7)) }
}

fn cut(b: &[u8]) -> Cut {
    if b[0] != 0xaa {
        return Cut::Junk;
    }
    match length(b) {
        None => Cut::More,
        Some((_, n)) if n < 7 => Cut::Junk,
        Some((w, n)) => match b.get(1 + w..1 + w + 7) {
            None => Cut::More,
            Some(h) if h[..2] != [0, 0] || u16::from_le_bytes([h[5], h[6]]) as usize != n - 7 => Cut::Junk,
            _ => Cut::Message(1 + w + n),
        },
    }
}

impl Oppo {
    pub fn new(name: &str) -> Self {
        Self { b: Base::default(), count: 0, controls: !name.to_lowercase().starts_with("realme") }
    }

    fn say(&mut self, command: u16, data: &[u8]) {
        self.count = self.count.wrapping_add(1);
        self.b.out.push_back(message(command, self.count, data));
    }

    fn power(&mut self, n: u8, d: &[u8]) {
        let p = &mut self.b.state.power;
        for e in d.as_chunks::<2>().0.iter().take(n as usize) {
            let v = Power::flagged(e[1]);
            match e[0] {
                1 => p.left = v,
                2 => p.right = v,
                // An empty case is one that can't be seen while its lid is closed.
                3 => p.case = v.filter(|v| v.level > 0 || v.charging),
                _ => {}
            }
        }
    }

    fn noise(&mut self, d: &[u8]) {
        let mask = d.iter().take(2).rev().fold(0u16, |m, b| m << 8 | *b as u16);
        let now = match mask.trailing_zeros() {
            0 | 3 => OFF,
            1 | 4..=7 | 11 => CANCEL,
            2 | 8 => HEAR,
            _ => return,
        };
        if self.controls {
            self.b.state.offer(Topic::Noise, &[(CANCEL, "Noise cancelling"), (HEAR, "Transparency"), (OFF, "Off")], Some(now));
        }
    }
}

impl Driver for Oppo {
    fn start(&mut self, all: bool) {
        self.say(HELLO, &[]);
        self.say(BATTERY, &[]);
        if all && self.controls {
            self.say(NOISE, &[1, 1]);
        }
    }

    fn take(&mut self, bytes: &[u8]) {
        for m in self.b.frames(bytes, cut) {
            let Some((w, _)) = length(&m) else { continue };
            let command = u16::from_le_bytes([m[3 + w], m[4 + w]]);
            match (command, &m[8 + w..]) {
                (0x8106, [0, n, d @ ..]) | (0x0204, [1, n, d @ ..]) => self.power(*n, d),
                (0x810c, [0, 1, 1, d @ ..]) | (0x0204, [3, 1, 1, d @ ..]) => self.noise(d),
                _ => {}
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        self.b.out.pop_front()
    }

    fn set(&mut self, s: Set) {
        if let (Set::Pick(Topic::Noise, id @ 0..=2), true) = (s, self.controls) {
            self.say(0x0404, &[1, 1, 1 << id]);
            self.say(NOISE, &[1, 1]);
        }
    }

    fn state(&self) -> &State {
        &self.b.state
    }
}

#[test]
fn battery_and_noise() {
    let mut d = Oppo::new("OnePlus Buds 4");
    d.start(true);
    assert_eq!(sent(&mut d)[1], [0xaa, 7, 0, 0, 6, 1, 2, 0, 0]);
    d.take(&message(0x8106, 2, &[0, 3, 1, 80, 2, 0x80 | 70, 3, 0]));
    let p = d.state().power;
    assert_eq!((p.left, p.right, p.case), (Power::new(80, false), Power::new(70, true), None));
    d.take(&message(0x810c, 3, &[0, 1, 1, 0, 1]));
    assert_eq!(d.state().now(Topic::Noise), Some(HEAR));
    d.take(&message(0x0204, 3, &[3, 1, 1, 0x10]));
    assert_eq!(d.state().now(Topic::Noise), Some(CANCEL));
    d.set(Set::Pick(Topic::Noise, HEAR));
    assert_eq!(sent(&mut d)[0][9..], [1, 1, 4]);
    let mut r = Oppo::new("realme Buds Air 6");
    r.take(&message(0x810c, 3, &[0, 1, 1, 2]));
    assert!(!r.state().has_controls());
    let long = message(0x8106, 2, &[0, 1, 1, 50]);
    survives(|| Box::new(Oppo::new("")), &long);
}
