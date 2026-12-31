//! Sony headphones and earbuds, both generations. A frame is `3E`, a type, a counter, a length, the
//! data, a sum and `3C`. Every frame is confirmed by the other side before the next may go.
use super::*;

const COMMAND: u8 = 0x0c;
const ACK: u8 = 1;
/// Seconds before a frame that was not confirmed is sent again, and how often.
const PATIENCE: f64 = 1.0;
const TRIES: u8 = 3;
/// Ambient levels offered, on Sony's scale of 0 to 20.
const LEVELS: [(u8, &str); 3] = [(5, "Low"), (12, "Mid"), (20, "High")];

pub struct Sony {
    b: Base,
    v2: bool,
    all: bool,
    /// What the headphones can do, once they have said so.
    functions: Option<Vec<u8>>,
    seq: u8,
    acks: VecDeque<Vec<u8>>,
    /// Waiting to be confirmed: the frame, when it went and how often.
    flight: Option<(Vec<u8>, f64, u8)>,
    /// The last noise settings. A change sends them back with only that part altered.
    noise: Vec<u8>,
    sound: u8,
}

fn frame(kind: u8, seq: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![kind, seq];
    b.extend((data.len() as u32).to_be_bytes());
    b.extend(data);
    b.push(b.iter().fold(0u8, |s, x| s.wrapping_add(*x)));
    let mut out = vec![0x3e];
    for x in b {
        if (0x3c..=0x3e).contains(&x) {
            out.extend([0x3d, x & 0xef]);
        } else {
            out.push(x);
        }
    }
    out.push(0x3c);
    out
}

/// Type, counter and data, if the frame is sound.
fn open(f: &[u8]) -> Option<(u8, u8, Vec<u8>)> {
    let (mut b, mut it) = (Vec::new(), f.get(1..f.len() - 1)?.iter());
    while let Some(x) = it.next() {
        b.push(if *x == 0x3d { it.next()? | 0x10 } else { *x });
    }
    let sum = b.pop()?;
    let n = u32::from_be_bytes(b.get(2..6)?.try_into().ok()?) as usize;
    (b.len() - 6 == n && b.iter().fold(0u8, |s, x| s.wrapping_add(*x)) == sum).then(|| (b[0], b[1], b.split_off(6)))
}

fn cut(b: &[u8]) -> Cut {
    if b[0] != 0x3e {
        return Cut::Junk;
    }
    // Both markers are escaped inside a frame, so a second start means the first one broke off.
    match b[1..].iter().position(|x| matches!(x, 0x3c | 0x3e)) {
        Some(i) if b[i + 1] == 0x3c => Cut::Message(i + 2),
        Some(_) => Cut::Junk,
        None if b.len() > LONGEST => Cut::Junk,
        None => Cut::More,
    }
}

fn preset(id: u8) -> Cow<'static, str> {
    match id {
        0x00 => "Off".into(),
        0x10 => "Bright".into(),
        0x11 => "Excited".into(),
        0x12 => "Mellow".into(),
        0x13 => "Relaxed".into(),
        0x14 => "Vocal".into(),
        0x15 => "Treble".into(),
        0x16 => "Bass".into(),
        0x17 => "Speech".into(),
        0xa0 => "Manual".into(),
        0xa1..=0xa5 => format!("Custom {}", id - 0xa0).into(),
        _ => "".into(),
    }
}

impl Sony {
    pub fn new(v2: bool) -> Self {
        Self { b: Base::default(), v2, all: false, functions: None, seq: 0, acks: VecDeque::new(), flight: None, noise: vec![], sound: 0 }
    }

    fn say(&mut self, data: &[u8]) {
        self.b.out.push_back(data.to_vec());
    }

    fn has(&self, f: u8) -> bool {
        self.functions.as_ref().is_some_and(|v| v.contains(&f))
    }

    /// Which kind of noise control this model speaks of.
    fn noise_kind(&self) -> Option<u8> {
        let known: &[(u8, u8)] = if self.v2 { &[(0x6d, 0x19), (0x6b, 0x17), (0x6a, 0x16), (0x68, 0x15), (0x67, 0x22)] } else { &[(0x62, 2)] };
        known.iter().find(|k| self.has(k.0)).map(|k| k.1)
    }

    /// Asks for what this model has, going by its own list.
    fn ask(&mut self) {
        let batteries: &[(u8, u8)] = if self.v2 {
            &[(0x20, 0), (0x21, 1), (0x22, 2), (0x28, 8), (0x29, 9), (0x2a, 0x0a)]
        } else {
            &[(0x11, 0), (0x15, 1), (0x18, 2)]
        };
        for (f, t) in batteries {
            if self.has(*f) {
                self.say(&[if self.v2 { 0x22 } else { 0x10 }, *t]);
            }
        }
        if !self.all {
            return;
        }
        if let Some(t) = self.noise_kind() {
            self.say(&[0x66, t]);
        }
        let sound: &[(u8, u8)] = if self.v2 { &[(0x50, 0), (0x52, 2)] } else { &[(0x51, 1), (0x53, 3)] };
        if let Some((_, t)) = sound.iter().find(|s| self.has(s.0)) {
            self.sound = *t;
            self.say(&[0x50, *t, 1]);
            self.say(&[0x56, *t]);
        }
        let system: &[(u8, u8)] = if self.v2 { &[(0xf1, 1), (0xfc, 0x0c)] } else { &[(0xf3, 3), (0xf5, 5)] };
        for (f, t) in system {
            if self.has(*f) {
                self.say(&[0xf6, *t]);
            }
        }
    }

    /// Where the mode, voice and level are in the noise settings of the newer generation.
    fn places(kind: u8) -> Option<(Option<usize>, usize, usize)> {
        match kind {
            0x17 | 0x19 => Some((Some(4), 5, 6)),
            0x15 | 0x16 => Some((Some(4), 6, 7)),
            0x22 => Some((None, 4, 5)),
            _ => None,
        }
    }

    fn heard(&mut self, d: &[u8]) {
        let kind_here = self.noise_kind();
        let st = &mut self.b.state;
        match d {
            [0x01, ..] if self.functions.is_none() => self.say(&[6, 0]),
            [0x07, _, n, list @ ..] if self.functions.is_none() => {
                let step = if self.v2 { 2 } else { 1 };
                self.functions = Some(list.iter().step_by(step).take(*n as usize).copied().collect());
                self.ask();
            }
            [0x23 | 0x25, t, p @ ..] if self.v2 => Self::power(&mut st.power, *t & 7, p),
            [0x11 | 0x13, t, p @ ..] if !self.v2 => Self::power(&mut st.power, *t, p),
            [0x67 | 0x69, kind, ..] if Some(*kind) == kind_here => self.noise(d),
            [0x51, t, _, _, n, list @ ..] if *t == self.sound => {
                let (mut out, mut rest) = (Vec::new(), list);
                for _ in 0..(*n).min(24) {
                    let [id, len, tail @ ..] = rest else { break };
                    let Some(name) = tail.get(..*len as usize) else { break };
                    let name = Some(String::from_utf8_lossy(name).trim().to_string()).filter(|s| !s.is_empty()).map_or_else(|| preset(*id), Cow::from);
                    if !name.is_empty() {
                        out.push((*id, name));
                    }
                    rest = &tail[*len as usize..];
                }
                if !out.is_empty() {
                    let now = st.now(Topic::Sound);
                    st.offer_named(Topic::Sound, out, now);
                }
            }
            [0x57 | 0x59, t, id, ..] if *t == self.sound => st.expect(Set::Pick(Topic::Sound, *id)),
            // The newer generation says 0 for on.
            [0xf7 | 0xf9, 1, v, ..] if self.v2 => st.turn(Switch::Wear, *v == 0),
            [0xf7 | 0xf9, 0x0c, v, ..] if self.v2 => st.turn(Switch::Talk, *v == 0),
            [0xf7 | 0xf9, 3, _, v, ..] if !self.v2 => st.turn(Switch::Wear, *v == 1),
            [0xf7 | 0xf9, 5, _, v, ..] if !self.v2 => st.turn(Switch::Talk, *v == 1),
            _ => {}
        }
    }

    fn power(p: &mut Powers, kind: u8, d: &[u8]) {
        match (kind, d) {
            (0, [l, c, ..]) => p.whole = Power::new(*l, *c == 1),
            (1, [l, lc, r, rc, ..]) => {
                // 0 is a side that isn't connected.
                p.left = Power::new(*l, *lc == 1).filter(|p| p.level > 0);
                p.right = Power::new(*r, *rc == 1).filter(|p| p.level > 0);
            }
            (2, [l, c, ..]) => p.case = Power::new(*l, *c == 1).filter(|p| p.level > 0),
            _ => {}
        }
    }

    fn noise(&mut self, d: &[u8]) {
        let read = if self.v2 {
            let Some((mode, voice, level)) = Self::places(d[1]) else { return };
            let Some(&l) = d.get(level) else { return };
            let now = if d[3] != 1 { OFF } else if mode.is_none_or(|m| d[m] == 1) { HEAR } else { CANCEL };
            (mode.is_some(), now, d[voice] == 1, l)
        } else {
            let Some(&[effect, _, nc, _, voice, l]) = d.get(2..8) else { return };
            (true, if effect == 0 { OFF } else if nc != 0 { CANCEL } else { HEAR }, voice == 1, l)
        };
        self.noise = d.to_vec();
        let (cancels, now, voice, level) = read;
        let mut o = vec![(CANCEL, "Noise cancelling"), (HEAR, "Ambient sound"), (OFF, "Off")];
        if !cancels {
            o.remove(0);
        }
        let st = &mut self.b.state;
        st.offer(Topic::Noise, &o, Some(now));
        let near = LEVELS.iter().map(|x| x.0).min_by_key(|x| x.abs_diff(level)).filter(|_| now == HEAR);
        st.offer(Topic::Ambient, &LEVELS, near);
        st.turn(Switch::Voices, voice);
    }

    /// The last settings with some of them changed.
    fn change_noise(&mut self, now: Option<u8>, level: Option<u8>, voice: Option<bool>) {
        let mut d = self.noise.clone();
        if d.len() < 6 {
            return;
        }
        d[0] = 0x68;
        if self.v2 {
            let Some((mode, v, l)) = Self::places(d[1]) else { return };
            d[2] = 1;
            if let Some(n) = now {
                d[3] = (n != OFF) as u8;
                if let (Some(m), true) = (mode, n != OFF) {
                    d[m] = (n == HEAR) as u8;
                }
            }
            voice.inspect(|x| d[v] = *x as u8);
            level.inspect(|x| d[l] = *x);
        } else {
            if let Some(n) = now {
                d[2] = if n == OFF { 0 } else { 0x11 };
                // Models that tell one microphone from two call full cancelling 2.
                d[4] = if n != CANCEL { 0 } else if d[3] == 2 { 2 } else { 1 };
                if n == HEAR && d[7] == 0 {
                    d[7] = LEVELS[1].0;
                }
            }
            voice.inspect(|x| d[6] = *x as u8);
            level.inspect(|x| d[7] = *x);
        }
        let ask = [0x66, d[1]];
        self.say(&d);
        self.say(&ask);
    }
}

impl Driver for Sony {
    fn start(&mut self, all: bool) {
        self.all = all;
        if self.functions.is_some() {
            self.ask();
        } else {
            self.say(&[0, 0]);
        }
    }

    fn take(&mut self, bytes: &[u8]) {
        for f in self.b.frames(bytes, cut) {
            let Some((kind, seq, data)) = open(&f) else { continue };
            if kind == ACK {
                self.seq = seq;
                self.flight = None;
            } else {
                self.acks.push_back(frame(ACK, 1 - (seq & 1), &[]));
                if kind == COMMAND {
                    self.heard(&data);
                }
            }
        }
    }

    fn next(&mut self, now: f64) -> Option<Vec<u8>> {
        if let Some(a) = self.acks.pop_front() {
            return Some(a);
        }
        if let Some((f, at, n)) = &mut self.flight {
            if now - *at < PATIENCE {
                return None;
            }
            if *n < TRIES {
                (*at, *n) = (now, *n + 1);
                return Some(f.clone());
            }
            self.flight = None;
        }
        let f = frame(COMMAND, self.seq, &self.b.out.pop_front()?);
        self.flight = Some((f.clone(), now, 1));
        Some(f)
    }

    fn set(&mut self, s: Set) {
        match s {
            Set::Pick(Topic::Noise, id @ 0..=2) => self.change_noise(Some(id), None, None),
            Set::Pick(Topic::Ambient, id @ 0..=20) => self.change_noise(Some(HEAR), Some(id), None),
            Set::Turn(Switch::Voices, on) => self.change_noise(None, None, Some(on)),
            Set::Pick(Topic::Sound, id) if self.b.state.choices.iter().any(|c| c.topic == Topic::Sound) => {
                self.say(&[0x58, self.sound, id, 0]);
                self.say(&[0x56, self.sound]);
            }
            Set::Turn(k @ (Switch::Wear | Switch::Talk), on) if self.b.state.is_on(k).is_some() => {
                let (kind, v) = match (self.v2, k) {
                    (true, Switch::Wear) => (1, vec![!on as u8]),
                    (true, _) => (0x0c, vec![!on as u8, 1]),
                    (false, Switch::Wear) => (3, vec![0, on as u8]),
                    (false, _) => (5, vec![1, on as u8]),
                };
                self.say(&[&[0xf8, kind], &v[..]].concat());
                self.say(&[0xf6, kind]);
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

    /// A headset that confirms everything and answers from a list. Returns the commands it was sent.
    fn talk(d: &mut Sony, answers: &[(&[u8], &[u8])]) -> Vec<Vec<u8>> {
        let (mut said, mut seq) = (vec![], 0);
        while let Some(f) = d.next(0.0) {
            let (kind, s, data) = open(&f).unwrap();
            if kind == ACK {
                continue;
            }
            assert_eq!(s, seq);
            seq = 1 - seq;
            d.take(&frame(ACK, seq, &[]));
            for (_, a) in answers.iter().filter(|a| a.0 == data) {
                d.take(&frame(COMMAND, 0, a));
            }
            said.push(data);
        }
        said
    }

    #[test]
    fn framing() {
        let f = frame(COMMAND, 1, &[0x3c, 0x3d, 0x3e, 5]);
        assert_eq!(f.iter().filter(|x| **x == 0x3c).count(), 1);
        assert_eq!(open(&f), Some((COMMAND, 1, vec![0x3c, 0x3d, 0x3e, 5])));
        assert_eq!(open(&[0x3e, 0x3c]), None);
        assert_eq!(open(&[0x3e, 0x3d, 0x3c]), None);
    }

    #[test]
    fn newer_generation() {
        let mut d = Sony::new(true);
        d.start(true);
        let said = talk(&mut d, &[
            (&[0, 0], &[1, 0, 3, 0]),
            (&[6, 0], &[7, 0, 6, 0x21, 1, 0x22, 1, 0x6b, 1, 0x50, 1, 0xf1, 1, 0xfc, 1]),
            (&[0x22, 1], &[0x23, 1, 80, 0, 75, 1]),
            (&[0x22, 2], &[0x23, 2, 60, 0]),
            (&[0x66, 0x17], &[0x67, 0x17, 1, 1, 0, 0, 14]),
            (&[0x50, 0, 1], &[0x51, 0, 6, 21, 3, 0, 0, 0x16, 0, 0xa1, 4, b'M', b'i', b'n', b'e']),
            (&[0x56, 0], &[0x57, 0, 0x16, 0]),
            (&[0xf6, 1], &[0xf7, 1, 0]),
            (&[0xf6, 0x0c], &[0xf7, 0x0c, 1, 1]),
        ]);
        assert_eq!(said.len(), 9);
        let s = d.state().clone();
        assert_eq!((s.power.left, s.power.right, s.power.case), (Power::new(80, false), Power::new(75, true), Power::new(60, false)));
        assert_eq!((s.now(Topic::Noise), s.now(Topic::Ambient), s.now(Topic::Sound)), (Some(CANCEL), None, Some(0x16)));
        assert_eq!(s.choices[2].options, [(0, "Off".into()), (0x16, "Bass".into()), (0xa1, "Mine".into())]);
        assert_eq!(s.switches, [(Switch::Wear, true), (Switch::Talk, false), (Switch::Voices, false)]);

        let mut d2 = d;
        d2.seq = 0;
        d2.set(Set::Pick(Topic::Noise, HEAR));
        d2.set(Set::Turn(Switch::Talk, true));
        d2.set(Set::Pick(Topic::Noise, OFF));
        let said = talk(&mut d2, &[(&[0x66, 0x17], &[0x67, 0x17, 1, 1, 1, 0, 14])]);
        assert_eq!(said[0], [0x68, 0x17, 1, 1, 1, 0, 14]);
        assert_eq!(said[2], [0xf8, 0x0c, 0, 1]);
        assert_eq!(said[4], [0x68, 0x17, 1, 0, 0, 0, 14]);
        assert_eq!((d2.state().now(Topic::Noise), d2.state().now(Topic::Ambient)), (Some(HEAR), Some(12)));
    }

    #[test]
    fn older_generation() {
        let mut d = Sony::new(false);
        d.start(true);
        talk(&mut d, &[
            (&[0, 0], &[1, 0, 0x40, 0x10]),
            (&[6, 0], &[7, 0, 3, 0x11, 0x62, 0xf3]),
            (&[0x10, 0], &[0x11, 0, 90, 1]),
            (&[0x66, 2], &[0x67, 2, 1, 2, 0, 1, 1, 18]),
            (&[0xf6, 3], &[0xf7, 3, 0, 1]),
        ]);
        let s = d.state();
        assert_eq!((s.power.worn(), s.now(Topic::Noise), s.now(Topic::Ambient)), (Power::new(90, true), Some(HEAR), Some(20)));
        assert_eq!(s.switches, [(Switch::Wear, true), (Switch::Voices, true)]);
        d.seq = 0;
        d.set(Set::Pick(Topic::Noise, CANCEL));
        assert_eq!(talk(&mut d, &[])[0], [0x68, 2, 0x11, 2, 2, 1, 1, 18]);
    }

    #[test]
    fn sends_again_then_gives_up() {
        let mut d = Sony::new(true);
        d.start(false);
        let f = d.next(0.0);
        assert_eq!((d.next(0.5), d.next(1.1), d.next(1.2), d.next(2.2)), (None, f.clone(), None, f));
        assert_eq!(d.next(9.0), None);
        // What arrives is always confirmed, even while something is in flight.
        d.start(false);
        d.next(10.0);
        d.take(&frame(0x0e, 1, &[9]));
        assert_eq!(d.next(10.0), Some(frame(ACK, 0, &[])));
    }

    #[test]
    fn nonsense() {
        let mut good = frame(COMMAND, 0, &[7, 0, 2, 0x20, 1, 0x6d, 1]);
        good.extend(frame(COMMAND, 0, &[0x67, 0x19, 1, 1, 1, 0, 14, 0, 0]));
        survives(|| Box::new(Sony::new(true)), &good);
        survives(|| Box::new(Sony::new(false)), &frame(COMMAND, 0, &[7, 0, 2, 0x11, 0x62]));
    }
}
