//! When a pointer counts as having come to the island.
//!
//! Windows also reports a move when only the window below the pointer changed. The closed island can be wider than
//! the open one, so a pointer resting at its end was told "left" by opening it and "there again" by closing it.

/// Pixels. A mouse that lies still may tremble a little.
const TREMBLE: i32 = 4;

fn near(a: Option<(i32, i32)>, b: (i32, i32)) -> bool {
    a.is_some_and(|a| (a.0 - b.0).abs() <= TREMBLE && (a.1 - b.1).abs() <= TREMBLE)
}

#[derive(Default)]
pub struct Hover {
    over: bool,
    /// Since when it rests there, until something was made of it.
    since: Option<f64>,
    /// Where the pointer was when the island last changed without it. It has to leave that place to count.
    spot: Option<(i32, i32)>,
    /// Where it was when it opened the island.
    opened: Option<(i32, i32)>,
}

impl Hover {
    /// The pointer is `at` this place of the screen, and `on` tells whether that is on what can be seen of the island.
    pub fn moved(&mut self, at: (i32, i32), on: bool, now: f64) {
        if !near(self.spot, at) {
            self.spot = None;
        }
        let over = on && self.spot.is_none();
        if over != self.over {
            (self.over, self.since) = (over, over.then_some(now));
        }
    }

    pub fn left(&mut self) {
        (self.over, self.since) = (false, None);
    }

    /// Nothing is to come of this rest.
    pub fn done(&mut self) {
        self.since = None;
    }

    pub fn opens(&mut self, at: (i32, i32)) {
        (self.since, self.opened) = (None, Some(at));
    }

    /// The island has another size now, with the pointer at this place.
    pub fn changed(&mut self, at: (i32, i32)) {
        if !self.over {
            self.spot = Some(at);
        }
    }

    /// Whether the pointer is still where it opened the island.
    pub fn stays(&self, at: (i32, i32)) -> bool {
        near(self.opened, at)
    }

    pub fn since(&self) -> Option<f64> {
        self.since
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resting_at_the_end_opens_once() {
        let mut h = Hover::default();
        h.moved((800, 5), true, 1.0);
        assert_eq!(h.since(), Some(1.0));
        h.opens((800, 5));
        h.changed((800, 5));
        h.left(); // Open, it is narrower.
        assert!(h.stays((801, 5)) && !h.stays((820, 5)));
        h.changed((800, 5)); // Closed, it is below the pointer again.
        h.moved((800, 5), true, 2.0);
        h.moved((802, 4), true, 2.1);
        assert_eq!(h.since(), None);
        h.moved((780, 5), true, 3.0);
        assert_eq!(h.since(), Some(3.0));
    }

    #[test]
    fn a_change_does_not_end_a_rest() {
        let mut h = Hover::default();
        h.moved((800, 5), true, 1.0);
        h.changed((800, 5));
        h.moved((801, 5), true, 1.05);
        assert_eq!(h.since(), Some(1.0));
    }

    #[test]
    fn beside_it_is_not_on_it() {
        let mut h = Hover::default();
        h.moved((900, 5), false, 1.0);
        assert_eq!(h.since(), None);
        h.moved((850, 5), true, 2.0);
        h.moved((840, 5), true, 2.5);
        assert_eq!(h.since(), Some(2.0));
        h.done();
        h.moved((830, 5), true, 3.0);
        assert_eq!(h.since(), None); // Only after it was away.
        h.left();
        h.moved((830, 5), true, 4.0);
        assert_eq!(h.since(), Some(4.0));
    }
}
