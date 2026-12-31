//! AirPods and Beats earbuds announce their levels to everything nearby. Reading that needs no
//! connection. Their noise control does need one, of a kind Windows keeps to its own drivers.
use super::{Power, Powers};

pub const COMPANY: u16 = 0x004c;
/// Older than this, an announcement is from earbuds that have been put away.
pub const RECENT: f64 = 30.0;
/// Weaker ones are more likely to be someone else's.
const NEAR: i16 = -80;

/// Models that announce levels. Numbers on one line are the same model.
const MODELS: [&[u16]; 17] = [
    &[0x2002], &[0x200f], &[0x2013], &[0x2019], &[0x201b], &[0x2030, 0x2036], // AirPods
    &[0x200e], &[0x2014], &[0x2024], &[0x2027], // AirPods Pro
    &[0x200b], &[0x201d], &[0x202f], &[0x2011], &[0x2016], &[0x2012], &[0x2026], // Beats
];

fn same(a: u16, b: u16) -> bool {
    MODELS.iter().any(|m| m.contains(&a) && m.contains(&b))
}

/// The product number in the id Windows gives one of the device's services, if it is one of these.
pub fn product(id: &str) -> Option<u16> {
    let id = id.to_uppercase();
    let rest = &id[id.find("_VID&0001004C_PID&")? + 18..];
    let p = u16::from_str_radix(rest.get(..4)?, 16).ok()?;
    same(p, p).then_some(p)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub from: u64,
    pub model: u16,
    pub signal: i16,
    pub at: f64,
    pub power: Powers,
}

/// Reads the data of an announcement by Apple, which is a row of numbered parts.
pub fn announcement(mut d: &[u8]) -> Option<(u16, Powers)> {
    while let [kind, n, rest @ ..] = d {
        let p = rest.get(..*n as usize)?;
        if *kind == 7 && p.len() == 25 && p[0] == 1 {
            // In steps of ten. 15 means unknown.
            let part = |tens: u8, bit: u8| if tens <= 10 { Power::new(tens * 10, p[5] >> bit & 1 == 1) } else { None };
            let (mine, other) = (part(p[4] & 15, 4), part(p[4] >> 4, 5));
            let (left, right) = if p[3] & 0x20 != 0 { (mine, other) } else { (other, mine) };
            return Some((u16::from_le_bytes([p[1], p[2]]), Powers { left, right, case: part(p[5] & 15, 6), whole: None }));
        }
        d = &rest[*n as usize..];
    }
    None
}

/// Keeps the latest of each sender, and only recent ones.
pub fn remember(heard: &mut Vec<Heard>, new: Heard) {
    heard.retain(|h| h.from != new.from && new.at - h.at <= RECENT);
    heard.push(new);
}

/// Levels of the user's own earbuds: the strongest recent announcement of the model they have paired.
pub fn levels(heard: &[Heard], product: u16, now: f64) -> Option<Powers> {
    let mine = heard.iter().filter(|h| same(h.model, product) && h.signal >= NEAR && now - h.at <= RECENT && h.power.worn().is_some());
    mine.max_by_key(|h| h.signal).map(|h| h.power)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(status: u8, levels: u8, case: u8) -> Vec<u8> {
        let mut v = vec![0x10, 2, 9, 9, 7, 25, 1, 0x14, 0x20, status, levels, case];
        v.resize(4 + 27, 0);
        v
    }

    #[test]
    fn sides_follow_the_sender() {
        let (m, p) = announcement(&said(0x20, 0x95, 0x1f)).unwrap();
        assert_eq!((m, p.left, p.right, p.case), (0x2014, Power::new(50, true), Power::new(90, false), None));
        let (_, p) = announcement(&said(0x00, 0xf5, 0x48)).unwrap();
        assert_eq!((p.left, p.right, p.case), (None, Power::new(50, false), Power::new(80, true)));
        let whole = said(0x20, 0x95, 0x1f);
        (0..whole.len()).for_each(|n| assert_eq!(announcement(&whole[..n]), None));
        assert_eq!(announcement(&[7, 255, 1]), None);
    }

    #[test]
    fn only_your_own() {
        let p = announcement(&said(0x20, 0x95, 0x1f)).unwrap().1;
        let h = |from, model, signal, at| Heard { from, model, signal, at, power: if signal == -40 { p } else { Powers { whole: Power::new(1, false), ..p } } };
        let mut all = vec![];
        for x in [h(1, 0x2014, -40, 0.0), h(1, 0x2014, -70, 5.0), h(2, 0x2014, -40, 6.0), h(3, 0x200e, -30, 6.0), h(4, 0x2014, -90, 6.0)] {
            remember(&mut all, x);
        }
        assert_eq!(all.len(), 4);
        assert_eq!(levels(&all, 0x2014, 7.0), Some(p));
        assert_eq!(levels(&all, 0x2027, 7.0), None);
        assert_eq!(levels(&all, 0x2014, 60.0), None);
        assert!(same(0x2030, 0x2036) && !same(0x2030, 0x2002) && !same(1, 1));
    }

    #[test]
    fn product_numbers() {
        assert_eq!(product(r"bthenum\{0000110b-0000-1000-8000-00805f9b34fb}_vid&0001004c_pid&200e\7&1"), Some(0x200e));
        assert_eq!(product(r"BTHENUM\{00001124-0000-1000-8000-00805F9B34FB}_VID&000205AC_PID&0220\7"), None);
        assert_eq!(product("BTHENUM\\{X}_VID&0001004C_PID&20"), None);
    }
}
