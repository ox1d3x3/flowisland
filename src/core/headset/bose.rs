//! Bose QuietComfort, Ultra and 700. A message is a block, a function, what to do, a length and the
//! data. Nothing marks its start.
use super::*;

const GET: u8 = 1;
const SET_GET: u8 = 2;
const STATUS: u8 = 3;
const START: u8 = 5;
const RESULT: u8 = 6;

const HELLO: (u8, u8) = (0, 1);
const STEPS: (u8, u8) = (1, 5);
const LEVEL: (u8, u8) = (1, 6);
const TONE: (u8, u8) = (1, 7);
const WEAR: (u8, u8) = (1, 24);
const BATTERY: (u8, u8) = (2, 2);
const REPORTS: (u8, u8) = (9, 2);
const MODE: (u8, u8) = (31, 3);

const IMMERSE: u8 = 10;
const CINEMA: u8 = 11;

/// Bass, middle and treble of the sounds offered. The user's own comes last.
const TONES: [(u8, &str, [i8; 3]); 3] = [(0, "Flat", [0, 0, 0]), (1, "More bass", [6, 0, 0]), (2, "More treble", [0, 0, 6])];
const OWN: u8 = 3;

pub struct Bose {
    b: Base,
    /// The 700 has eleven steps of cancelling where others have modes.
    steps: bool,
    immersive: bool,
    /// Step and whether cancelling is on, for the 700.
    step: Option<(u8, u8, bool)>,
    strength: Option<u8>,
    own: Option<[i8; 3]>,
}

fn message(f: (u8, u8), op: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![f.0, f.1, op, data.len() as u8];
    b.extend(data);
    b
}

fn cut(b: &[u8]) -> Cut {
    match b {
        [block, ..] if *block > 0x30 => Cut::Junk,
        [_, _, op, ..] if op & 15 > 8 => Cut::Junk,
        [_, _, _, n, ..] => Cut::Message(4 + *n as usize),
        _ => Cut::More,
    }
}

impl Bose {
    pub fn new(name: &str) -> Self {
        let n = name.to_lowercase();
        Self { b: Base::default(), steps: n.contains("700"), immersive: n.contains("ultra") && !n.contains("open"), step: None, strength: None, own: None }
    }

    fn say(&mut self, f: (u8, u8), op: u8, data: &[u8]) {
        self.b.out.push_back(message(f, op, data));
    }

    fn modes(&mut self, now: u8) {
        let mut o = vec![(CANCEL, "Quiet"), (HEAR, "Aware")];
        if self.immersive {
            o.extend([(IMMERSE, "Immersion"), (CINEMA, "Cinema")]);
        }
        // A mode of the user's own is none of these.
        let now = [CANCEL, HEAR, IMMERSE, CINEMA].get(now as usize).copied().filter(|n| o.iter().any(|x| x.0 == *n));
        self.b.state.offer(Topic::Noise, &o, now);
    }
}

impl Driver for Bose {
    fn start(&mut self, all: bool) {
        // Some models stay silent until greeted.
        self.say(HELLO, GET, &[]);
        self.say(BATTERY, GET, &[]);
        if !all {
            return;
        }
        if self.steps {
            self.say(REPORTS, SET_GET, &[1, 0, 5, 2, 0x37]);
            self.say(STEPS, GET, &[]);
        } else {
            self.say(MODE, GET, &[]);
            self.say(LEVEL, GET, &[]);
        }
        self.say(TONE, GET, &[]);
        self.say(WEAR, GET, &[]);
    }

    fn take(&mut self, bytes: &[u8]) {
        for m in self.b.frames(bytes, cut) {
            if !matches!(m[2] & 15, STATUS | RESULT) {
                continue;
            }
            let d = &m[4..];
            match ((m[0], m[1]), d) {
                (BATTERY, [first, ..]) => {
                    let cells = d.as_chunks::<4>().0;
                    let p = &mut self.b.state.power;
                    if d.len() >= 8 && d.len() % 4 == 0 && cells.iter().all(|c| (1..=4).contains(&c[3])) {
                        let part = |id| cells.iter().find(|c| c[3] == id).and_then(|c| Power::new(c[0], false)).filter(|p| p.level > 0);
                        *p = Powers { left: part(2), right: part(1), case: part(3), whole: None };
                        p.whole = if p.worn().is_none() { part(4) } else { None };
                    } else if let Some(v) = Power::new(*first, false) {
                        *p = Powers { whole: Some(v), ..Default::default() };
                    }
                }
                (MODE, [i, ..]) if !self.steps => self.modes(*i),
                (LEVEL, [v @ 0..=3, ..]) if !self.steps => {
                    if *v != 0 {
                        self.strength = Some(*v);
                    }
                    let st = &mut self.b.state;
                    st.offer(Topic::Noise, &[(CANCEL, "Noise cancelling"), (OFF, "Off")], Some(if *v == 0 { OFF } else { CANCEL }));
                    st.offer(Topic::Strength, &[(1, "High"), (3, "Low"), (2, "Wind")], Some(*v).filter(|v| *v != 0));
                }
                (STEPS, [n, step, flags, ..]) if self.steps && *n > 1 => {
                    let on = flags & 1 == 1;
                    self.step = Some((*n, *step, on));
                    let now = if !on { OFF } else if *step + 1 >= *n { HEAR } else { CANCEL };
                    self.b.state.offer(Topic::Noise, &[(CANCEL, "Noise cancelling"), (HEAR, "Transparency"), (OFF, "Off")], Some(now));
                    // Step 0 cancels the most.
                    let near = if *step <= n / 4 { 0 } else { n / 2 };
                    self.b.state.offer(Topic::Strength, &[(0, "High"), (n / 2, "Mid")], Some(near).filter(|_| now == CANCEL));
                }
                (TONE, _) if d.len() >= 12 => {
                    let mut now = [0i8; 3];
                    for r in d.as_chunks::<4>().0 {
                        if let Some(b) = now.get_mut(r[3] as usize) {
                            *b = r[2] as i8;
                        }
                    }
                    let known = TONES.iter().find(|t| t.2 == now).map(|t| t.0);
                    if known.is_none() {
                        self.own = Some(now);
                    }
                    let mut o: Vec<_> = TONES.iter().map(|t| (t.0, t.1)).collect();
                    if self.own.is_some() {
                        o.push((OWN, "Your own"));
                    }
                    self.b.state.offer(Topic::Sound, &o, Some(known.unwrap_or(OWN)));
                }
                (WEAR, [v @ 0..=1, ..]) => self.b.state.turn(Switch::Wear, *v == 1),
                _ => {}
            }
        }
    }

    fn next(&mut self, _: f64) -> Option<Vec<u8>> {
        self.b.out.pop_front()
    }

    fn set(&mut self, s: Set) {
        let modes = self.b.state.choices.iter().any(|c| c.topic == Topic::Noise);
        let levels = self.b.state.choices.iter().any(|c| c.topic == Topic::Strength);
        match s {
            Set::Pick(t @ (Topic::Noise | Topic::Strength), id) if self.steps => {
                let Some((n, step, on)) = self.step else { return };
                let want = match (t, id) {
                    (Topic::Noise, OFF) => (step, 0),
                    (Topic::Noise, CANCEL) => (if step + 1 >= n { 0 } else { step }, 1),
                    (Topic::Noise, HEAR) => (n - 1, 1),
                    (Topic::Strength, id) if id < n => (id, 1),
                    _ => return,
                };
                self.say(STEPS, SET_GET, &[want.0, want.1]);
                if !on && want.1 == 1 {
                    self.say(STEPS, SET_GET, &[want.0, want.1]); // Switching on ignores the step the first time.
                }
                self.say(STEPS, GET, &[]);
            }
            Set::Pick(Topic::Noise, id) if levels => {
                let v = match id {
                    OFF => 0,
                    CANCEL => self.strength.unwrap_or(1),
                    _ => return,
                };
                self.say(LEVEL, SET_GET, &[v]);
                self.say(LEVEL, GET, &[]);
            }
            Set::Pick(Topic::Strength, id @ 1..=3) if levels => {
                self.say(LEVEL, SET_GET, &[id]);
                self.say(LEVEL, GET, &[]);
            }
            Set::Pick(Topic::Noise, id) if modes => {
                let Some(i) = [CANCEL, HEAR, IMMERSE, CINEMA].iter().position(|x| *x == id) else { return };
                self.say(MODE, START, &[i as u8, 0]);
                self.say(MODE, GET, &[]);
            }
            Set::Pick(Topic::Sound, id) => {
                let Some(t) = TONES.iter().find(|t| t.0 == id).map(|t| t.2).or(self.own.filter(|_| id == OWN)) else { return };
                for (band, v) in t.into_iter().enumerate() {
                    self.say(TONE, SET_GET, &[v as u8, band as u8]);
                }
                self.say(TONE, GET, &[]);
            }
            Set::Turn(Switch::Wear, on) => {
                self.say(WEAR, SET_GET, &[on as u8]);
                self.say(WEAR, GET, &[]);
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
    fn modes_and_batteries() {
        let mut d = Bose::new("Bose QC Ultra Earbuds");
        d.start(true);
        assert_eq!(sent(&mut d)[0], [0, 1, 1, 0]);
        d.take(&message(BATTERY, STATUS, &[80, 0, 0, 1, 70, 0, 0, 2, 50, 0, 0, 3, 70, 0, 0, 4]));
        assert_eq!((d.state().power.worn(), d.state().power.case), (Power::new(70, false), Power::new(50, false)));
        d.take(&message(MODE, STATUS, &[1]));
        assert_eq!(d.state().now(Topic::Noise), Some(HEAR));
        d.take(&message(LEVEL, 4, &[4])); // Refused: this model has no such setting.
        d.take(&message(MODE, STATUS, &[6]));
        assert_eq!((d.state().now(Topic::Noise), d.state().choices.len()), (None, 1));
        d.set(Set::Pick(Topic::Noise, CINEMA));
        assert_eq!(sent(&mut d)[0], [31, 3, 5, 2, 3, 0]);
        let mut d = Bose::new("Bose QC35 II");
        d.take(&message(BATTERY, STATUS, &[60]));
        d.take(&message(LEVEL, STATUS, &[3, 0x0b]));
        assert_eq!((d.state().power.worn(), d.state().now(Topic::Strength)), (Power::new(60, false), Some(3)));
        d.set(Set::Pick(Topic::Noise, OFF));
        d.set(Set::Pick(Topic::Noise, CANCEL));
        let m = sent(&mut d);
        assert_eq!((&m[0][..], &m[2][..]), (&[1, 6, 2, 1, 0][..], &[1, 6, 2, 1, 3][..]));
    }

    #[test]
    fn steps_of_the_700() {
        let mut d = Bose::new("Bose NC 700 Headphones");
        d.take(&message(STEPS, STATUS, &[11, 0, 1]));
        assert_eq!((d.state().now(Topic::Noise), d.state().now(Topic::Strength)), (Some(CANCEL), Some(0)));
        d.take(&message(STEPS, STATUS, &[11, 10, 0]));
        assert_eq!(d.state().now(Topic::Noise), Some(OFF));
        d.set(Set::Pick(Topic::Noise, HEAR));
        assert_eq!(sent(&mut d), [message(STEPS, SET_GET, &[10, 1]), message(STEPS, SET_GET, &[10, 1]), message(STEPS, GET, &[])]);
    }

    #[test]
    fn your_own_sound_comes_back() {
        let mut d = Bose::new("Bose QC45");
        let tone = |b: i8, m: i8, t: i8| message(TONE, STATUS, &[0xf6, 10, b as u8, 0, 0xf6, 10, m as u8, 1, 0xf6, 10, t as u8, 2]);
        d.take(&tone(3, -2, 1));
        assert_eq!(d.state().now(Topic::Sound), Some(OWN));
        d.take(&tone(0, 0, 0));
        assert_eq!(d.state().now(Topic::Sound), Some(0));
        d.set(Set::Pick(Topic::Sound, OWN));
        assert_eq!(sent(&mut d)[1], [1, 7, 2, 2, 0xfe, 1]);
        survives(|| Box::new(Bose::new("Bose 700")), &tone(1, 2, 3));
        survives(|| Box::new(Bose::new("Bose Ultra")), &message(BATTERY, STATUS, &[80, 0, 0, 1, 70, 0, 0, 2]));
    }
}
