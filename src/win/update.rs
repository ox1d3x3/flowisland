//! Finds, checks and installs new versions from GitHub.
//!
//! The new program is saved beside this one, compared with its published
//! checksum and started once with `--check`. Only then does it change places
//! with this one, which Windows allows while a program runs. If the new version
//! stops with an error right after starting, the previous one comes back.
use super::{install, tasks, Msg, Ui};
use crate::core::progress::{End, Job, Source};
use crate::core::update::{hex, newer, safe, Manifest, UpdateNews, MAX_SIZE, RELEASES};
use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, Error, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub enum Cmd {
    Auto(bool),
    CheckNow,
}

type Res<T> = std::result::Result<T, String>;

/// `from` replaces the GitHub address in tests, and then the first look comes at once.
pub fn start(ui: Ui, auto: bool, failed: String, from: Option<String>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut auto = auto;
        let mut told = String::new();
        let mut early = true;
        let mut wait = Duration::from_secs(if from.is_some() { 1 } else { 130 }); // By then a new version is trusted.
        let base = from.unwrap_or_else(|| RELEASES.into());
        loop {
            let asked = match rx.recv_timeout(wait) {
                Ok(Cmd::Auto(on)) => {
                    auto = on;
                    wait = Duration::from_secs(5);
                    continue;
                }
                Ok(Cmd::CheckNow) => true,
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if let Some(exe) = std::env::current_exe().ok().filter(|_| super::guard::trusted(super::now())) {
                let _ = std::fs::remove_file(beside(&exe, "old"));
            }
            wait = Duration::from_secs(6 * 3600);
            if !auto && !asked {
                continue;
            }
            let news = match look(&base, &failed, &ui) {
                Ok(n) => n,
                Err(e) => {
                    super::log(&format!("update: {e}"));
                    // Often the network is only just coming up. After that, once an hour is enough.
                    wait = Duration::from_secs(if std::mem::replace(&mut early, false) { 300 } else { 3600 });
                    UpdateNews::Failed
                }
            };
            let ready = matches!(news, UpdateNews::Ready(_));
            // Say that a version is out once, not every six hours.
            let fresh = matches!(&news, UpdateNews::Out(v) if *v != told);
            if let UpdateNews::Out(v) = &news {
                told = v.clone();
            }
            if (asked || ready || fresh) && !ui.send(Msg::Update { news, asked }) {
                return;
            }
        }
    });
    tx
}

fn beside(exe: &Path, tag: &str) -> PathBuf {
    exe.with_extension(format!("{tag}.exe"))
}

fn look(base: &str, failed: &str, ui: &Ui) -> Res<UpdateNews> {
    let Some(json) = get(&format!("{base}latest/download/update.json"), 64 << 10, &|_| ())? else {
        return Ok(UpdateNews::UpToDate); // Nothing published yet.
    };
    let Some(m) = newer(&json, VERSION, failed)? else { return Ok(UpdateNews::UpToDate) };
    if install::closed() {
        return by_windows(m, ui);
    }
    let sum = m.sha256.to_ascii_lowercase();
    let new = beside(&std::env::current_exe().map_err(|e| e.to_string())?, "new");
    // Kept from an earlier look.
    if !std::fs::read(&new).is_ok_and(|b| sha256(&b) == sum) {
        if let Err(e) = std::fs::write(&new, b"") {
            super::log(&format!("update: can't write to the program's folder: {e}"));
            return Ok(UpdateNews::Out(m.version));
        }
        let tell = |part: Option<f32>, failed: bool| {
            let id = "FlowIsland".to_string();
            let job = part.map(|p| Job { id: id.clone(), name: format!("FlowIsland {}", m.version), source: Source::FlowIsland, part: Some(p), got: None });
            ui.send(Msg::Installs(Source::FlowIsland, job.into_iter().collect(), if failed { vec![(id, End::Failed)] } else { vec![] }));
        };
        let told = Cell::new(Instant::now());
        tell(Some(0.0), false);
        let saved = download(base, &m.version, &sum, &|p| {
            if told.get().elapsed() > Duration::from_millis(150) {
                told.set(Instant::now());
                tell(Some(p), false);
            }
        }).and_then(|b| std::fs::write(&new, b).map_err(|e| e.to_string()));
        tell(None, saved.is_err());
        if let Err(e) = saved {
            let _ = std::fs::remove_file(&new);
            return Err(e);
        }
    }
    if let Err(e) = try_out(&new, &m.version) {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    super::log(&format!("update: {} is ready", m.version));
    Ok(UpdateNews::Ready(m.version))
}

/// Lets Windows put the new version in Program Files. This one goes on until it is restarted.
fn by_windows(m: Manifest, ui: &Ui) -> Res<UpdateNews> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let there = || std::fs::read(&exe).is_ok_and(|b| sha256(&b) == m.sha256.to_ascii_lowercase());
    if !there() {
        let job = Job { id: "FlowIsland".into(), name: format!("FlowIsland {}", m.version), source: Source::FlowIsland, part: None, got: None };
        ui.send(Msg::Installs(Source::FlowIsland, vec![job], vec![]));
        let ran = tasks::UPDATE.run(900);
        let ok = there();
        ui.send(Msg::Installs(Source::FlowIsland, vec![], if ok { vec![] } else { vec![("FlowIsland".into(), End::Failed)] }));
        if let Err(e) = ran {
            super::log(&format!("update: Windows can't install it: {e}"));
            return Ok(UpdateNews::Out(m.version));
        }
        if !ok {
            return Err(install::last_update());
        }
    }
    super::log(&format!("update: {} is ready", m.version));
    Ok(UpdateNews::Ready(m.version))
}

/// What Windows runs for the above, with rights to that folder. Returns the version in place.
pub fn for_all(exe: &Path, from: Option<String>) -> Res<String> {
    let base = from.unwrap_or_else(|| RELEASES.into());
    let json = get(&format!("{base}latest/download/update.json"), 64 << 10, &|_| ())?.ok_or("nothing published")?;
    let Some(m) = newer(&json, VERSION, "")? else { return Ok(VERSION.into()) };
    let new = beside(exe, "new");
    let b = download(&base, &m.version, &m.sha256.to_ascii_lowercase(), &|_| ())?;
    std::fs::write(&new, b).map_err(|e| e.to_string())?;
    if let Err(e) = try_out(&new, &m.version).and_then(|_| change(exe).map_err(|e| e.to_string())) {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    Ok(m.version)
}

/// The version before comes back.
pub fn undo(exe: &Path) -> std::io::Result<()> {
    let (old, bad) = (beside(exe, "old"), beside(exe, "new"));
    std::fs::metadata(&old)?;
    rename(exe, &bad)?;
    rename(&old, exe)?;
    let _ = std::fs::remove_file(bad);
    Ok(())
}

fn download(base: &str, version: &str, sum: &str, far: &dyn Fn(f32)) -> Res<Vec<u8>> {
    let b = get(&format!("{base}download/v{version}/FlowIsland.exe"), MAX_SIZE, far)?.ok_or("the program is missing from the release")?;
    if sha256(&b) == sum { Ok(b) } else { Err("the download does not match its checksum".into()) }
}

/// Does it start on this PC, and is it the version it should be?
fn try_out(new: &Path, version: &str) -> Res<()> {
    let mut c = Command::new(new).args(["--check", version]).spawn().map_err(|e| format!("{version} does not start: {e}"))?;
    match exit_within(&mut c, 20) {
        Some(true) => Ok(()),
        Some(false) => Err(format!("{version} did not pass its check")),
        None => {
            let _ = c.kill();
            let _ = c.wait();
            Err(format!("{version} hung during its check"))
        }
    }
}

/// Whether it ended well, or None if it is still running.
fn exit_within(c: &mut Child, secs: u64) -> Option<bool> {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        match c.try_wait() {
            Ok(Some(s)) => return Some(s.success()),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
    None
}

/// Virus scanners may hold a new file for a moment.
fn rename(a: &Path, b: &Path) -> std::io::Result<()> {
    let mut n = 0;
    loop {
        match std::fs::rename(a, b) {
            Err(_) if n < 10 => n += 1,
            r => return r,
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Puts the downloaded program in this one's place. Changes nothing if it can't.
pub fn swap() -> std::io::Result<()> {
    if install::closed() {
        return Ok(()); // It is there already.
    }
    change(&std::env::current_exe()?)
}

fn change(exe: &Path) -> std::io::Result<()> {
    let (old, new) = (beside(exe, "old"), beside(exe, "new"));
    std::fs::metadata(&new)?;
    let _ = std::fs::remove_file(&old);
    rename(exe, &old)?;
    rename(&new, exe).inspect_err(|_| {
        let _ = rename(&old, exe);
    })
}

/// Starts the program now in place. Returns false if it was new, failed at once
/// and the previous version had to come back. `settings` opens them again.
pub fn restart(updated: bool, settings: bool) -> bool {
    let Ok(exe) = std::env::current_exe() else { return true };
    let mut c = Command::new(&exe);
    if updated {
        c.arg("--updated");
    }
    if settings {
        c.arg("--settings");
    }
    let ok = match c.spawn() {
        Ok(mut c) => !updated || exit_within(&mut c, 10) != Some(false),
        Err(e) => {
            super::log(&format!("update: could not start: {e}"));
            false
        }
    };
    if ok || !updated {
        return true;
    }
    let back = if install::closed() { tasks::UNDO.run(30).map_err(|e| e.to_string()) } else { undo(&exe).map_err(|e| e.to_string()) };
    if let Err(e) = back {
        super::log(&format!("update: could not go back: {e}"));
    }
    false
}

fn sha256(b: &[u8]) -> String {
    let mut out = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut out) }.is_ok();
    if ok { hex(&out) } else { String::new() }
}

struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Res<Self> {
        if h.is_null() { Err(Error::from_thread().to_string()) } else { Ok(Self(h)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

/// Whether GitHub can be reached, for the report.
pub fn probe() -> String {
    match get(&format!("{RELEASES}latest/download/update.json"), 64 << 10, &|_| ()) {
        Ok(Some(b)) => format!("reached GitHub, latest is {}", String::from_utf8_lossy(&b).trim()),
        Ok(None) => "reached GitHub, no release found".into(),
        Err(e) => e,
    }
}

/// Fetches an address. None when there is nothing there. Uses the proxy Windows is set to, and
/// if that leads nowhere tries without, since old proxy settings often stay behind.
/// `far` hears how much of it is there, 0 to 1.
pub(super) fn get(url: &str, max: usize, far: &dyn Fn(f32)) -> Res<Option<Vec<u8>>> {
    fetch(url, max, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, far).or_else(|a| {
        fetch(url, max, WINHTTP_ACCESS_TYPE_NO_PROXY, far).map_err(|b| {
            let hint = if b.contains("0x80072EFD") { ". A firewall or security program may be blocking FlowIsland" } else { "" };
            format!("with the Windows proxy settings: {a}; without: {b}{hint}")
        })
    })
}

fn fetch(url: &str, max: usize, access: WINHTTP_ACCESS_TYPE, far: &dyn Fn(f32)) -> Res<Option<Vec<u8>>> {
    if !safe(url) {
        return Err("not a safe address".into());
    }
    let secure = url.starts_with("https://");
    let rest = url.split_once("://").map_or("", |u| u.1);
    let (host, path) = rest.split_once('/').ok_or("not an address")?;
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| "bad port")?),
        None => (host, 443),
    };
    let err = |e: Error| e.to_string();
    unsafe {
        let agent = HSTRING::from(format!("FlowIsland/{VERSION}"));
        let s = Handle::new(WinHttpOpen(&agent, access, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(s.0, 15_000, 15_000, 30_000, 30_000).map_err(err)?;
        let c = Handle::new(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        // Redirects are followed, but never from an encrypted address to an open one.
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(err)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(err)?;
        let (mut status, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut u32 as _), &mut n, std::ptr::null_mut()).map_err(err)?;
        match status {
            200 => {}
            404 => return Ok(None),
            _ => return Err(format!("the server answered {status}")),
        }
        let (mut size, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut size as *mut u32 as _), &mut n, std::ptr::null_mut());
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 << 10];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).map_err(err)?;
            if n == 0 {
                return Ok(Some(out));
            }
            out.extend_from_slice(&buf[..n as usize]);
            if size > 0 {
                far((out.len() as f32 / size as f32).min(1.0));
            }
            if out.len() > max {
                return Err("the answer is too large".into());
            }
        }
    }
}
