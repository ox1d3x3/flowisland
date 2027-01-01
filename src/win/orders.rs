//! What the search can have the PC do: run a command, sleep, restart, sign out, empty the bin.
use super::shell::log;
use crate::core::search::Todo;
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Opens a file, an app or an address, with what comes after the program's name.
pub fn run(target: String, rest: String, admin: bool) {
    std::thread::spawn(move || go(target, rest, admin));
}

/// Runs a command as it was typed. Looking whether it is a file can take long on another PC.
pub fn command(c: String, admin: bool) {
    std::thread::spawn(move || {
        let (target, rest) = split(&c);
        go(target, rest, admin);
    });
}

fn go(target: String, rest: String, admin: bool) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let (t, r) = (HSTRING::from(target.as_str()), HSTRING::from(rest.as_str()));
        let home = HSTRING::from(std::env::var("USERPROFILE").unwrap_or_default());
        let mut i = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            // Windows itself says what is wrong with a command.
            fMask: SEE_MASK_NOASYNC | SEE_MASK_DOENVSUBST,
            lpVerb: if admin { w!("runas") } else { PCWSTR::null() },
            lpFile: PCWSTR(t.as_ptr()),
            lpParameters: PCWSTR(r.as_ptr()),
            lpDirectory: PCWSTR(home.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut i) {
            log(&format!("could not run that: {e}")); // What was typed stays out of the log.
        }
    }
}

/// The program in a command, and what follows it.
fn split(c: &str) -> (String, String) {
    let c = c.trim();
    let (a, b) = match c.strip_prefix('"').and_then(|r| r.split_once('"')) {
        Some(x) => x,
        // A path with spaces in it needs no quotation marks if it is all there is.
        None if std::path::Path::new(c).exists() => (c, ""),
        None => c.split_once(char::is_whitespace).unwrap_or((c, "")),
    };
    (a.into(), b.trim().into())
}

pub fn carry_out(t: Todo) {
    std::thread::spawn(move || {
        let r = unsafe {
            match t {
                Todo::Sleep => allow().and_then(|_| if SetSuspendState(0, 0, 0) != 0 { Ok(()) } else { Err(windows::core::Error::from_thread()) }),
                // Without force: a program with unsaved work may still speak up.
                Todo::Restart => allow().and_then(|_| ExitWindowsEx(EWX_REBOOT | EWX_RESTARTAPPS, SHTDN_REASON_FLAG_PLANNED)),
                Todo::ShutDown => allow().and_then(|_| ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED)),
                Todo::SignOut => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED),
                Todo::EmptyBin => {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI)
                }
                _ => Ok(()),
            }
        };
        if let Err(e) = r {
            log(&format!("{}: {e}", t.name()));
        }
    });
}

/// Windows wants to be told that a program means to do this.
unsafe fn allow() -> Result<()> {
    let mut token = HANDLE::default();
    OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
    let mut id = LUID::default();
    let r = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut id).and_then(|_| {
        let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED }] };
        AdjustTokenPrivileges(token, false, Some(&p), 0, None, None)
    });
    let _ = CloseHandle(token);
    r
}
