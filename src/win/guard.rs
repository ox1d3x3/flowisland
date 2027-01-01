//! Keeps the island there: starts it again after any crash, and brings the version before back
//! if a new one turns out not to run.
use super::{install, log, shell, tasks, unix, update};
use crate::core::files;
use crate::core::guard::{again, Trial};
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{CreateFileW, WriteFile, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_READ};
use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SetUnhandledExceptionFilter, EXCEPTION_POINTERS, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX};
use windows::Win32::System::Recovery::{RegisterApplicationRestart, RESTART_NO_PATCH, RESTART_NO_REBOOT};
use windows::Win32::System::Threading::{CreateProcessW, GetCurrentProcess, TerminateProcess, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW};

/// Started again after a crash.
pub const CRASHED: &str = "--crashed";
/// The version before watches a new one for ten seconds, and brings itself back then.
const WATCHED: f64 = 9.5;
/// How long a new version has to run until it is trusted, in seconds.
const TRUST: f64 = 120.0;

/// All that is needed after a crash, made ready before one: nothing can be relied on then.
struct Ready {
    exe: Vec<u16>,
    line: Vec<u16>,
    note: Vec<u16>,
    /// Started by the version before.
    new: bool,
}
static READY: OnceLock<Ready> = OnceLock::new();

fn note() -> PathBuf {
    shell::data_dir().join("crash.txt")
}

/// From here on a crash in any part of the program, a driver's included, starts it again.
pub fn arm() {
    let Ok(exe) = std::env::current_exe() else { return };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let _ = std::fs::create_dir_all(shell::data_dir());
    let path = exe.to_string_lossy();
    let _ = READY.set(Ready { exe: wide(&path), line: wide(&format!("\"{path}\" {CRASHED}")), note: wide(&note().to_string_lossy()), new: std::env::args().any(|a| a == "--updated") });
    unsafe {
        // No window about it: nobody would know which program it is about.
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        SetUnhandledExceptionFilter(Some(fell));
        // For what Windows ends without asking, such as damaged memory, and for hangs.
        let _ = RegisterApplicationRestart(w!("--crashed"), RESTART_NO_PATCH | RESTART_NO_REBOOT);
    }
}

/// Starts this program anew. Takes no memory of its own.
fn anew() {
    let Some(r) = READY.get().filter(|r| !r.new || super::now() > WATCHED) else { return };
    unsafe {
        let s = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut p = PROCESS_INFORMATION::default();
        // Windows may write into the line, so it gets a copy.
        let mut line = [0u16; 1200];
        let n = r.line.len().min(line.len() - 1);
        line[..n].copy_from_slice(&r.line[..n]);
        if CreateProcessW(PCWSTR(r.exe.as_ptr()), Some(PWSTR(line.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &s, &mut p).is_ok() {
            let _ = CloseHandle(p.hProcess);
            let _ = CloseHandle(p.hThread);
        }
    }
}

/// Windows calls this, on the thread that fell.
unsafe extern "system" fn fell(e: *const EXCEPTION_POINTERS) -> i32 {
    if let (Some(r), Some(x)) = (READY.get(), e.as_ref().and_then(|e| e.ExceptionRecord.as_ref())) {
        // Two numbers of eight and sixteen digits. What they mean is worked out by the next copy.
        let mut b = *b"00000000 0000000000000000";
        let hex = |n: u64, to: &mut [u8]| to.iter_mut().rev().enumerate().for_each(|(i, c)| *c = b"0123456789ABCDEF"[(n >> (4 * i) & 15) as usize]);
        hex(x.ExceptionCode.0 as u32 as u64, &mut b[..8]);
        hex(x.ExceptionAddress as u64, &mut b[9..]);
        let (mut module, mut n) = (windows::Win32::Foundation::HMODULE::default(), [0u16; 260]);
        use windows::Win32::System::LibraryLoader::*;
        let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(x.ExceptionAddress as _), &mut module);
        let len = if module.is_invalid() { 0 } else { GetModuleFileNameW(Some(module), &mut n) as usize };
        let start = n[..len].iter().rposition(|c| *c == b'\\' as u16).map_or(0, |i| i + 1);
        let mut name = [b' '; 64];
        for (to, c) in name[1..].iter_mut().zip(&n[start..len]) {
            *to = if (32..127).contains(c) { *c as u8 } else { b'?' };
        }
        if let Ok(f) = CreateFileW(PCWSTR(r.note.as_ptr()), FILE_GENERIC_WRITE.0, FILE_SHARE_READ, None, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, None) {
            let _ = WriteFile(f, Some(&b), None, None);
            let _ = WriteFile(f, Some(&name), None, None);
            let _ = CloseHandle(f);
        }
    }
    anew();
    end()
}

fn end() -> ! {
    unsafe {
        // At once: cleaning up after a crash is how programs hang.
        let _ = TerminateProcess(GetCurrentProcess(), 3);
    }
    std::process::abort()
}

/// An error this program noticed itself.
pub fn crashed(what: &str) {
    log(&format!("crash: {what}"));
    super::keep::finish(); // The last lines of the detailed log matter most.
    if READY.get().is_some() {
        anew();
        end();
    }
}

fn list() -> PathBuf {
    shell::data_dir().join("crashes.txt")
}

fn trial() -> PathBuf {
    shell::data_dir().join("trial.txt")
}

fn on_trial() -> Option<Trial> {
    Trial::read(&std::fs::read_to_string(trial()).ok()?).filter(|t| t.version == update::VERSION)
}

/// What to do about earlier crashes, now that this copy is the only one.
#[derive(PartialEq)]
pub enum Next {
    Go,
    /// It keeps crashing.
    Stop,
    /// The version before is in place again. Start that, and never mind this one.
    Back,
}

pub fn begin(args: &[String]) -> Next {
    let has = |w: &str| args.iter().any(|a| a == w);
    let crashed = has(CRASHED);
    if crashed {
        if let Ok(s) = std::fs::read_to_string(note()) {
            let mut p = s.split_whitespace();
            log(&format!("crash: {} at {} in {}", p.next().unwrap_or("?"), p.next().unwrap_or("?"), p.collect::<Vec<_>>().join(" ")));
            let _ = std::fs::remove_file(note());
        }
    }
    if has("--updated") {
        let _ = files::write(&trial(), &Trial { version: update::VERSION.into(), lost: 0 }.text());
    }
    if let Some(mut t) = on_trial() {
        if t.failed(crashed) {
            let _ = std::fs::remove_file(trial());
            match back() {
                Ok(()) => return Next::Back,
                Err(e) => log(&format!("update: could not go back: {e}")),
            }
        } else {
            t.lost += 1; // Taken back when it ends well.
            let _ = files::write(&trial(), &t.text());
        }
    }
    if crashed {
        let mut past: Vec<i64> = std::fs::read_to_string(list()).unwrap_or_default().split_whitespace().filter_map(|n| n.parse().ok()).collect();
        let ok = again(&mut past, unix());
        let _ = files::write(&list(), &past.iter().map(i64::to_string).collect::<Vec<_>>().join(" "));
        if !ok {
            log("it keeps crashing, so it stays closed until it is opened again");
            return Next::Stop;
        }
        log("started again after a crash");
    }
    Next::Go
}

fn back() -> Result<(), String> {
    if install::closed() {
        tasks::UNDO.run(30).map_err(|e| e.to_string())
    } else {
        update::undo(&std::env::current_exe().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}

/// Call now and then. True once this version is trusted, and the one before can go.
pub fn trusted(t: f64) -> bool {
    if t < TRUST {
        return !trial().exists();
    }
    let _ = std::fs::remove_file(trial());
    true
}

/// It is closed on purpose, or with Windows, so this start was a good one.
pub fn ends_well() {
    if let Some(mut t) = on_trial() {
        t.lost = t.lost.saturating_sub(1);
        let _ = files::write(&trial(), &t.text());
    }
}
