//! Looks after the Downloads folder: names and sizes only, and only when something changes there.
use super::{Msg, Ui};
use std::path::PathBuf;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::WAIT_FAILED;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// While something comes in.
const OFTEN: Duration = Duration::from_millis(500);

pub fn folder() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

pub fn start(ui: Ui) {
    std::thread::spawn(move || {
        let Some(dir) = folder().filter(|d| d.is_dir()) else { return };
        let Ok(h) = (unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE) }) else { return };
        loop {
            let _ = unsafe { FindNextChangeNotification(h) };
            let all = files(&dir);
            // Sizes of open files are not reported until they are closed, so those are asked for.
            let busy = all.iter().any(|f| crate::core::downloads::unfinished(&f.0));
            if !ui.send(Msg::Files(all)) || unsafe { WaitForSingleObject(h, if busy { 0 } else { INFINITE }) } == WAIT_FAILED {
                break;
            }
            std::thread::sleep(OFTEN);
        }
        let _ = unsafe { FindCloseChangeNotification(h) };
    });
}

fn files(dir: &std::path::Path) -> Vec<(String, u64)> {
    let Ok(all) = std::fs::read_dir(dir) else { return vec![] };
    all.flatten().filter_map(|e| {
        let name = e.file_name().into_string().ok()?;
        // The list is quick but old for files still being written.
        let m = if crate::core::downloads::unfinished(&name) { std::fs::metadata(e.path()).ok()? } else { e.metadata().ok()? };
        m.is_file().then(|| (name, m.len()))
    }).collect()
}
