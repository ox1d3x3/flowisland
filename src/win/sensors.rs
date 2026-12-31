//! Watches which apps use the microphone and the camera. Windows notes this for its own privacy
//! settings; only those notes are read here, never a sound or a picture.
use super::{audio, unix, Msg, Ui};
use crate::core::sensors::{combine, package_name, program_path, Use};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

const STORE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore");
/// An app that asks for the microphone often opens it, closes it and opens it again.
const SETTLE: Duration = Duration::from_millis(350);

pub fn start(ui: Ui) {
    std::thread::spawn(move || unsafe {
        let mut store = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, STORE, None, KEY_READ, &mut store) != ERROR_SUCCESS {
            return super::log("microphone and camera: Windows keeps no list here");
        }
        let Ok(changed) = CreateEventW(None, false, false, None) else { return };
        let mut last: Option<Vec<Use>> = None;
        // Asked for before reading, so that nothing is missed in between.
        while watch(store, changed) {
            super::log(&format!("DEBUG keys {:?} {:?}", keys(store, "microphone"), keys(store, "microphone\\NonPackaged")));
            let now = combine(in_use(store, "microphone"), in_use(store, "webcam"));
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                if !ui.send(Msg::Sensors(now)) {
                    break;
                }
            }
            if WaitForSingleObject(changed, INFINITE) != WAIT_OBJECT_0 {
                break;
            }
            std::thread::sleep(SETTLE);
        }
        let _ = CloseHandle(changed);
        let _ = RegCloseKey(store);
    });
}

unsafe fn watch(store: HKEY, changed: HANDLE) -> bool {
    RegNotifyChangeKeyValue(store, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(changed), true) == ERROR_SUCCESS
}

/// Names of the apps that use this now.
unsafe fn in_use(store: HKEY, sensor: &str) -> Vec<String> {
    let mut v: Vec<String> = keys(store, sensor).into_iter().filter(|k| busy(store, &format!("{sensor}\\{k}"))).map(|k| package_name(&k)).collect();
    let other = format!("{sensor}\\NonPackaged");
    v.extend(keys(store, &other).into_iter().filter(|k| busy(store, &format!("{other}\\{k}"))).map(|k| audio::program_name(&program_path(&k)).unwrap_or(k)));
    v.sort();
    v.dedup();
    v
}

unsafe fn keys(at: HKEY, path: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut k = HKEY::default();
    if RegOpenKeyExW(at, &HSTRING::from(path), None, KEY_READ, &mut k) != ERROR_SUCCESS {
        return v;
    }
    for i in 0.. {
        let mut b = [0u16; 260];
        let mut n = b.len() as u32;
        if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS {
            break;
        }
        v.push(String::from_utf16_lossy(&b[..n as usize]));
    }
    let _ = RegCloseKey(k);
    v
}

/// In use: it began, and has no end yet. A beginning before the PC was started is a leftover.
unsafe fn busy(store: HKEY, path: &str) -> bool {
    let read = |name: PCWSTR| {
        let (mut t, mut n) = (0u64, 8u32);
        (RegGetValueW(store, &HSTRING::from(path), name, RRF_RT_REG_QWORD, None, Some(&mut t as *mut u64 as _), Some(&mut n)) == ERROR_SUCCESS).then_some(t)
    };
    // 100 nanoseconds since 1601.
    let unix_of = |t: u64| (t / 10_000_000) as i64 - 11_644_473_600;
    let booted = unix() - (GetTickCount64() / 1000) as i64;
    super::log(&format!("DEBUG {path} {:?} {:?} booted {booted}", read(w!("LastUsedTimeStart")).map(unix_of), read(w!("LastUsedTimeStop"))));
    matches!((read(w!("LastUsedTimeStart")), read(w!("LastUsedTimeStop"))), (Some(a), Some(0)) if unix_of(a) > booted - 5)
}
