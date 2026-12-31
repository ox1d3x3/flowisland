//! Small Windows helpers: tray icon, clipboard, launching, start-up, log.
use std::io::Write;
use std::path::PathBuf;
use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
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
            log(&format!("could not open {target}: {e}"));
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

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("FlowIsland");

pub fn runs_at_startup() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None).is_ok() }
}

/// The Windows setting used for the taskbar and Start.
pub fn windows_is_light() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)).is_ok() && v == 1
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
        } else if let Ok(p) = std::env::current_exe() {
            let u: Vec<u16> = format!("\"{}\"", p.display()).encode_utf16().chain([0]).collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(u.as_ptr() as _), (u.len() * 2) as u32);
        }
    }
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

/// True when a game, video or presentation covers the island's screen.
pub fn fullscreen_on(me: HWND, monitor: HMONITOR) -> bool {
    unsafe {
        if let Ok(s) = SHQueryUserNotificationState() {
            if s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE {
                return true;
            }
        }
        let f = GetForegroundWindow();
        if f.is_invalid() || f == me || f == GetDesktopWindow() || f == GetShellWindow() || MonitorFromWindow(f, MONITOR_DEFAULTTONULL) != monitor {
            return false;
        }
        let mut name = [0u16; 64];
        let n = GetClassNameW(f, &mut name).max(0) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        if matches!(name.as_str(), "WorkerW" | "Progman" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging") {
            return false;
        }
        // A maximised window with a hidden taskbar also covers the screen.
        if IsZoomed(f).as_bool() && GetWindowLongPtrW(f, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mut r = RECT::default();
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(f, &mut r).is_err() || !GetMonitorInfoW(monitor, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}
