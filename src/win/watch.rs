//! Notices when drawing gets stuck and writes down where, so that a slow PC can be understood
//! from its log.
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

pub const STAGES: [&str; 14] = ["asleep", "messages", "events", "step", "picture", "finishing the picture", "window", "showing", "waiting", "settings", "settings finish", "settings showing", "settings waiting", "other"];
static STAGE: AtomicUsize = AtomicUsize::new(0);
static SINCE: AtomicU64 = AtomicU64::new(0);

/// The main thread starts on `stage`. Gives the one before.
pub fn at(stage: usize) -> usize {
    let t = (super::now() * 1e6) as u64;
    let was = STAGE.swap(stage, Relaxed);
    let since = SINCE.swap(t, Relaxed);
    let ms = (t - since.min(t)) / 1000;
    if was != 0 && ms > 24 {
        super::log(&format!("slow {} {ms} ms", STAGES[was]));
    }
    was
}

pub fn start() {
    std::thread::spawn(|| {
        let mut told = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let (s, since) = (STAGE.load(Relaxed), SINCE.load(Relaxed));
            let t = (super::now() * 1e6) as u64;
            if s != 0 && since != told && t.saturating_sub(since) > 1_500_000 {
                told = since;
                super::log(&format!("stuck in {}", STAGES[s]));
            }
        }
    });
}
