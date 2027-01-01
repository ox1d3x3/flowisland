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
/// Which one of them it is, if any.
pub fn covered(windows: impl IntoIterator<Item = Window>) -> Option<usize> {
    for (i, w) in windows.into_iter().enumerate() {
        if w.desktop {
            return None;
        }
        if w.covers {
            return (!w.framed).then_some(i);
        }
        if !w.topmost {
            return None; // An ordinary window is in front of whatever is below.
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Window = Window { covers: true, framed: false, topmost: false, desktop: false };
    const SMALL: Window = Window { covers: false, ..GAME };
    const DESKTOP: Window = Window { desktop: true, ..GAME };

    #[test]
    fn full_screen_or_not() {
        assert_eq!(covered([GAME, SMALL, DESKTOP]), Some(0));
        assert_eq!(covered([Window { topmost: true, ..GAME }, DESKTOP]), Some(0));
        assert_eq!(covered([Window { topmost: true, ..SMALL }, GAME]), Some(1)); // Picture-in-picture above a film.
        assert!(covered([SMALL, GAME]).is_none()); // Working in front of a paused game.
        assert!(covered([Window { framed: true, ..GAME }, GAME]).is_none());
        assert!(covered([DESKTOP, GAME]).is_none() && covered([]).is_none());
    }
}
