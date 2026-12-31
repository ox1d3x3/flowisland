//! The battery message of Google Fast Pair: a group, a code, a length and the data. The earbuds send
//! it by themselves when the channel opens, so nothing is ever sent to them.
use super::*;

#[derive(Default)]
pub struct FastPair {
    b: Base,
}

impl Driver for FastPair {
    fn start(&mut self, _: bool) {}

    fn take(&mut self, bytes: &[u8]) {
        let cut = |b: &[u8]| match b {
            [g, ..] if *g > 8 && *g != 0xff => Cut::Junk,
            [_, _, hi, lo, ..] => Cut::Message(4 + u16::from_be_bytes([*hi, *lo]) as usize),
            _ => Cut::More,
        };
        for m in self.b.frames(bytes, cut) {
            let p = &mut self.b.state.power;
            match m[..] {
                [3, 3, _, _, whole] => *p = Powers { whole: Power::flagged(whole), ..Default::default() },
                [3, 3, _, _, l, r, c] => *p = Powers { left: Power::flagged(l), right: Power::flagged(r), case: Power::flagged(c), whole: None },
                _ => {}
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        None
    }
    fn set(&mut self, _: Set) {}
    fn state(&self) -> &State {
        &self.b.state
    }
}

#[test]
fn battery() {
    let mut d = FastPair::default();
    d.take(&[3, 1, 0, 3, 1, 2, 3, 3, 3, 0]);
    d.take(&[3, 0x80 | 90, 60, 0x7f]);
    assert_eq!(d.state().power, Powers { left: Power::new(90, true), right: Power::new(60, false), case: None, whole: None });
    d.take(&[3, 3, 0, 1, 44]);
    assert_eq!(d.state().power.worn(), Power::new(44, false));
    survives(|| Box::new(FastPair::default()), &[3, 3, 0, 3, 90, 60, 0x7f, 3, 3, 0, 1, 44]);
}
