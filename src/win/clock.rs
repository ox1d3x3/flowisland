//! The beat of the screen. Pictures are handed over once per beat.
use super::now;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;
use windows::core::{s, w};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// Longest wait, in milliseconds. While the display is off there is no beat.
const LONGEST: u32 = 30;

/// Waits that ended without a beat, for the log.
pub static MISSED: AtomicU32 = AtomicU32::new(0);

type Wait = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;

/// Waits for the next refresh. Unlike the signal of a single window's pictures, this one comes
/// whether or not Windows has taken the last picture, so nothing can stand still for want of it.
fn wait() {
    static CLOCK: OnceLock<Option<Wait>> = OnceLock::new();
    let from = now();
    let ok = match CLOCK.get_or_init(|| unsafe {
        let f = GetProcAddress(LoadLibraryW(w!("dcomp.dll")).ok()?, s!("DCompositionWaitForCompositorClock"))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Wait>(f))
    }) {
        // The beat itself answers with the number of handles, which is none.
        Some(f) => match unsafe { f(0, std::ptr::null(), LONGEST) } {
            0x102 => MISSED.fetch_add(1, Relaxed) < u32::MAX,
            n => n == 0,
        },
        None => unsafe { DwmFlush() }.is_ok(),
    };
    if !ok || now() - from < 0.0002 {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Waits until a picture may follow the one of `last`, on a screen that shows `hz` a second.
pub fn follow(last: f64, hz: f64) {
    // Another display may beat faster than the one the island is on.
    let (due, give_up) = (last + 0.7 / hz.clamp(20.0, 1000.0), now() + 0.05);
    while now() < due.min(give_up) {
        wait();
    }
}
