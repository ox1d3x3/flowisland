//! Decides whether something full screen covers the island's display.

/// A window on the island's display, as far as this question needs it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    /// Reaches every edge of the display.
    pub covers: bool,
    /// Maximised with a title bar. With a hidden taskbar that covers the display too, but it isn't full screen.
    pub framed: bool,
    /// Always on top, as picture-in-picture players and game overlays are.
    pub topmost: bool,
    /// The desktop: nothing below it matters.
    pub desktop: bool,
}

/// `windows` from the top of the pile down. Small windows that float above everything don't count,
/// so a video stays full screen under them, and also while you work on another display.
pub fn covered(windows: impl IntoIterator<Item = Window>) -> bool {
    for w in windows {
        if w.desktop {
            return false;
        }
        if w.covers {
            return !w.framed;
        }
        if !w.topmost {
            return false; // An ordinary window is in front of whatever is below.
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Window = Window { covers: true, framed: false, topmost: false, desktop: false };
    const SMALL: Window = Window { covers: false, ..GAME };
    const DESKTOP: Window = Window { desktop: true, ..GAME };

    #[test]
    fn full_screen_or_not() {
        assert!(covered([GAME, SMALL, DESKTOP]));
        assert!(covered([Window { topmost: true, ..GAME }, DESKTOP]));
        assert!(covered([Window { topmost: true, ..SMALL }, GAME])); // Picture-in-picture above a film.
        assert!(!covered([SMALL, GAME])); // Working in front of a paused game.
        assert!(!covered([Window { framed: true, ..GAME }, GAME]));
        assert!(!covered([DESKTOP, GAME]) && !covered([]));
    }
}
