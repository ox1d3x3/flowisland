//! Small Windows helpers: tray icon, clipboard, launching, start-up, log.
use crate::core::games::{is_game, Cover};
use crate::core::screen::{covered, Window};
use std::io::Write;
use std::path::PathBuf;
use windows::core::{w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("FlowIsland")
}

pub fn log(s: &str) {
    let p = data_dir().join("log.txt");
    let _ = std::fs::create_dir_all(data_dir());
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 256 << 10) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "[{}] {s}", super::unix());
    }
}

/// Started while the copy before it is still on its way out.
pub const AGAIN: &str = "--again";

/// Memory in MB and handles this program has.
pub fn holds() -> (usize, u32) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
    let (mut m, mut n) = (PROCESS_MEMORY_COUNTERS::default(), 0);
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
        let _ = GetProcessHandleCount(GetCurrentProcess(), &mut n);
    }
    (m.PagefileUsage >> 20, n)
}

/// Opens an address, settings page or app without ever showing an error box.
pub fn open(target: String) {
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let t = HSTRING::from(target.as_str());
        let mut i = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpFile: PCWSTR(t.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut i) {
            log(&format!("could not open {}: {e}", if target.contains(":\\") { "a file" } else { &target }));
        }
    });
}

/// Shows a file in its folder.
pub fn reveal(p: PathBuf) {
    // Explorer wants its own way of quoting. A file name can't hold a quotation mark.
    use std::os::windows::process::CommandExt;
    // Starting a program can take a tenth of a second, which the island has not got.
    std::thread::spawn(move || {
        if let Err(e) = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn() {
            log(&format!("could not show a file: {e}"));
        }
    });
}

pub fn open_app(app_id: &str) {
    if !app_id.is_empty() {
        open(format!("shell:AppsFolder\\{app_id}"));
    }
}

pub fn copy(hwnd: HWND, s: &str) -> bool {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
        let mut done = false;
        if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2) {
            let p = GlobalLock(m) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len());
                let _ = GlobalUnlock(m);
                done = SetClipboardData(13, Some(HANDLE(m.0))).is_ok(); // CF_UNICODETEXT
            }
        }
        let _ = CloseClipboard();
        done
    }
}

/// The first part of the text on the clipboard.
pub fn paste(hwnd: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(hwnd)).ok()?;
        let s = GetClipboardData(13).ok().and_then(|h| { // CF_UNICODETEXT
            let m = HGLOBAL(h.0);
            let p = GlobalLock(m) as *const u16;
            if p.is_null() {
                return None;
            }
            let n = (GlobalSize(m) / 2).min(400);
            let u = std::slice::from_raw_parts(p, n);
            let s = String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(n)]);
            let _ = GlobalUnlock(m);
            Some(s)
        });
        let _ = CloseClipboard();
        s
    }
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("FlowIsland");

/// Windows' sound for a notification. The first one after signing in can take Windows a fifth of a second to find.
pub fn chime() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_NODEFAULT, SND_SYSTEM};
    std::thread::spawn(|| unsafe { let _ = PlaySoundW(w!("Notification.Default"), None, SND_ALIAS | SND_NODEFAULT | SND_SYSTEM); });
}

/// Given by our job at sign-in.
pub const SIGN_IN: &str = "--sign-in";

/// Whether the user's desktop is there. Just after signing in, the taskbar tells when it is ready. It can also be
/// hidden for good, or another program can have a window of that name, so it is not waited for later on.
pub fn desktop() -> bool {
    unsafe { !GetShellWindow().is_invalid() && (FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) || desktop_age().is_none_or(|s| s > SETTLED)) }
}

/// Seconds after which a desktop is ready, whatever its taskbar looks like.
const SETTLED: f64 = 6.0;

/// How many seconds ago the desktop's program started.
pub fn desktop_age() -> Option<f64> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut id));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let s = age(p);
        let _ = CloseHandle(p);
        s
    }
}

/// How many seconds ago Windows began to load this program.
pub fn own_age() -> f64 {
    age(unsafe { windows::Win32::System::Threading::GetCurrentProcess() }).unwrap_or(0.0)
}

fn age(p: HANDLE) -> Option<f64> {
    let [mut from, mut a, mut b, mut c] = [FILETIME::default(); 4];
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    unsafe {
        windows::Win32::System::Threading::GetProcessTimes(p, &mut from, &mut a, &mut b, &mut c).ok()?;
        Some(n(windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime()) - n(from))
    }
}

/// Where Windows notes which programs were switched off in Task Manager or its settings.
const ALLOWED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

/// Whether Windows really starts this program.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Startup {
    Off,
    On,
    /// Windows has it in its list, but somebody switched it off there.
    Barred,
    /// It is on for another copy.
    Elsewhere,
    /// Windows leaves out programs that are set to always run as administrator.
    Admin,
}

pub fn startup() -> Startup {
    let Some(t) = startup_target() else { return Startup::Off };
    let me = std::env::current_exe().unwrap_or_default();
    let (mut b, mut n) = ([0u8; 32], 32u32);
    let barred = unsafe { RegGetValueW(HKEY_CURRENT_USER, ALLOWED, NAME, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok() };
    if barred && b[0] & 1 == 1 {
        Startup::Barred
    } else if !super::install::same(std::path::Path::new(&t), &me) {
        Startup::Elsewhere
    } else if always_admin(&me) {
        Startup::Admin
    } else {
        Startup::On
    }
}

/// "Run this program as an administrator", in the properties of the file.
fn always_admin(me: &std::path::Path) -> bool {
    let (me, mut b) = (HSTRING::from(me), [0u16; 256]);
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().any(|root| {
        let mut n = std::mem::size_of_val(&b) as u32;
        let key = w!("Software\\Microsoft\\Windows NT\\CurrentVersion\\AppCompatFlags\\Layers");
        let there = unsafe { RegGetValueW(root, key, &me, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok() };
        there && String::from_utf16_lossy(&b[..n as usize / 2]).contains("RUNASADMIN")
    })
}

/// Windows keeps starting the path where the program was when this was switched on. After a move
/// to another folder there is nothing there any more, and Windows doesn't say so.
pub fn mend_startup() {
    mend_entry();
    std::thread::spawn(|| if let (Startup::On, Ok(me)) = (startup(), std::env::current_exe()) {
        early(&me);
    });
}

fn mend_entry() {
    let Some(t) = startup_target() else { return };
    let there = std::path::Path::new(&t).exists();
    if there && (super::install::program().is_some() || super::install::may_stay().is_none()) {
        return;
    }
    let Some(p) = super::install::program().or_else(|| std::env::current_exe().ok()) else { return };
    if !super::install::same(std::path::Path::new(&t), &p) {
        enter(&p);
        log(&format!("start with Windows: it pointed to {}, and now to this one", if there { "another copy" } else { "a file that is gone" }));
    }
}

/// The Windows setting used for the taskbar and Start.
pub fn windows_is_light() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)).is_ok() && v == 1
    }
}

/// What Windows calls the user: the first name where it is known, or else the account's.
pub fn user() -> String {
    use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameDisplay};
    use windows::Win32::System::WindowsProgramming::GetUserNameW;
    let mut b = [0u16; 128];
    let mut n = b.len() as u32;
    unsafe {
        if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) == 0 || n == 0 {
            n = b.len() as u32;
            // This one counts the zero at the end as well.
            n = if GetUserNameW(Some(PWSTR(b.as_mut_ptr())), &mut n).is_ok() { n.saturating_sub(1) } else { 0 };
        }
    }
    String::from_utf16_lossy(&b[..n as usize]).split_whitespace().next().unwrap_or("").into()
}

/// Seconds since the last key or movement of the mouse, in any app.
pub fn idle() -> f64 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut i).as_bool() {
            return 0.0;
        }
        windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) as f64 / 1000.0
    }
}

/// Whether Windows is set to animate windows and controls.
pub fn animations() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut BOOL as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    on.as_bool()
}

pub fn set_startup(on: bool) {
    unsafe {
        if !on {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
            super::tasks::sign_in_gone();
        } else if let Ok(p) = std::env::current_exe() {
            // Asked for here, so a no in Task Manager is out of date.
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, ALLOWED, NAME);
            start_with_windows(&p);
        }
    }
}

pub fn start_with_windows(p: &std::path::Path) {
    enter(p);
    early(p);
}

/// Windows holds back the programs in its list for a while after signing in. A job of our own
/// starts at once. The entry in the list stays: it is what Task Manager shows and can switch off,
/// it counts for the job as well, and it is there should the job not work.
fn early(p: &std::path::Path) {
    if let Err(e) = super::tasks::at_sign_in(p) {
        log(&format!("start with Windows: only through Windows' own list: {e}"));
    }
}

fn enter(p: &std::path::Path) {
    let u: Vec<u16> = format!("\"{}\"", p.display()).encode_utf16().chain([0]).collect();
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(u.as_ptr() as _), (u.len() * 2) as u32);
    }
}

/// The program Windows starts.
pub fn startup_target() -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = std::mem::size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).trim_matches('"').to_string())
}

pub fn tray(hwnd: HWND, msg: u32, add: bool) {
    unsafe {
        let mut d = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
        if !add {
            let _ = Shell_NotifyIconW(NIM_DELETE, &d);
            return;
        }
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = msg;
        let h = GetModuleHandleW(None).unwrap_or_default();
        d.hIcon = LoadIconW(Some(h.into()), PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        for (a, b) in d.szTip.iter_mut().zip("FlowIsland".encode_utf16()) {
            *a = b;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
    }
}

/// True when a full-screen app, game, video or presentation covers the island's display.
/// Looks when asked, on a thread of its own: Windows asks Explorer, which can take its time to answer.
pub fn fullscreen(ui: super::Ui) -> std::sync::mpsc::Sender<(isize, isize)> {
    let (tx, rx) = std::sync::mpsc::channel::<(isize, isize)>();
    std::thread::spawn(move || {
        let mut last = (String::new(), false);
        for (me, monitor) in rx {
            if !ui.send(super::Msg::Full(fullscreen_on(HWND(me as _), HMONITOR(monitor as _), &mut last))) {
                return;
            }
        }
    });
    tx
}

/// `last` is the program that was asked about before, and whether it is a game.
fn fullscreen_on(me: HWND, monitor: HMONITOR, last: &mut (String, bool)) -> Cover {
    unsafe {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
            return Cover::Nothing;
        }
        let state = SHQueryUserNotificationState().ok();
        if state == Some(QUNS_PRESENTATION_MODE) {
            return Cover::App;
        }
        let mut found: (HWND, HMONITOR, RECT, Vec<Window>, Vec<HWND>) = (me, monitor, mi.rcMonitor, Vec::new(), Vec::new());
        let _ = EnumWindows(Some(add_window), LPARAM(&mut found as *mut _ as isize));
        let Some(w) = covered(found.3).and_then(|i| found.4.get(i)) else { return Cover::Nothing };
        let mut pid = 0;
        GetWindowThreadProcessId(*w, Some(&mut pid));
        let path = super::audio::program_path(pid).unwrap_or_default();
        if path != last.0 || path.is_empty() {
            *last = (path.clone(), is_game(&path, &known_games()));
            super::trace::note(|| format!("full screen: {}", if last.1 { "a game" } else { "an app" }));
        }
        // Only games take the display for themselves, and Windows may not say whose window it is.
        if last.1 || state == Some(QUNS_RUNNING_D3D_FULL_SCREEN) { Cover::Game } else { Cover::App }
    }
}

/// What Windows' own Game Bar has recognised as games on this PC.
fn known_games() -> Vec<String> {
    const STORE: &str = "System\\GameConfigStore\\Children";
    let path = |k: String| unsafe {
        let mut b = [0u16; 1024];
        let mut n = std::mem::size_of_val(&b) as u32;
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{STORE}\\{k}")), w!("MatchedExeFullPath"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
    };
    unsafe { super::sensors::keys(HKEY_CURRENT_USER, STORE) }.into_iter().take(1000).filter_map(path).collect()
}

/// Called for every window from the top down.
unsafe extern "system" fn add_window(h: HWND, p: LPARAM) -> BOOL {
    let (me, monitor, screen, out, all) = &mut *(p.0 as *mut (HWND, HMONITOR, RECT, Vec<Window>, Vec<HWND>));
    // A maximised window sticks out a little onto the next display, so ask Windows where it belongs.
    if h == *me || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || MonitorFromWindow(h, MONITOR_DEFAULTTONULL) != *monitor {
        return BOOL(1);
    }
    let style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    let mut name = [0u16; 64];
    let n = GetClassNameW(h, &mut name).max(0) as usize;
    let name = String::from_utf16_lossy(&name[..n]);
    let desktop = matches!(name.as_str(), "WorkerW" | "Progman");
    // The taskbar, Start, Alt+Tab, and layers that programs lay over the whole display.
    let shell = matches!(name.as_str(), "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging");
    if !desktop && (shell || style & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE).0 != 0) {
        return BOOL(1);
    }
    // Apps that Windows keeps ready, or that are on another virtual desktop.
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4).is_ok() && cloaked != 0 {
        return BOOL(1);
    }
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r).is_err() || r.right - r.left < 40 || r.bottom - r.top < 40 {
        return BOOL(1);
    }
    let caption = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
    let w = Window {
        covers: r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom,
        framed: IsZoomed(h).as_bool() && caption,
        topmost: style & WS_EX_TOPMOST.0 != 0,
        desktop,
    };
    out.push(w);
    all.push(h);
    BOOL(!(desktop || w.covers || !w.topmost) as i32) // The answer is known, so look no further.
}
