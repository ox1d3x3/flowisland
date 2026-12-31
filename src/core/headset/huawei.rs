//! Huawei and Honor. `5A`, a length, a zero, a command, then numbered fields and a CRC-16. A field
//! sent without a value is a question.
use super::*;

const BATTERY: u16 = 0x0108;
const NOISE: u16 = 0x2b2a;
const WEAR: u16 = 0x2b11;
const DELAY: u16 = 0x2b6c;
const SOUND: u16 = 0x2b4a;

#[derive(Default)]
pub struct Huawei {
    b: Base,
}

fn message(command: u16, fields: &[(u8, &[u8])]) -> Vec<u8> {
    let mut body = command.to_be_bytes().to_vec();
    for (id, v) in fields {
        body.extend([*id, v.len() as u8]);
        body.extend(*v);
    }
    let mut b = vec![0x5a];
    b.extend((body.len() as u16 + 1).to_be_bytes());
    b.push(0);
    b.extend(body);
    b.extend(xmodem(&b).to_be_bytes());
    b
}

fn cut(b: &[u8]) -> Cut {
    match b {
        [0x5a, hi, lo, 0, ..] => {
            let n = u16::from_be_bytes([*hi, *lo]) as usize + 5;
            match b.get(..n) {
                _ if n < 8 => Cut::Junk,
                Some(m) if xmodem(&m[..n - 2]).to_be_bytes() != m[n - 2..] => Cut::Junk,
                _ => Cut::Message(n),
            }
        }
        [0x5a, rest @ ..] if rest.len() < 3 => Cut::More,
        _ => Cut::Junk,
    }
}

fn field(body: &[u8], id: u8) -> Option<&[u8]> {
    let mut rest = body;
    while let [i, n, tail @ ..] = rest {
        let v = tail.get(..*n as usize)?;
        if *i == id {
            return Some(v);
        }
        rest = &tail[*n as usize..];
    }
    None
}

impl Huawei {
    fn say(&mut self, command: u16, fields: &[(u8, &[u8])]) {
        self.b.out.push_back(message(command, fields));
    }
    fn ask(&mut self, command: u16) {
        match command {
            BATTERY => self.say(BATTERY, &[(1, &[]), (2, &[]), (3, &[])]),
            NOISE => self.say(NOISE, &[(1, &[]), (2, &[])]),
            WEAR => self.say(WEAR, &[(1, &[])]),
            c => self.say(c, &[(2, &[])]),
        }
    }
}

impl Driver for Huawei {
    fn start(&mut self, all: bool) {
        self.ask(BATTERY);
        if all {
            [NOISE, SOUND, WEAR, DELAY].into_iter().for_each(|c| self.ask(c));
        }
    }

    fn take(&mut self, bytes: &[u8]) {
        for m in self.b.frames(bytes, cut) {
            let command = u16::from_be_bytes([m[4], m[5]]);
            let d = &m[6..m.len() - 2];
            let st = &mut self.b.state;
            let one = |id| field(d, id).and_then(|v| v.first().copied());
            match command {
                BATTERY | 0x0127 => {
                    let flags = field(d, 3).unwrap_or(&[]);
                    let any = flags.contains(&1);
                    let on = |i: usize| if flags.len() == 3 { flags[i] == 1 } else { any };
                    match field(d, 2) {
                        // A side in its closed case, or a case that can't be reached, reads as 0.
                        Some(&[l, r, c]) if l | r != 0 => {
                            let part = |v: u8, i| Power::new(v, on(i)).filter(|p| p.level > 0);
                            st.power = Powers { left: part(l, 0), right: part(r, 1), case: part(c, 2), whole: None };
                        }
                        _ => {
                            if let Some(p) = one(1).and_then(|v| Power::new(v, any)) {
                                st.power = Powers { whole: Some(p), ..Default::default() };
                            }
                        }
                    }
                }
                NOISE => {
                    let Some(&[level, mode @ 0..=2]) = field(d, 1) else { continue };
                    let now = [OFF, CANCEL, HEAR][mode as usize];
                    st.offer(Topic::Noise, &[(CANCEL, "Noise cancelling"), (HEAR, "Transparency"), (OFF, "Off")], Some(now));
                    let s = Some(level).filter(|_| now == CANCEL);
                    st.offer(Topic::Strength, &[(3, "Dynamic"), (2, "Ultra"), (0, "General"), (1, "Cosy")], s);
                }
                WEAR => {
                    if let Some(v) = one(1) {
                        st.turn(Switch::Wear, v == 1);
                    }
                }
                DELAY => {
                    if let Some(v @ 0..=1) = one(2) {
                        st.turn(Switch::LowDelay, v == 1);
                    }
                }
                SOUND => {
                    if let Some(v) = one(2) {
                        st.offer(Topic::Sound, &[(5, "Balanced"), (2, "Bass"), (9, "Voices")], Some(v));
                    }
                }
                _ => {}
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        self.b.out.pop_front()
    }

    fn set(&mut self, s: Set) {
        match s {
            Set::Pick(Topic::Noise, id) => {
                let v = match id {
                    OFF => [0, 0],
                    CANCEL => [1, 0xff], // At the strength used last.
                    HEAR => [2, 2],
                    _ => return,
                };
                self.say(0x2b04, &[(1, &v)]);
                self.ask(NOISE);
            }
            Set::Pick(Topic::Strength, id @ 0..=3) => {
                self.say(0x2b04, &[(1, &[1, id])]);
                self.ask(NOISE);
            }
            Set::Pick(Topic::Sound, id @ (2 | 5 | 9)) => {
                self.say(0x2b49, &[(1, &[id])]);
                self.ask(SOUND);
            }
            Set::Turn(Switch::Wear, on) => {
                self.say(0x2b10, &[(1, &[on as u8])]);
                self.ask(WEAR);
            }
            Set::Turn(Switch::LowDelay, on) => {
                self.say(DELAY, &[(1, &[on as u8])]);
                self.ask(DELAY);
            }
            _ => {}
        }
    }

    fn state(&self) -> &State {
        &self.b.state
    }
}

#[test]
fn recorded_messages() {
    let mut d = Huawei::default();
    d.start(true);
    let m = sent(&mut d);
    assert_eq!(m[0], [0x5a, 0, 9, 0, 1, 8, 1, 0, 2, 0, 3, 0, 0xfb, 0xb9]);
    assert_eq!(m[1], [0x5a, 0, 7, 0, 0x2b, 0x2a, 1, 0, 2, 0, 0x1d, 0x33]);
    let battery = [0x5a, 0, 0x1b, 0, 1, 8, 1, 1, 0x53, 2, 3, 0x53, 0x53, 0x45, 3, 3, 1, 1, 1, 4, 2, 0x0a, 0x14, 5, 2, 1, 1, 6, 1, 0x0a, 0x9f, 0x73];
    d.take(&battery);
    assert_eq!((d.state().power.worn(), d.state().power.case), (Power::new(83, true), Power::new(69, true)));
    d.take(&[0x5a, 0, 0x0a, 0, 0x2b, 0x2a, 1, 2, 3, 1, 2, 1, 0, 0x70, 0x80]);
    assert_eq!((d.state().now(Topic::Noise), d.state().now(Topic::Strength)), (Some(CANCEL), Some(3)));
    d.take(&[0x5a, 0, 0x0a, 0, 0x2b, 0x2a, 1, 2, 4, 2, 2, 1, 0, 0x8c, 0x88]);
    assert_eq!((d.state().now(Topic::Noise), d.state().now(Topic::Strength)), (Some(HEAR), None));
    d.set(Set::Pick(Topic::Noise, OFF));
    assert_eq!(sent(&mut d)[0], message(0x2b04, &[(1, &[0, 0])]));
    survives(|| Box::new(Huawei::default()), &battery);
}
