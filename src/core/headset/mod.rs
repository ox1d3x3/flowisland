//! Controls of wireless headphones and earbuds: noise cancelling, sound presets and the like.
//!
//! Each brand has a small driver here that turns bytes into a [`State`] and a wish into bytes. No
//! driver touches Bluetooth, so all of them are tested without any. What the drivers know comes from
//! the public descriptions listed in NOTICE.md. They only ever ask, and change the settings shown on
//! the headset page: nothing here can update, reset, rename or unpair a headset.
pub mod apple;
mod bose;
mod fastpair;
mod huawei;
mod nothing;
mod oppo;
mod samsung;
mod sennheiser;
mod sony;

use std::borrow::Cow;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub level: u8,
    pub charging: bool,
}

impl Power {
    pub fn new(level: u8, charging: bool) -> Option<Self> {
        (level <= 100).then_some(Self { level, charging })
    }
    /// A level whose top bit means charging, as many brands send it.
    fn flagged(b: u8) -> Option<Self> {
        Self::new(b & 0x7f, b & 0x80 != 0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Powers {
    pub left: Option<Power>,
    pub right: Option<Power>,
    pub case: Option<Power>,
    /// Headphones, or earbuds that give one number for both.
    pub whole: Option<Power>,
}

impl Powers {
    /// The emptier side, and whether all of it charges. The case is not what you listen with.
    pub fn worn(&self) -> Option<Power> {
        let sides = [self.left, self.right, self.whole];
        let level = sides.iter().flatten().map(|p| p.level).min()?;
        Some(Power { level, charging: sides.iter().flatten().all(|p| p.charging) })
    }

    /// Named parts, for showing. Empty when there is only one number.
    pub fn parts(&self) -> Vec<(&'static str, Power)> {
        let all = [("Left", self.left), ("Right", self.right), ("Case", self.case)];
        all.into_iter().filter_map(|(n, p)| Some((n, p?))).collect()
    }
}

/// Something with several options, one of them in use. In the order shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Noise,
    Strength,
    Ambient,
    Sound,
    /// Of mice and keyboards.
    Profile,
    Rate,
    Dpi,
    DpiStep,
}

impl Topic {
    pub fn title(self) -> &'static str {
        match self {
            Topic::Noise => "Noise control",
            Topic::Strength => "Noise cancelling strength",
            Topic::Ambient => "Transparency level",
            Topic::Sound => "Sound",
            Topic::Profile => "Profile",
            Topic::Rate => "Polling rate",
            Topic::Dpi => "DPI",
            Topic::DpiStep => "Change this DPI",
        }
    }
}

/// Options of [`Topic::Noise`], the same for every brand. Bose has more, from 10 up.
pub const OFF: u8 = 0;
pub const CANCEL: u8 = 1;
pub const HEAR: u8 = 2;
pub const ADAPT: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub topic: Topic,
    pub options: Vec<(u8, Cow<'static, str>)>,
    pub now: Option<u8>,
}

impl Choice {
    /// How many fit beside each other: four short names, and longer ones in threes.
    pub fn across(&self) -> usize {
        if self.options.len() == 4 || self.options.len() > 6 && self.topic == Topic::Rate { 4 } else { 3 }
    }
}

/// Something that is on or off. In the order shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Switch {
    Wear,
    Talk,
    Voices,
    Spatial,
    Bass,
    LowDelay,
}

impl Switch {
    pub fn title(self) -> &'static str {
        match self {
            Switch::Wear => "Pause when taken off",
            Switch::Talk => "Pause when you speak",
            Switch::Voices => "Let voices through",
            Switch::Spatial => "Spatial sound",
            Switch::Bass => "Bass boost",
            Switch::LowDelay => "Low delay for games",
        }
    }
}

/// What a headset has told us. Only what it reported itself is in here, so nothing is offered that it lacks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub power: Powers,
    pub choices: Vec<Choice>,
    pub switches: Vec<(Switch, bool)>,
}

/// Where the page stands with the headset it is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Connecting,
    Ready(State),
    /// Its channel can't be reached, most often because a phone is using it.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    Pick(Topic, u8),
    Turn(Switch, bool),
}

/// One line of the headset page.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Heading(Topic),
    /// Options side by side: which choice, and which of its options.
    Options(usize, std::ops::Range<usize>),
    Switch(usize),
}

impl Line {
    pub fn height(&self) -> f32 {
        match self {
            Line::Heading(_) => 30.0,
            Line::Options(..) => 38.0,
            Line::Switch(_) => 40.0,
        }
    }
}

impl State {
    pub fn now(&self, t: Topic) -> Option<u8> {
        self.choices.iter().find(|c| c.topic == t)?.now
    }

    pub(super) fn offer(&mut self, topic: Topic, options: &[(u8, &'static str)], now: Option<u8>) {
        self.offer_named(topic, options.iter().map(|o| (o.0, o.1.into())).collect(), now);
    }

    pub(super) fn offer_named(&mut self, topic: Topic, options: Vec<(u8, Cow<'static, str>)>, now: Option<u8>) {
        self.choices.retain(|c| c.topic != topic);
        self.choices.push(Choice { topic, options, now });
        self.choices.sort_by_key(|c| c.topic);
    }

    fn turn(&mut self, s: Switch, on: bool) {
        self.switches.retain(|x| x.0 != s);
        self.switches.push((s, on));
        self.switches.sort();
    }

    fn is_on(&self, s: Switch) -> Option<bool> {
        self.switches.iter().find(|x| x.0 == s).map(|x| x.1)
    }

    /// Shows a change before the headset has confirmed it.
    pub fn expect(&mut self, s: Set) {
        match s {
            Set::Pick(t, id) => {
                if let Some(c) = self.choices.iter_mut().find(|c| c.topic == t) {
                    c.now = Some(id);
                }
            }
            Set::Turn(s, on) => self.turn(s, on),
        }
    }

    pub fn has_controls(&self) -> bool {
        !self.choices.is_empty() || !self.switches.is_empty()
    }

    pub fn lines(&self) -> Vec<Line> {
        let mut v = Vec::new();
        for (i, c) in self.choices.iter().enumerate() {
            v.push(Line::Heading(c.topic));
            let n = c.options.len();
            let by = c.across();
            v.extend((0..n).step_by(by).map(|a| Line::Options(i, a..(a + by).min(n))));
        }
        v.extend((0..self.switches.len()).map(Line::Switch));
        v
    }
}

/// Speaks one brand's language. Bytes in through `take`, bytes out through `next`.
pub trait Driver: Send {
    /// Queues the first questions: only the battery, or everything.
    fn start(&mut self, all: bool);
    fn take(&mut self, bytes: &[u8]);
    /// The next message to send, if it may go now. `now` counts seconds.
    fn next(&mut self, now: f64) -> Option<Vec<u8>>;
    fn set(&mut self, s: Set);
    fn state(&self) -> &State;
}

/// What most drivers keep: the state, messages waiting to go and bytes not yet understood.
#[derive(Default)]
struct Base {
    state: State,
    out: VecDeque<Vec<u8>>,
    got: Vec<u8>,
}

/// More than any headset sends in one message.
const LONGEST: usize = 1024;

/// What a brand's framing says about the bytes at the front.
enum Cut {
    /// A whole message of this many bytes.
    Message(usize),
    /// Not the start of one.
    Junk,
    More,
}

impl Base {
    /// Splits what has arrived into messages, skipping whatever is not one.
    fn frames(&mut self, bytes: &[u8], cut: impl Fn(&[u8]) -> Cut) -> Vec<Vec<u8>> {
        self.got.extend_from_slice(bytes);
        let (mut out, mut at) = (Vec::new(), 0);
        while at < self.got.len() {
            match cut(&self.got[at..]) {
                Cut::Message(n) if n > 0 && at + n <= self.got.len() => {
                    out.push(self.got[at..at + n].to_vec());
                    at += n;
                }
                Cut::Message(n) if (1..=LONGEST).contains(&n) => break,
                Cut::More => break,
                _ => at += 1,
            }
        }
        self.got.drain(..at);
        out
    }
}

/// How to reach a headset's control channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Bluetooth service, to be looked up on the device.
    Service(u128),
    Channel(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brand {
    Nothing,
    Sony,
    Bose,
    Sennheiser,
    Huawei,
    Samsung,
    Oppo,
    /// Any earbuds with Google's Fast Pair, for their battery only.
    FastPair,
}

const NOTHING: u128 = 0xaeac4a03_dff5_498f_843a_34487cf133eb;
const SONY_2: u128 = 0x956c7b26_d49a_4ba8_b03f_b17d393cb6e2;
const SONY_1: u128 = 0x96cc203e_5068_46ad_b32d_e316f5e069ba;
const BOSE: u128 = 0x00000000_deca_fade_deca_deafdecacaff;
const SENNHEISER: u128 = 0xa2129ff3_081b_4c45_8afe_469d9c4842ec;
const SAMSUNG: u128 = 0x2e73a4ad_332d_41fc_90e2_16bef06523f2;
const OPPO: [u128; 2] = [0x0000079a_d102_11e1_9b23_00025b00a5a5, 0x00001107_d102_11e1_9b23_00025b00a5a5];
const FAST_PAIR: u128 = 0xdf21fe2c_2515_4fdb_8886_f12c4d67927c;

pub const SERVICES: [(u128, Brand); 9] = [
    (NOTHING, Brand::Nothing), (SONY_2, Brand::Sony), (SONY_1, Brand::Sony), (BOSE, Brand::Bose), (SENNHEISER, Brand::Sennheiser),
    (SAMSUNG, Brand::Samsung), (OPPO[0], Brand::Oppo), (OPPO[1], Brand::Oppo), (FAST_PAIR, Brand::FastPair),
];

impl Brand {
    /// From the services a device has, or else its name. Only for headphones and earbuds.
    pub fn find(name: &str, services: &[u128]) -> Option<Brand> {
        // Fast Pair comes last: a brand's own channel says more.
        if let Some(s) = SERVICES.iter().find(|s| s.1 != Brand::FastPair && services.contains(&s.0)) {
            return Some(s.1);
        }
        let n = name.trim().to_lowercase();
        let starts = |w: &[&str]| w.iter().any(|w| n.starts_with(w));
        let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
        if starts(&["nothing ", "cmf ", "ear (", "headphone ("]) {
            Some(Brand::Nothing)
        } else if starts(&["wh-1000", "wf-1000", "wh-ch7", "wh-xb", "wf-c", "wf-sp", "wi-1000", "linkbuds", "ult wear"]) {
            Some(Brand::Sony)
        } else if n.contains("bose") && has(&["qc", "quietcomfort", "700", "ultra"]) {
            Some(Brand::Bose)
        } else if has(&["freebuds", "freeclip", "honor earbuds"]) {
            Some(Brand::Huawei)
        } else if starts(&["oneplus buds", "oneplus nord buds", "oppo enco", "realme buds"]) {
            Some(Brand::Oppo)
        } else {
            services.contains(&FAST_PAIR).then_some(Brand::FastPair)
        }
    }

    /// Ways in, the likeliest first. A wrong channel can switch Sennheiser headphones off, so theirs is never guessed.
    pub fn doors(self) -> Vec<Door> {
        match self {
            Brand::Nothing => vec![Door::Service(NOTHING), Door::Channel(15)],
            Brand::Sony => vec![Door::Service(SONY_2), Door::Service(SONY_1)],
            Brand::Bose => vec![Door::Service(BOSE), Door::Channel(2), Door::Channel(8)],
            Brand::Sennheiser => vec![Door::Service(SENNHEISER)],
            Brand::Huawei => vec![Door::Channel(1), Door::Channel(16)],
            Brand::Samsung => vec![Door::Service(SAMSUNG)],
            Brand::Oppo => vec![Door::Service(OPPO[0]), Door::Service(OPPO[1]), Door::Channel(15)],
            Brand::FastPair => vec![Door::Service(FAST_PAIR)],
        }
    }

    pub fn driver(self, name: &str, door: Door) -> Box<dyn Driver> {
        match self {
            Brand::Nothing => Box::new(nothing::Nothing::default()),
            Brand::Sony => Box::new(sony::Sony::new(door == Door::Service(SONY_2))),
            Brand::Bose => Box::new(bose::Bose::new(name)),
            Brand::Sennheiser => Box::new(sennheiser::Sennheiser::default()),
            Brand::Huawei => Box::new(huawei::Huawei::default()),
            Brand::Samsung => Box::new(samsung::Samsung::new(name)),
            Brand::Oppo => Box::new(oppo::Oppo::new(name)),
            Brand::FastPair => Box::new(fastpair::FastPair::default()),
        }
    }

    /// Whether there is anything to change, not just a battery to read.
    pub fn controls(self) -> bool {
        self != Brand::FastPair
    }
}

/// CRC-16 over polynomial 1021, starting from 0, as Huawei and Samsung use it.
fn xmodem(b: &[u8]) -> u16 {
    b.iter().fold(0u16, |c, x| (0..8).fold(c ^ (*x as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }))
}

/// Everything a headset would be sent, for tests.
#[cfg(test)]
fn sent(d: &mut dyn Driver) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| d.next(0.0)).collect()
}

/// No driver may panic or hang on nonsense, however it is cut up.
#[cfg(test)]
fn survives(mut make: impl FnMut() -> Box<dyn Driver>, good: &[u8]) {
    let mut seed = 7u32;
    let mut random = move || { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345); (seed >> 16) as u8 };
    for n in 0..good.len() {
        let mut d = make();
        d.start(true);
        d.take(&good[..n]);
        d.take(&good[n..]);
        let mut bad = good.to_vec();
        bad[n] = random();
        let mut d = make();
        d.start(true);
        d.take(&bad);
        d.take(good);
    }
    let mut d = make();
    for _ in 0..400 {
        let b: Vec<u8> = (0..random()).map(|_| random()).collect();
        d.take(&b);
        d.next(0.0);
    }
    for t in [Topic::Noise, Topic::Strength, Topic::Ambient, Topic::Sound] {
        (0..=255).for_each(|i| d.set(Set::Pick(t, i)));
    }
    for s in [Switch::Wear, Switch::Talk, Switch::Voices, Switch::Spatial, Switch::Bass, Switch::LowDelay] {
        d.set(Set::Turn(s, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brands() {
        let b = |n: &str| Brand::find(n, &[]);
        assert_eq!([b("Ear (2)"), b("CMF Buds Pro 2"), b("Nothing Ear (a)")], [Some(Brand::Nothing); 3]);
        assert_eq!([b("WH-1000XM5"), b("LinkBuds S")], [Some(Brand::Sony); 2]);
        assert_eq!([b("Bose QC35 II"), b("Bose QuietComfort Ultra Earbuds")], [Some(Brand::Bose); 2]);
        assert_eq!([b("HUAWEI FreeBuds Pro 3"), b("OnePlus Buds 4")], [Some(Brand::Huawei), Some(Brand::Oppo)]);
        for n in ["Earphones", "Bear (2)", "Bose SoundLink Flex", "AirPods Pro", "MOMENTUM 4", ""] {
            assert_eq!(b(n), None, "{n}");
        }
        assert_eq!(Brand::find("Renamed", &[FAST_PAIR, SONY_2]), Some(Brand::Sony));
        assert_eq!(Brand::find("Pixel Buds Pro", &[FAST_PAIR]), Some(Brand::FastPair));
    }

    #[test]
    fn levels() {
        let p = |l, c| Power::new(l, c);
        let all = Powers { left: p(70, true), right: p(72, false), case: p(10, true), whole: None };
        assert_eq!(all.worn(), p(70, false));
        assert_eq!(all.parts().len(), 3);
        assert_eq!(Powers { case: p(10, false), ..Default::default() }.worn(), None);
        assert_eq!(Power::flagged(0xff), None);
    }

    #[test]
    fn page_lines() {
        let mut s = State::default();
        s.turn(Switch::Bass, true);
        s.turn(Switch::Wear, false);
        s.offer(Topic::Sound, &[(0, "a"), (1, "b"), (2, "c"), (3, "d"), (4, "e")], Some(9));
        s.offer(Topic::Noise, &[(0, "a"), (1, "b"), (2, "c"), (3, "d")], None);
        let l = s.lines();
        assert_eq!(l[..5], [Line::Heading(Topic::Noise), Line::Options(0, 0..4), Line::Heading(Topic::Sound), Line::Options(1, 0..3), Line::Options(1, 3..5)]);
        assert_eq!((l.len(), s.switches[0]), (7, (Switch::Wear, false)));
        s.expect(Set::Pick(Topic::Noise, 2));
        s.expect(Set::Turn(Switch::Wear, true));
        assert_eq!((s.now(Topic::Noise), s.is_on(Switch::Wear)), (Some(2), Some(true)));
    }

    #[test]
    fn checksum() {
        assert_eq!(xmodem(b"123456789"), 0x31c3);
    }
}
