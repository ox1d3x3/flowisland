//! When to start again after a crash, and when to give a new version up.

/// At most this many new starts within `WITHIN` seconds. After that something is wrong for good.
const MOST: usize = 3;
const WITHIN: i64 = 600;

/// Notes a start after a crash at `now` in `past`. False if there were too many lately.
pub fn again(past: &mut Vec<i64>, now: i64) -> bool {
    // The clock may have been set back in between.
    past.retain(|t| (0..WITHIN).contains(&(now - t)));
    let ok = past.len() < MOST;
    if ok {
        past.push(now);
    }
    ok
}

/// A version that came with an update is on trial until it has run for a while.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub version: String,
    /// Starts that did not end well. The power may have failed once, which is nobody's fault.
    pub lost: u32,
}

impl Trial {
    pub fn read(s: &str) -> Option<Self> {
        let (v, n) = s.trim().split_once(' ')?;
        Some(Self { version: v.into(), lost: n.parse().ok()? })
    }
    pub fn text(&self) -> String {
        format!("{} {}", self.version, self.lost)
    }
    /// Whether the version before should come back. `crashed` if this start follows a crash.
    pub fn failed(&self, crashed: bool) -> bool {
        crashed || self.lost >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_times_and_then_no_more() {
        let mut p = vec![];
        assert!(again(&mut p, 1000) && again(&mut p, 1005) && again(&mut p, 1010));
        assert!(!again(&mut p, 1015) && !again(&mut p, 1599));
        assert!(again(&mut p, 1600)); // The first one is long enough ago.
        let mut p = vec![5000];
        assert!(again(&mut p, 100) && p == [100]); // The clock went back.
    }

    #[test]
    fn a_new_version_on_trial() {
        let t = Trial { version: "1.22.0".into(), lost: 1 };
        assert_eq!(Trial::read(&t.text()), Some(t.clone()));
        assert!(t.failed(true) && !t.failed(false));
        assert!(Trial { lost: 2, ..t }.failed(false));
        for s in ["", "1.22.0", "1.22.0 x"] {
            assert_eq!(Trial::read(s), None);
        }
    }
}
