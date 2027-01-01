//! The beat of the screen. Pictures are handed over once per beat.
use super::now;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;
use windows::core::{s, w};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Performance::QueryPerformanceFrequency;

/// Longest wait, in milliseconds. While the display is off there is no beat.
const LONGEST: u32 = 30;

/// Waits that ended without a beat, for the log.
pub static MISSED: AtomicU32 = AtomicU32::new(0);

type Wait = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;

/// Waits for the next refresh. Unlike the signal of a single window's pictures, this one comes
/// whether or not Windows has taken the last picture, so nothing can stand still for want of it.
fn wait() -> bool {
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
    ok
}

/// Beats a picture was held back for, because they came sooner than the screen is said to be. For the log.
pub static PASSED: AtomicU32 = AtomicU32::new(0);

/// Waits until a picture may follow the one that began with the beat at `last`, on a screen that
/// shows `hz` a second. Returns when its own beat was.
pub fn follow(last: f64, hz: f64) -> f64 {
    let hz = hz.clamp(20.0, 1000.0);
    // Counted from the beat and not from when drawing began: that can be a moment later, and the
    // next beat would then seem to come too soon and be left out.
    let (from, due) = (now(), last + 0.7 / hz);
    if from >= last + 1.0 / hz {
        return from;
    }
    loop {
        let beat = wait();
        // Another display may beat faster than the one the island is on.
        if now() >= due.min(from + 0.05) {
            return now();
        }
        if beat {
            PASSED.fetch_add(1, Relaxed);
        }
    }
}

/// How often Windows itself says it puts the screen together, in Hz. That can be less than the
/// display could do.
pub fn windows_rate() -> f64 {
    let mut i = DWM_TIMING_INFO { cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    let (mut f, known) = (0i64, unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut i) }.is_ok());
    let _ = unsafe { QueryPerformanceFrequency(&mut f) };
    let period = i.qpcRefreshPeriod; // The fields are packed.
    if known && period > 0 { f as f64 / period as f64 } else { 0.0 }
}
