//! Battery levels of Nothing and CMF earbuds, which Windows can't read itself.
//!
//! A message is `55 60 01`, a command, a length, a counter, the data and a CRC-16. The format is
//! publicly documented by several projects; only the harmless "how full are you" request is sent.

const ASK_BATTERY: u16 = 0xc007;
const BATTERY: u16 = 0x4007;

pub fn looks_like(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    ["nothing ", "cmf ", "ear (", "headphone ("].iter().any(|p| n.starts_with(p))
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

fn message(command: u16, count: u8) -> Vec<u8> {
    let [lo, hi] = command.to_le_bytes();
    let mut b = vec![0x55, 0x60, 0x01, lo, hi, 0, 0, count];
    b.extend(crc(&b));
    b
}

pub fn ask() -> Vec<u8> {
    message(ASK_BATTERY, 1)
}

/// Finds the answer among whatever else the earbuds have said. Gives the level of the emptier
/// side and whether both are charging.
pub fn answer(b: &[u8]) -> Option<(u8, bool)> {
    let mut rest = b;
    while let Some(i) = rest.iter().position(|x| *x == 0x55) {
        rest = &rest[i..];
        if rest.len() < 8 {
            return None;
        }
        // Counters and flags differ between models, so go by the command. Its top bit only
        // tells a question from an answer.
        let command = u16::from_le_bytes([rest[3], rest[4]]);
        let n = u16::from_le_bytes([rest[5], rest[6]]) as usize;
        if command & 0x7fff == BATTERY {
            if let Some(r) = rest.get(8..8 + n).and_then(levels) {
                return Some(r);
            }
        }
        rest = &rest[1..];
    }
    None
}

/// How many, then a part and its level for each. The top bit of a level means charging.
fn levels(d: &[u8]) -> Option<(u8, bool)> {
    let pairs = d.get(1..1 + 2 * *d.first()? as usize)?;
    // 1 is both together, 2 left, 3 right, 6 headphones. 4 is the case, which is not worn.
    let worn: Vec<u8> = pairs.as_chunks::<2>().0.iter().filter(|p| matches!(p[0], 1 | 2 | 3 | 6) && p[1] & 0x7f <= 100).map(|p| p[1]).collect();
    let low = worn.iter().map(|l| l & 0x7f).min()?;
    Some((low, worn.iter().all(|l| l & 0x80 != 0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_matches_recorded_messages() {
        for m in [&[0x55u8, 0x60, 0x01, 0x42, 0xc0, 0, 0, 0x03, 0xe0, 0xd1][..], &[0x55, 0x60, 0x01, 0x1e, 0xc0, 0x01, 0, 0x0c, 0x03, 0x98, 0x19]] {
            assert_eq!(crc(&m[..m.len() - 2]), m[m.len() - 2..]);
        }
        assert_eq!(ask()[..8], [0x55, 0x60, 0x01, 0x07, 0xc0, 0, 0, 1]);
    }

    fn reply(command: u16, data: &[u8]) -> Vec<u8> {
        let mut b = vec![0x55, 0x60, 0x01];
        b.extend(command.to_le_bytes());
        b.extend((data.len() as u16).to_le_bytes());
        b.push(1);
        b.extend(data);
        b.extend(crc(&b));
        b
    }

    #[test]
    fn reads_the_emptier_side() {
        assert_eq!(answer(&reply(0x4007, &[2, 2, 0x5f, 3, 0x5a])), Some((90, false)));
        // The case may be flatter, but it is not what you listen with.
        assert_eq!(answer(&reply(0x4007, &[3, 2, 0x80 | 70, 3, 0x80 | 72, 4, 10])), Some((70, true)));
        assert_eq!(answer(&reply(0x4007, &[2, 2, 0x80 | 70, 3, 72])), Some((70, false)));
        assert_eq!(answer(&reply(0x4007, &[1, 4, 10])), None);
    }

    #[test]
    fn skips_noise_and_never_panics() {
        let mut b = reply(0xe003, &[1, 0x55, 9]);
        b.extend(reply(0x4007, &[2, 2, 50, 3, 40]));
        assert_eq!(answer(&b), Some((40, false)));
        for n in 0..b.len() {
            answer(&b[..n]);
            answer(&b[n..]);
        }
        assert_eq!(answer(&[0x55; 40]), None);
        assert_eq!(answer(&reply(0x4007, &[200, 2, 50])), None);
    }

    #[test]
    fn names() {
        assert!(looks_like("Ear (2)") && looks_like("Nothing Ear (a)") && looks_like("CMF Buds Pro 2"));
        assert!(!looks_like("Earphones") && !looks_like("Bear (2)"));
    }
}
