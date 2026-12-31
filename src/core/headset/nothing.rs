//! Nothing and CMF. A message is `55`, two flag bytes, a command, a length, a counter, the data and,
//! if the flags say so, a CRC-16.
use super::*;

const BATTERY: u16 = 0xc007;
const NOISE: u16 = 0xc01e;
const WEAR: u16 = 0xc00e;
const DELAY: u16 = 0xc041;
const SOUND: u16 = 0xc01f;
const BASS: u16 = 0xc04e;
const SPATIAL: u16 = 0xc04f;

#[derive(Default)]
pub struct Nothing {
    b: Base,
    count: u8,
    /// Last noise cancelling strength, and what this model calls off.
    strength: Option<u8>,
    off: Option<u8>,
    bass: u8,
}

/// CRC-16 with polynomial A001, starting from FFFF.
fn crc(b: &[u8]) -> [u8; 2] {
    let mut c = 0xffffu16;
    for x in b {
        c ^= *x as u16;
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xa001 } else { c >> 1 };
        }
    }
    c.to_le_bytes()
}

fn message(command: u16, count: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![0x55, 0x60, 0x01];
    b.extend(command.to_le_bytes());
    b.extend((data.len() as u16).to_le_bytes());
    b.push(count);
    b.extend(data);
    b.extend(crc(&b));
    b
}

fn cut(b: &[u8]) -> Cut {
    if b[0] != 0x55 {
        return Cut::Junk;
    }
    if b.len() < 8 {
        return Cut::More;
    }
    let body = 8 + u16::from_le_bytes([b[5], b[6]]) as usize;
    let sum = if b[1] & 0x20 != 0 { 2 } else { 0 };
    match b.get(..body + sum) {
        Some(m) if sum == 2 && crc(&m[..body]) != m[body..] => Cut::Junk,
        _ => Cut::Message(body + sum),
    }
}

impl Nothing {
    fn say(&mut self, command: u16, data: &[u8]) {
        self.count = self.count.wrapping_add(1);
        self.b.out.push_back(message(command, self.count, data));
    }

    fn noise(&mut self, d: &[u8]) {
        let of = |kind: u8| d.as_chunks::<3>().0.iter().find(|t| t[0] == kind).map(|t| t[1]);
        self.strength = of(2).filter(|s| matches!(s, 1..=4)).or(self.strength);
        let Some(mode) = of(1) else { return };
        let now = match mode {
            1..=4 => {
                self.strength = Some(mode);
                CANCEL
            }
            0 | 5 => {
                self.off = Some(mode);
                OFF
            }
            7 | 0xfe => HEAR,
            _ => return,
        };
        self.b.state.offer(Topic::Noise, &[(CANCEL, "Noise cancelling"), (HEAR, "Transparency"), (OFF, "Off")], Some(now));
        let s = if now == CANCEL { self.strength } else { None };
        self.b.state.offer(Topic::Strength, &[(1, "High"), (2, "Mid"), (3, "Low"), (4, "Adaptive")], s);
    }
}

impl Driver for Nothing {
    fn start(&mut self, all: bool) {
        self.say(BATTERY, &[]);
        if all {
            self.say(NOISE, &[3]);
            for c in [SOUND, WEAR, DELAY, BASS, SPATIAL] {
                self.say(c, &[]);
            }
        }
    }

    fn take(&mut self, bytes: &[u8]) {
        for m in self.b.frames(bytes, cut) {
            // The top bit only tells a question from an answer.
            let command = u16::from_le_bytes([m[3], m[4]]) | 0x8000;
            let d = &m[8..8 + u16::from_le_bytes([m[5], m[6]]) as usize];
            let st = &mut self.b.state;
            match (command, d) {
                (BATTERY | 0xe001, [n, rest @ ..]) => {
                    let mut p = Powers::default();
                    for e in rest.as_chunks::<2>().0.iter().take(*n as usize) {
                        let v = Power::flagged(e[1]);
                        match e[0] {
                            2 => p.left = v,
                            3 => p.right = v,
                            4 => p.case = v,
                            1 | 6 => p.whole = v,
                            _ => {}
                        }
                    }
                    if p != Powers::default() {
                        st.power = p;
                    }
                }
                (NOISE | 0xe003, d) => self.noise(d),
                (WEAR, [n, rest @ ..]) => {
                    if let Some(e) = rest.as_chunks::<2>().0.iter().take(*n as usize).find(|e| e[0] == 1) {
                        st.turn(Switch::Wear, e[1] == 1);
                    }
                }
                (DELAY, [s @ (1 | 2), ..]) => st.turn(Switch::LowDelay, *s == 1),
                (SOUND, [p @ (0..=3 | 5), ..]) => {
                    st.offer(Topic::Sound, &[(0, "Balanced"), (3, "More bass"), (2, "More treble"), (1, "Voice"), (5, "Custom")], Some(*p));
                }
                (BASS, [on @ (0 | 1), level, ..]) => {
                    self.bass = *level;
                    st.turn(Switch::Bass, *on == 1);
                }
                (SPATIAL, [mode @ (0 | 1), _, ..]) => st.turn(Switch::Spatial, *mode == 1),
                _ => {}
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        self.b.out.pop_front()
    }

    fn set(&mut self, s: Set) {
        // Every change is followed by the question, so that the page shows what the earbuds really did.
        match s {
            Set::Pick(Topic::Noise, id) => {
                let mode = match id {
                    CANCEL => self.strength.unwrap_or(1),
                    HEAR => 7,
                    OFF => self.off.unwrap_or(5),
                    _ => return,
                };
                self.say(0xf00f, &[1, mode, 0]);
                self.say(NOISE, &[3]);
            }
            Set::Pick(Topic::Strength, id @ 1..=4) => {
                self.say(0xf00f, &[1, id, 0]);
                self.say(NOISE, &[3]);
            }
            Set::Pick(Topic::Sound, id @ (0..=3 | 5)) => {
                self.say(0xf010, &[id, 0]);
                self.say(SOUND, &[]);
            }
            Set::Turn(Switch::Wear, on) => {
                self.say(0xf004, &[1, 1, on as u8]);
                self.say(WEAR, &[]);
            }
            Set::Turn(Switch::LowDelay, on) => {
                self.say(0xf040, &[if on { 1 } else { 2 }, 0]);
                self.say(DELAY, &[]);
            }
            Set::Turn(Switch::Bass, on) => {
                // Levels go from 2 to 10. Some models say 0 while it is off.
                let level = if (2..=10).contains(&self.bass) { self.bass } else { 6 };
                self.say(0xf051, &[on as u8, level]);
                self.say(BASS, &[]);
            }
            Set::Turn(Switch::Spatial, on) => {
                self.say(0xf052, &[on as u8, 0]);
                self.say(SPATIAL, &[]);
            }
            _ => {}
        }
    }

    fn state(&self) -> &State {
        &self.b.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_recorded_messages() {
        for m in [&[0x55u8, 0x60, 0x01, 0x42, 0xc0, 0, 0, 0x03, 0xe0, 0xd1][..], &[0x55, 0x60, 0x01, 0x1e, 0xc0, 0x01, 0, 0x0c, 0x03, 0x98, 0x19]] {
            assert_eq!(crc(&m[..m.len() - 2]), m[m.len() - 2..]);
        }
        assert_eq!(message(NOISE, 12, &[3]), [0x55, 0x60, 0x01, 0x1e, 0xc0, 0x01, 0, 0x0c, 0x03, 0x98, 0x19]);
    }

    #[test]
    fn battery_of_each_part() {
        let mut d = Nothing::default();
        d.start(false);
        assert_eq!(sent(&mut d).len(), 1);
        d.take(&message(0x4007, 1, &[3, 2, 0x80 | 70, 3, 0x80 | 72, 4, 10]));
        let p = d.state().power;
        assert_eq!((p.worn(), p.case), (Power::new(70, true), Power::new(10, false)));
        d.take(&message(0xe001, 1, &[2, 2, 50, 3, 40]));
        assert_eq!(d.state().power.worn(), Power::new(40, false));
        d.take(&message(0x4007, 1, &[200, 6, 90]));
        assert_eq!(d.state().power.worn(), Power::new(90, false));
        // Some models leave the checksum out and say so.
        let mut m = message(0x4007, 1, &[1, 6, 33]);
        (m[1], m[2]) = (0x40, 0x01);
        m.truncate(m.len() - 2);
        d.take(&m);
        assert_eq!(d.state().power.worn(), Power::new(33, false));
    }

    #[test]
    fn noise_modes_and_back() {
        let mut d = Nothing::default();
        d.take(&message(0x401e, 1, &[1, 7, 0, 2, 3, 0]));
        assert_eq!((d.state().now(Topic::Noise), d.state().now(Topic::Strength)), (Some(HEAR), None));
        d.set(Set::Pick(Topic::Noise, CANCEL)); // At the strength used last.
        assert_eq!(sent(&mut d), [message(0xf00f, 1, &[1, 3, 0]), message(NOISE, 2, &[3])]);
        d.take(&message(0xe003, 1, &[1, 3, 0]));
        assert_eq!((d.state().now(Topic::Noise), d.state().now(Topic::Strength)), (Some(CANCEL), Some(3)));
        d.take(&message(0xe003, 1, &[1, 0, 0]));
        d.set(Set::Pick(Topic::Noise, OFF)); // Older models use 0, newer ones 5.
        assert_eq!(sent(&mut d)[0][8..11], [1, 0, 0]);
    }

    #[test]
    fn switches() {
        let mut d = Nothing::default();
        d.take(&message(0x400e, 1, &[1, 1, 1]));
        d.take(&message(0x4041, 1, &[2]));
        d.take(&message(0x404e, 1, &[0, 4]));
        d.take(&message(0x401f, 1, &[3]));
        d.take(&message(0x404f, 1, &[])); // This model has no spatial sound.
        let s = d.state();
        assert_eq!(s.switches, [(Switch::Wear, true), (Switch::Bass, false), (Switch::LowDelay, false)]);
        assert_eq!(s.now(Topic::Sound), Some(3));
        d.set(Set::Turn(Switch::Bass, true));
        d.set(Set::Turn(Switch::LowDelay, false));
        let m = sent(&mut d);
        assert_eq!((&m[0][8..10], &m[2][8..10]), (&[1, 4][..], &[2, 0][..]));
    }

    #[test]
    fn nonsense() {
        let mut good = message(0x4007, 1, &[2, 2, 50, 3, 40]);
        good.extend(message(0xe003, 2, &[1, 0x55, 9]));
        survives(|| Box::new(Nothing::default()), &good);
        let mut d = Nothing::default();
        d.take(&[0x55; 300]);
        d.take(&[0; 1100]);
        d.take(&good);
        assert_eq!(d.state().power.worn(), Power::new(40, false));
    }
}
