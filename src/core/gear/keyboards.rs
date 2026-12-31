//! Keyboards whose profile can be asked for and chosen. Written from the facts others collected about
//! how each maker's own page speaks to them. Nothing else in them is touched.
use super::*;

/// Its answer to one question, without what repeats the question.
type Ask = fn(&mut dyn Port, u8, &[u8]) -> Option<Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Those with magnetic switches. The others have no profiles, and say so.
    Keychron,
    Wooting,
    Mchose,
    Aula,
}

pub fn of(vid: u16, pid: u16) -> Option<Kind> {
    match (vid, pid) {
        (0x3434, _) => Some(Kind::Keychron),
        (0x31e3, _) if matches!(pid & 0xfff0, 0x1230 | 0x1310 | 0x1320 | 0x1340 | 0x1400 | 0x1410 | 0x1500 | 0x1510) => Some(Kind::Wooting),
        (0x41e4, 0x2116 | 0x2120 | 0x2132) | (0x3837, 0x300d | 0x3024) => Some(Kind::Mchose),
        (0x372e, 0x103e) => Some(Kind::Aula),
        _ => None,
    }
}

impl Kind {
    pub fn listens_at(self, page: u16, usage: u16, interface: Option<u8>) -> bool {
        match self {
            Kind::Keychron | Kind::Aula => (page, usage) == (0xff60, 0x61),
            Kind::Wooting => (page, usage) == (0xff55, 1),
            Kind::Mchose => (page, usage) == (1, 0) && interface == Some(1),
        }
    }

    fn ask(self) -> Ask {
        match self {
            Kind::Keychron => keychron,
            Kind::Wooting => wooting,
            Kind::Mchose => mchose,
            Kind::Aula => aula,
        }
    }

    /// The numbers of the profiles on it, from 0, and which of them is in use.
    fn profiles(self, p: &mut dyn Port) -> Option<(Vec<u8>, u8)> {
        let ask = self.ask();
        let (all, now) = match self {
            Kind::Keychron => {
                let a = ask(p, 0x10, &[])?;
                ((0..a[1]).collect(), a[0])
            }
            Kind::Wooting => {
                // First what it starts with, third what is in use.
                let now = ask(p, 0x0b, &[])?[2];
                // An empty place has a name of no length. Only the first ones can be filled.
                let all = (0..8).take_while(|n| ask(p, 0x37, &[*n]).is_some_and(|a| a[0] != 0)).collect();
                (all, now)
            }
            Kind::Mchose => {
                let t = table(p)?;
                (t[2..2 + t[1] as usize].to_vec(), t[2 + t[0] as usize])
            }
            Kind::Aula => (vec![0, 1, 2], ask(p, 0x90, &[])?[0]),
        };
        let all: Vec<u8> = all;
        (all.len() <= 8 && all.contains(&now)).then_some((all, now))
    }

    pub fn read(self, p: &mut dyn Port) -> Option<State> {
        let (all, now) = self.profiles(p)?;
        let mut s = State::default();
        s.offer_named(Topic::Profile, all.iter().map(|n| (*n, (n + 1).to_string().into())).collect(), Some(now));
        Some(s)
    }

    pub fn set(self, p: &mut dyn Port, topic: Topic, n: u8) -> Option<()> {
        if topic != Topic::Profile || !self.profiles(p)?.0.contains(&n) {
            return None;
        }
        let ask = self.ask();
        match self {
            Kind::Keychron => ask(p, 0x11, &[n]).map(|_| ()),
            Kind::Wooting => {
                ask(p, 0x21, &[])?;
                ask(p, 0x17, &[n])?;
                p.pause(100); // It answers before it is done.
                ask(p, 0x26, &[n])?;
                p.pause(100);
                Some(())
            }
            Kind::Mchose => {
                let mut t = table(p)?;
                t[0] = t[2..2 + t[1] as usize].iter().position(|x| *x == n)? as u8;
                ask(p, 0x0e, &t).map(|_| ())
            }
            Kind::Aula => ask(p, 0x10, &[n]).map(|_| ()),
        }?;
        (self.profiles(p)?.1 == n).then_some(())
    }
}

fn keychron(p: &mut dyn Port, c: u8, more: &[u8]) -> Option<Vec<u8>> {
    let f = [&[0, 0xa9, c], more].concat();
    exchange(p, &f, 33, 250, |a| (a.len() >= 8 && a[..2] == [0xa9, c]).then(|| a[2..].to_vec()))
}

/// Asked in a feature report, answered in an ordinary one.
fn wooting(p: &mut dyn Port, c: u8, more: &[u8]) -> Option<Vec<u8>> {
    for _ in 0..64 {
        if p.read(0).is_none() { break }
    }
    if !p.set_feature(&[1, 0xd1, 0xda, c, more.first().copied().unwrap_or(0), 0, 0, 0]) {
        return None;
    }
    for _ in 0..30 {
        let a = p.read(300)?;
        let a = if a[0] == 0xd1 { &a[..] } else { &a[1..] }; // The report's number.
        if a.len() >= 8 && a[..3] == [0xd1, 0xda, c] {
            return (a[3] == 0x88).then(|| a[4..].to_vec());
        }
    }
    None
}

const TABLE: usize = 56;

/// Which one is in use, how many there are, and their order.
fn table(p: &mut dyn Port) -> Option<Vec<u8>> {
    let t = mchose(p, 0x04, &[])?;
    let mut order = t[2..6].to_vec();
    order.sort();
    (order == [0, 1, 2, 3] && (1..=4).contains(&t[1]) && t[0] < t[1]).then_some(t)
}

fn mchose(p: &mut dyn Port, c: u8, more: &[u8]) -> Option<Vec<u8>> {
    let mut f = vec![0u8; 65];
    (f[1], f[2], f[5]) = (0x55, c, TABLE as u8);
    f[9..9 + more.len()].copy_from_slice(more);
    f[4] = f[5..].iter().fold(0, |a, b| a.wrapping_add(*b));
    // Every byte has to be there, or writing the table back would lose some.
    exchange(p, &f, 65, 300, |a| {
        let fine = a.len() >= 64 && a[..2] == [0xaa, c] && a[4] as usize == TABLE && a[3] == a[4..64].iter().fold(0u8, |a, b| a.wrapping_add(*b));
        fine.then(|| a[8..64].to_vec())
    })
}

pub fn aula_frame(c: u8, part: u8, data: &[u8], len: u8) -> [u8; 64] {
    let mut f = [0; 64];
    (f[0], f[1], f[2], f[4], f[6]) = (9, c, part, 1, len);
    f[7..7 + data.len()].copy_from_slice(data);
    f[63] = 0xff - f[..63].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    f
}

fn aula(p: &mut dyn Port, c: u8, more: &[u8]) -> Option<Vec<u8>> {
    let mut talk = |c: u8, part: u8, more: &[u8], len: u8| {
        exchange(p, &aula_frame(c, part, more, len), 64, 300, |a| {
            (a.len() >= 64 && a[..3] == [9, c, part] && a[..64].iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0xff).then(|| a[7..63].to_vec())
        })
    };
    // Other models may mean something else by the same command.
    if talk(0x82, 1, &[], 6)?[..6] != [0x12, 0, 0, 0, 0, 0x10] {
        return None;
    }
    talk(c, 0, more, more.len() as u8)
}
