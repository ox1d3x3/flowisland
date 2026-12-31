//! The detailed log: what happened, in order and to the millisecond. Off unless the user wants it.
//! It names kinds of things only, never titles, texts, files or people.
use super::{keep, now};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(false);

pub fn on() -> bool {
    ON.load(Relaxed)
}

pub fn set(yes: bool) {
    if ON.swap(yes, Relaxed) != yes {
        keep::line(format!("---- {} at {}, FlowIsland {}", if yes { "on" } else { "off" }, super::unix(), super::update::VERSION));
    }
}

pub fn note(what: impl FnOnce() -> String) {
    if on() {
        let s = what();
        if !s.is_empty() {
            keep::line(format!("{:.3} {s}", now()));
        }
    }
}

/// The name of a kind of thing, without what is in it.
pub fn kind(d: &impl std::fmt::Debug) -> String {
    let s = format!("{d:?}");
    s[..s.find(|c: char| !c.is_alphanumeric()).unwrap_or(s.len())].into()
}
