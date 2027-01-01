//! Notices when drawing gets stuck and writes down where, so that trouble on one PC can be
//! understood from its log.
use super::trace;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

const NAMES: [&str; 14] = ["sleep", "waiting for the screen", "messages", "events", "step", "drawing", "finishing the picture", "moving the window", "showing the picture", "drawing settings", "finishing settings", "opening settings", "closing settings", "a file being dragged"];
pub const ASLEEP: usize = 0;
pub const WAIT: usize = 1;
pub const MESSAGES: usize = 2;
pub const EVENTS: usize = 3;
pub const STEP: usize = 4;
pub const DRAW: usize = 5;
pub const FINISH: usize = 6;
pub const WINDOW: usize = 7;
pub const SHOW: usize = 8;
pub const SETTINGS: usize = 9;
const FINISH_SETTINGS: usize = 10;
pub const OPEN: usize = 11;
pub const CLOSE: usize = 12;
/// Windows holds the thread for as long as the user drags.
pub const DRAG: usize = 13;

static STAGE: AtomicUsize = AtomicUsize::new(ASLEEP);
static SINCE: AtomicU64 = AtomicU64::new(0);
/// Lines written, so that a bad day does not fill the log.
static LINES: AtomicU32 = AtomicU32::new(0);

fn micros() -> u64 {
    (super::now() * 1e6) as u64
}

pub fn write(s: &str) {
    trace::note(|| s.into());
    if LINES.fetch_add(1, Relaxed) < 40 {
        super::log(s);
    }
}

/// The main thread begins this.
pub fn at(stage: usize) {
    let t = micros();
    let was = STAGE.load(Relaxed);
    STAGE.store(if stage == FINISH && was == SETTINGS { FINISH_SETTINGS } else { stage }, Relaxed);
    let ms = t.saturating_sub(SINCE.swap(t, Relaxed)) / 1000;
    if was != ASLEEP && was != DRAG && (if was == WAIT { 40 } else { 12 }..80).contains(&ms) {
        trace::note(|| format!("slow: {} took {ms} ms", NAMES[was]));
    }
    if was != ASLEEP && was != DRAG && ms >= 80 {
        write(&format!("slow: {} took {ms} ms", NAMES[was]));
    }
}

/// What the other threads are busy with, and for how many milliseconds. Counted here rather than
/// taken from the clock, which goes on while the PC sleeps.
static WORK: Mutex<Vec<(&'static str, u64)>> = Mutex::new(Vec::new());
/// Even several headsets that don't answer take less.
const LONG: u64 = 90_000;

pub struct Work(&'static str);

/// A thread does this for as long as the answer lives. It should be over soon.
pub fn work(name: &'static str) -> Work {
    WORK.lock().unwrap_or_else(|e| e.into_inner()).push((name, 0));
    Work(name)
}

impl Drop for Work {
    fn drop(&mut self) {
        let mut all = WORK.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = all.iter().position(|w| w.0 == self.0) {
            if all.swap_remove(i).1 >= LONG {
                write(&format!("goes on: {}", self.0));
            }
        }
    }
}

/// Tells of a stop that has not ended, since the program may be closed before it does.
pub fn start() {
    std::thread::spawn(|| {
        let mut told = 0;
        loop {
            let pause = if trace::on() { 250 } else { 1000 };
            std::thread::sleep(std::time::Duration::from_millis(pause));
            let mut late = vec![];
            for w in WORK.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() {
                if w.1 < LONG && w.1 + pause >= LONG {
                    late.push(w.0);
                }
                w.1 += pause;
            }
            late.iter().for_each(|n| write(&format!("no answer for {} s: {n}", LONG / 1000)));
            let (stage, since) = (STAGE.load(Relaxed), SINCE.load(Relaxed));
            let ms = micros().saturating_sub(since) / 1000;
            if stage != ASLEEP && ms > 400 {
                trace::note(|| format!("still in: {} after {ms} ms", NAMES[stage]));
            }
            if stage != ASLEEP && stage != DRAG && since != told && micros().saturating_sub(since) > 2_000_000 {
                told = since;
                write(&format!("stuck: {}", NAMES[stage]));
            }
        }
    });
}
