//! Puts FlowIsland among the installed apps and takes it away again: a place to stay, the Start
//! menu, Windows' list of apps, and starting by name.
//!
//! Its usual place is Program Files. Windows asks for permission for that, once, and only the part
//! that needs it runs with it. Kept in a folder of the user's own, it needs no permission at all.
use super::{quiet, shell, tasks, update};
use crate::core::config::Config;
use crate::core::place::within;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};
use windows::core::{w, Interface, Result, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::System::Threading::{CreateMutexW, GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Held by the copy that runs.
pub const LOCK: PCWSTR = w!("FlowIsland.single");
pub const INSTALL: &str = "--install";
pub const REMOVE: &str = "--uninstall";
/// With `--install`: where it is now.
const STAY: &str = "--here";
const QUIET: &str = "--quiet";
/// The parts that need an administrator.
const PUT: &str = "--admin-install";
const TAKE: &str = "--admin-uninstall";
const ID: PCWSTR = w!("Ox1d3x3.FlowIsland");
const ENTRY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\FlowIsland");
const BY_NAME: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\FlowIsland.exe");
/// System.AppUserModel.ID
const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

/// For everyone on this PC in Program Files, or for this user in a folder of their own.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Shared,
    Own,
}

impl Kind {
    fn root(self) -> HKEY {
        if self == Kind::Shared { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }
    }

    fn text(self, key: PCWSTR, name: PCWSTR, s: &str) -> Result<()> {
        let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(self.root(), key, name, REG_SZ.0, Some(u.as_ptr() as _), (u.len() * 2) as u32).ok() }
    }

    fn number(self, key: PCWSTR, name: PCWSTR, n: u32) -> Result<()> {
        unsafe { RegSetKeyValueW(self.root(), key, name, REG_DWORD.0, Some(&n as *const u32 as _), 4).ok() }
    }

    fn read(self, name: PCWSTR) -> Option<String> {
        let mut b = [0u16; 1024];
        let mut n = std::mem::size_of_val(&b) as u32;
        unsafe { RegGetValueW(self.root(), ENTRY, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
        Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
    }

    /// The program it was installed as, if it is still there.
    fn program(self) -> Option<PathBuf> {
        self.read(w!("DisplayIcon")).map(PathBuf::from).filter(|p| p.exists())
    }

    fn in_start(self) -> Result<PathBuf> {
        Ok(known(if self == Kind::Shared { &FOLDERID_CommonPrograms } else { &FOLDERID_Programs })?.join("FlowIsland.lnk"))
    }

    fn add_to_start(self, exe: &Path) -> Result<()> {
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
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(self.in_start()?.as_path()), true)
        }
    }

    /// Windows' list of apps, starting by name, and the Start menu.
    fn register(self, exe: &Path) -> Result<()> {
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
            self.text(ENTRY, name, &s)?;
        }
        self.number(ENTRY, w!("NoModify"), 1)?;
        self.number(ENTRY, w!("NoRepair"), 1)?;
        self.version(exe, update::VERSION)?;
        self.text(BY_NAME, PCWSTR::null(), &p)?;
        self.add_to_start(exe)
    }

    fn version(self, exe: &Path, v: &str) -> Result<()> {
        self.text(ENTRY, w!("DisplayVersion"), v)?;
        self.number(ENTRY, w!("EstimatedSize"), fs::metadata(exe).map_or(0, |m| (m.len() >> 10) as u32))
    }

    fn unregister(self) {
        if let Ok(l) = self.in_start() {
            let _ = fs::remove_file(l);
        }
        unsafe {
            let _ = RegDeleteTreeW(self.root(), ENTRY);
            let _ = RegDeleteTreeW(self.root(), BY_NAME);
        }
    }
}

fn known(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None)?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(PathBuf::from(s))
    }
}

/// Where it goes unless the user wants it elsewhere.
pub fn usual() -> PathBuf {
    known(&FOLDERID_ProgramFiles).unwrap_or(r"C:\Program Files".into()).join("FlowIsland")
}

fn installed() -> Option<(Kind, PathBuf)> {
    [Kind::Shared, Kind::Own].into_iter().find_map(|k| Some((k, k.program()?)))
}

pub fn program() -> Option<PathBuf> {
    Some(installed()?.1)
}

pub fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn kind_here() -> Option<Kind> {
    let me = std::env::current_exe().ok()?;
    [Kind::Shared, Kind::Own].into_iter().find(|k| k.program().is_some_and(|p| same(&p, &me)))
}

/// The folder of the installed program, if this copy is that one.
pub fn here() -> Option<PathBuf> {
    kind_here().and(std::env::current_exe().ok()?.parent().map(Path::to_path_buf))
}

/// Whether new versions are put in place by Windows, as this folder is closed to us.
pub fn closed() -> bool {
    kind_here() == Some(Kind::Shared)
}

/// The folder this copy is in, if it may stay there: not one that gets tidied up, such as
/// Downloads, nor one that a zip file was only opened in, nor one that we can't write to.
pub fn may_stay() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if Kind::Shared.program().is_some() || same(&dir, &usual()) {
        return None;
    }
    // Asked for by what they are, as people move them, often into OneDrive.
    let passing = [FOLDERID_Downloads, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_PublicDownloads, FOLDERID_PublicDesktop, FOLDERID_PublicDocuments, FOLDERID_PublicPictures];
    let those: Vec<String> = passing.iter().filter_map(|f| known(f).ok()).chain([std::env::temp_dir()]).flat_map(|p| [p.canonicalize().ok(), Some(p)]).flatten().map(|p| p.to_string_lossy().into_owned()).collect();
    let real = dir.canonicalize().unwrap_or(dir.clone());
    if within(&real.to_string_lossy(), &those) || within(&dir.to_string_lossy(), &those) {
        return None;
    }
    let try_it = dir.join("FlowIsland.part");
    fs::write(&try_it, b"").ok()?;
    let _ = fs::remove_file(try_it);
    Some(dir)
}

/// Tells Windows which app this is, so that its windows and its entry in Start belong together.
pub fn name_itself() {
    unsafe { let _ = SetCurrentProcessExplicitAppUserModelID(ID); }
}

pub enum Trouble {
    /// The user said no to Windows' question.
    Refused,
    Other(String),
}

impl<E: std::fmt::Display> From<E> for Trouble {
    fn from(e: E) -> Self {
        Self::Other(e.to_string())
    }
}

fn admin() -> bool {
    unsafe { IsUserAnAdmin() }.as_bool()
}

/// Runs this program once more as administrator and waits for it. Windows asks the user first.
fn as_admin(words: &str) -> std::result::Result<(), Trouble> {
    let (me, words) = (HSTRING::from(std::env::current_exe()?.as_path()), HSTRING::from(words));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: if admin() { w!("open") } else { w!("runas") },
        lpFile: PCWSTR(me.as_ptr()),
        lpParameters: PCWSTR(words.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Err(e) = ShellExecuteExW(&mut i) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() { Trouble::Refused } else { e.into() });
        }
        WaitForSingleObject(i.hProcess, INFINITE);
        let mut code = 1;
        let _ = GetExitCodeProcess(i.hProcess, &mut code);
        let _ = CloseHandle(i.hProcess);
        if code == 0 { Ok(()) } else { Err(Trouble::Other(format!("the part with permission ended with {code}"))) }
    }
}

/// Installs to Program Files. The caller then starts that copy.
pub fn to_program_files() -> std::result::Result<(), Trouble> {
    as_admin(PUT)?;
    let exe = Kind::Shared.program().ok_or("it is not there")?;
    // It may have had a folder of its own before.
    Kind::Own.unregister();
    shell::start_with_windows(&exe);
    Ok(())
}

/// Installs it where it is.
pub fn stay() -> std::result::Result<(), Trouble> {
    may_stay().ok_or("not in this folder")?;
    let exe = std::env::current_exe()?;
    Kind::Own.register(&exe).inspect_err(|_| Kind::Own.unregister())?;
    shell::start_with_windows(&exe);
    Ok(())
}

/// The part as administrator: nothing in here is about one user.
fn put() -> io::Result<()> {
    let (me, dir) = (std::env::current_exe()?, usual());
    let exe = dir.join("FlowIsland.exe");
    let had = exe.exists();
    if !same(&me, &exe) {
        fs::create_dir_all(&dir)?;
        let (new, old) = (dir.join("FlowIsland.part"), exe.with_extension("old.exe"));
        // Written anew and not moved, so that it gets this folder's rights.
        fs::write(&new, fs::read(&me)?)?;
        if had {
            let _ = fs::remove_file(&old);
            fs::rename(&exe, &old)?; // It may be running.
        }
        fs::rename(&new, &exe)?;
    }
    if let Err(e) = Kind::Shared.register(&exe) {
        if !had {
            clear(&exe, 1);
            Kind::Shared.unregister();
        }
        return Err(io::Error::other(e.to_string()));
    }
    // Without them it works as well, but says that a version is out instead of installing it.
    if let Err(e) = tasks::UPDATE.add(&exe).and_then(|_| tasks::UNDO.add(&exe.with_extension("old.exe"))) {
        super::log(&format!("install: no silent updates: {e}"));
    }
    Ok(())
}

/// Everything about installing that is asked for on the command line. Returns the exit code.
pub fn asked(args: &[String]) -> Option<i32> {
    let has = |a: &str| args.iter().any(|x| x == a);
    let r = match () {
        _ if has(PUT) => put().map_err(Trouble::from),
        _ if has(TAKE) => return Some(take(args)),
        _ if has(REMOVE) => return Some(remove(args)),
        // For scripts: no questions of ours, and nothing is started.
        _ if has(INSTALL) => if has(STAY) { stay() } else { to_program_files() },
        _ => return None,
    };
    if let Err(Trouble::Other(e)) = &r {
        super::log(&format!("install: {e}"));
    }
    Some(r.is_err() as i32)
}

/// After an update, so that Windows' list shows the right version.
pub fn refresh() {
    if Kind::Own.read(w!("DisplayVersion")).is_some_and(|v| v != update::VERSION) && kind_here() == Some(Kind::Own) {
        if let Some(Err(e)) = Kind::Own.program().map(|p| Kind::Own.version(&p, update::VERSION)) {
            super::log(&format!("install: {e}"));
        }
    }
}

/// The two jobs Windows runs for the copy in Program Files. Returns the exit code.
pub fn job(args: &[String]) -> Option<i32> {
    // Exactly one word, and only for whoever may change that folder anyway.
    let [_, word] = args else { return None };
    if word != tasks::UPDATE.word && word != tasks::UNDO.word {
        return None;
    }
    let exe = Kind::Shared.program()?;
    if !admin() || !same(std::env::current_exe().ok()?.parent()?, exe.parent()?) {
        return Some(1);
    }
    let said = if word == tasks::UPDATE.word {
        // Only an administrator can write here. For tests.
        update::for_all(&exe, Kind::Shared.read(w!("UpdateFrom")))
    } else {
        update::undo(&exe).map(|_| update::VERSION.to_string()).map_err(|e| e.to_string())
    };
    if let Ok(v) = &said {
        let _ = Kind::Shared.version(&exe, v);
    }
    let _ = Kind::Shared.text(ENTRY, w!("LastUpdate"), said.as_ref().map_or_else(|e| e.as_str(), |v| v.as_str()));
    Some(said.is_err() as i32)
}

/// What the job for updates last said.
pub fn last_update() -> String {
    Kind::Shared.read(w!("LastUpdate")).unwrap_or("nothing".into())
}

/// Opens the same question as Windows' list of apps does.
pub fn ask_to_remove() {
    if let Some(p) = program() {
        let _ = std::process::Command::new(p).arg(REMOVE).spawn();
    }
}

/// Deletes the program and what updates leave beside it. Returns what is left after `secs`.
fn clear(exe: &Path, secs: u64) -> Vec<PathBuf> {
    let mut left = vec![];
    // Just closed, it may be held a moment longer.
    let end = Instant::now() + Duration::from_secs(secs);
    for f in [exe.to_path_buf(), exe.with_extension("old.exe"), exe.with_extension("new.exe"), exe.with_file_name("FlowIsland.part")] {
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

/// Goes on as a copy in `dir`, as a program can't delete itself while it runs.
fn elsewhere(dir: PathBuf, args: &[String]) -> io::Result<()> {
    // Made new, so that nobody can have put something there before.
    let copy = dir.join(format!("FlowIsland-{}-{}.exe", std::process::id(), super::unix()));
    let b = fs::read(std::env::current_exe()?)?;
    io::Write::write_all(&mut fs::File::create_new(&copy)?, &b)?;
    std::process::Command::new(&copy).args(&args[1..]).spawn()?;
    unsafe { let _ = MoveFileExW(&HSTRING::from(copy.as_path()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT); }
    Ok(()) // Waiting would keep this file in use.
}

fn not_deleted(left: &[PathBuf], quietly: bool) -> i32 {
    if !left.is_empty() && !quietly {
        say(&format!("This could not be deleted:\n{}", left.iter().map(|l| l.to_string_lossy()).collect::<Vec<_>>().join("\n")), MB_ICONWARNING);
    }
    !left.is_empty() as i32
}

/// The part of removing it that needs an administrator.
fn take(args: &[String]) -> i32 {
    let Some(exe) = Kind::Shared.program() else { return 1 };
    if kind_here() == Some(Kind::Shared) {
        let mut b = [0u16; 260];
        let n = unsafe { GetWindowsDirectoryW(Some(&mut b)) } as usize;
        // Not the user's own folder for such things: others could change a file there.
        let dir = PathBuf::from(String::from_utf16_lossy(&b[..n.min(b.len())])).join("Temp");
        return elsewhere(dir, args).inspect_err(|e| super::log(&format!("remove: {e}"))).is_err() as i32;
    }
    tasks::UPDATE.delete();
    tasks::UNDO.delete();
    let left = clear(&exe, 30);
    if left.is_empty() {
        Kind::Shared.unregister();
    }
    not_deleted(&left, args.iter().any(|a| a == QUIET))
}

/// What `--uninstall` does. Returns the exit code.
fn remove(args: &[String]) -> i32 {
    let quietly = args.iter().any(|a| a == QUIET);
    let Some((kind, exe)) = installed() else { return 1 };
    if kind == Kind::Own && kind_here() == Some(kind) {
        return elsewhere(std::env::temp_dir(), args).inspect_err(|e| super::log(&format!("remove: {e}"))).is_err() as i32;
    }
    if !quietly && say("Remove FlowIsland from this PC?", MB_YESNO | MB_ICONQUESTION) != IDYES {
        return 0;
    }
    let data = !quietly && say("Also delete your settings, themes and battery history?\n\nChoose No if you may come back.", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES;
    if kind == Kind::Shared {
        // It waits for the program to close. Asked for first, so that a no changes nothing.
        match as_admin(&if quietly { format!("{TAKE} {QUIET}") } else { TAKE.into() }) {
            Ok(()) => {}
            Err(Trouble::Refused) => return 1,
            Err(Trouble::Other(e)) => {
                super::log(&format!("remove: {e}"));
                return 1;
            }
        }
    }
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
    if shell::startup_target().is_some_and(|t| t.eq_ignore_ascii_case(&exe.to_string_lossy())) {
        shell::set_startup(false);
    }
    let left = if kind == Kind::Own { clear(&exe, 10) } else { vec![] };
    if kind == Kind::Own && left.is_empty() {
        kind.unregister();
    }
    if data {
        let _ = fs::remove_dir_all(shell::data_dir());
    }
    not_deleted(&left, quietly)
}

/// For the report.
pub fn probe() -> String {
    let how = match kind_here() {
        Some(Kind::Shared) => "installed in Program Files",
        Some(Kind::Own) => "installed in a folder of the user's own",
        None if program().is_some() => "on its own, beside an installed one",
        None => "on its own",
    };
    let jobs = if closed() { format!(", silent updates {}, last {}", if tasks::UPDATE.there() { "set up" } else { "not set up" }, last_update()) } else { String::new() };
    format!("{how}{jobs}{}", if admin() { ", running as administrator, so files can't be dropped on it" } else { "" })
}
