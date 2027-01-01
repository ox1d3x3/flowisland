//! Puts FlowIsland among the installed apps and takes it away again: a place of its own, the Start
//! menu, Windows' list of apps, and starting by name. All of it belongs to the user's account, so
//! no administrator is needed.
use super::{quiet, shell, update};
use crate::core::config::Config;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};
use windows::core::{w, Interface, Result, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Held by the copy that runs.
pub const LOCK: PCWSTR = w!("FlowIsland.single");
pub const REMOVE: &str = "--uninstall";
const QUIET: &str = "--quiet";
const ID: PCWSTR = w!("Ox1d3x3.FlowIsland");
const ENTRY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FlowIsland");
const BY_NAME: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\FlowIsland.exe");
/// System.AppUserModel.ID
const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("FlowIsland"))
}

pub fn program() -> Option<PathBuf> {
    Some(folder()?.join("FlowIsland.exe"))
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Whether this copy is the installed one.
pub fn here() -> bool {
    matches!((std::env::current_exe(), program()), (Ok(a), Some(b)) if same(&a, &b))
}

fn text(key: PCWSTR, name: PCWSTR, s: &str) -> Result<()> {
    let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, Some(u.as_ptr() as _), (u.len() * 2) as u32).ok() }
}

fn number(key: PCWSTR, name: PCWSTR, n: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&n as *const u32 as _), 4).ok() }
}

fn read(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = std::mem::size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}

/// Tells Windows which app this is, so that its windows and its entry in Start belong together.
pub fn name_itself() {
    unsafe { let _ = SetCurrentProcessExplicitAppUserModelID(ID); }
}

fn in_start() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Programs, KNOWN_FOLDER_FLAG(0), None)?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(PathBuf::from(s).join("FlowIsland.lnk"))
    }
}

fn add_to_start(exe: &Path) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetDescription(w!("A live island for Windows 11"))?;
        if let Some(d) = exe.parent() {
            l.SetWorkingDirectory(&HSTRING::from(d))?;
        }
        let p: IPropertyStore = l.cast()?;
        p.SetValue(&APP_ID, &PROPVARIANT::from("Ox1d3x3.FlowIsland"))?;
        p.Commit()?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(in_start()?.as_path()), true)
    }
}

fn register(exe: &Path) -> Result<()> {
    let p = exe.to_string_lossy();
    for (name, s) in [
        (w!("DisplayName"), "FlowIsland".to_string()),
        (w!("DisplayIcon"), p.to_string()),
        (w!("Publisher"), "Ox1d3x3".into()),
        (w!("InstallLocation"), exe.parent().unwrap_or(exe).to_string_lossy().into_owned()),
        (w!("UninstallString"), format!("\"{p}\" {REMOVE}")),
        (w!("QuietUninstallString"), format!("\"{p}\" {REMOVE} {QUIET}")),
        (w!("URLInfoAbout"), "https://github.com/ox1d3x3/flowisland".into()),
    ] {
        text(ENTRY, name, &s)?;
    }
    number(ENTRY, w!("NoModify"), 1)?;
    number(ENTRY, w!("NoRepair"), 1)?;
    version(exe)?;
    text(BY_NAME, PCWSTR::null(), &p)
}

fn version(exe: &Path) -> Result<()> {
    text(ENTRY, w!("DisplayVersion"), update::VERSION)?;
    number(ENTRY, w!("EstimatedSize"), fs::metadata(exe).map_or(0, |m| (m.len() >> 10) as u32))
}

/// Copies this program to its place and tells Windows about it. Undoes what it did if a part fails.
pub fn install() -> io::Result<PathBuf> {
    let (dir, exe) = folder().zip(program()).ok_or(io::ErrorKind::NotFound)?;
    let had = exe.exists();
    fs::create_dir_all(&dir)?;
    let new = dir.join("FlowIsland.part");
    fs::write(&new, fs::read(std::env::current_exe()?)?)?;
    fs::rename(&new, &exe).inspect_err(|_| { let _ = fs::remove_file(&new); })?;
    if let Err(e) = register(&exe).and_then(|_| add_to_start(&exe)) {
        if !had {
            forget(&exe);
        }
        return Err(io::Error::other(e.to_string()));
    }
    shell::start_with_windows(&exe);
    Ok(exe)
}

/// After an update, so that Windows' list shows the right version.
pub fn refresh() {
    if here() && read(ENTRY, w!("DisplayVersion")).is_some_and(|v| v != update::VERSION) {
        if let Some(Err(e)) = program().map(|p| version(&p)) {
            super::log(&format!("install: {e}"));
        }
    }
}

/// Opens the same question as Windows' list of apps does.
pub fn ask_to_remove() {
    if let Some(p) = program() {
        let _ = std::process::Command::new(p).arg(REMOVE).spawn();
    }
}

/// Takes away the program and everything that names it. Returns what is left.
fn forget(exe: &Path) -> Vec<PathBuf> {
    if shell::startup_target().is_some_and(|t| t.eq_ignore_ascii_case(&exe.to_string_lossy())) {
        shell::set_startup(false);
    }
    if let Ok(l) = in_start() {
        let _ = fs::remove_file(l);
    }
    let mut left = vec![];
    for f in [exe.to_path_buf(), exe.with_extension("old.exe"), exe.with_extension("new.exe"), exe.with_extension("part")] {
        // Just closed, it may be held a moment longer.
        let end = Instant::now() + Duration::from_secs(5);
        while let Err(e) = fs::remove_file(&f) {
            if e.kind() == io::ErrorKind::NotFound {
                break;
            }
            if Instant::now() > end {
                left.push(f);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    if let Some(d) = exe.parent() {
        let _ = fs::remove_dir(d); // Only if it is empty.
    }
    if left.is_empty() {
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, ENTRY);
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, BY_NAME);
        }
    }
    left
}

fn say(s: &str, kind: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(s), w!("FlowIsland"), kind | MB_SETFOREGROUND | MB_TOPMOST) }
}

/// Closes the running copy the ordinary way, so that it saves, and waits until it is gone.
fn close_running() -> bool {
    for _ in 0..100 {
        unsafe {
            if let Ok(l) = CreateMutexW(None, false, LOCK) {
                let free = GetLastError() != ERROR_ALREADY_EXISTS;
                let _ = CloseHandle(l);
                if free {
                    return true;
                }
            }
            if let Ok(h) = FindWindowW(w!("FlowIslandWindow"), None) {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// What `--uninstall` does. Returns the exit code.
pub fn remove(args: &[String]) -> i32 {
    let quietly = args.iter().any(|a| a == QUIET);
    // A program can't delete itself while it runs, so a copy does it. Windows clears that folder itself.
    if here() {
        let copy = std::env::temp_dir().join("FlowIsland-uninstall.exe");
        let Ok(me) = std::env::current_exe() else { return 1 };
        let started = fs::read(me).and_then(|b| fs::write(&copy, b)).and_then(|_| std::process::Command::new(&copy).args(&args[1..]).spawn());
        return match started {
            Ok(_) => 0, // Waiting would keep this file in use.
            Err(e) => {
                super::log(&format!("remove: {e}"));
                1
            }
        };
    }
    let Some(exe) = program().filter(|p| p.exists()) else { return 1 };
    if !quietly && say("Remove FlowIsland from this PC?", MB_YESNO | MB_ICONQUESTION) != IDYES {
        return 0;
    }
    let data = !quietly && say("Also delete your settings, themes and battery history?\n\nChoose No if you may come back.", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    if !close_running() {
        if !quietly {
            say("FlowIsland is still running. Quit it from its icon beside the clock, and try again.", MB_ICONWARNING);
        }
        return 1;
    }
    // Windows' own pop-ups come back, or there would be none at all.
    if let Some(p) = Config::load(&shell::data_dir().join("settings.json")).popups_before {
        quiet::put_back(&p);
    }
    let left = forget(&exe);
    if data {
        let _ = fs::remove_dir_all(shell::data_dir());
    }
    if !left.is_empty() {
        if !quietly {
            say(&format!("This could not be deleted:\n{}", left.iter().map(|l| l.to_string_lossy()).collect::<Vec<_>>().join("\n")), MB_ICONWARNING);
        }
        return 1;
    }
    0
}

/// For the report.
pub fn probe() -> String {
    let admin = unsafe { IsUserAnAdmin() }.as_bool();
    format!("{}, listed as {}, in Start {}{}", if here() { "installed" } else { "on its own" }, read(ENTRY, w!("DisplayVersion")).unwrap_or("nothing".into()), in_start().is_ok_and(|l| l.exists()), if admin { ", running as administrator, so files can't be dropped on it" } else { "" })
}
