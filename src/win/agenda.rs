//! Fetches the calendars that were added, on a thread of its own. Their links open them to anyone,
//! so they are kept encrypted for this user and go nowhere else, not into the settings or a log.
use super::{unix, update::get, Msg, Ui};
use crate::core::agenda::{address, name, read, Event, Known};
use crate::core::files;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL, SYSTEMTIME};
use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, ENUM_DATE_FORMATS_FLAGS, TIME_NOSECONDS};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

pub enum Cmd {
    /// A link or a file the user named.
    Add(String),
    /// By its place in the list.
    Drop(usize),
    /// The page was opened, or the PC woke up.
    Fresh,
}

pub enum News {
    Now(Vec<Event>, Vec<Known>),
    /// It was not added, and why.
    Refused(&'static str),
    Added,
}

const DAY: i64 = 86_400;
const EVERY: Duration = Duration::from_secs(15 * 60);
const SOON: Duration = Duration::from_secs(3 * 60);
/// More than any calendar needs.
const MAX: usize = 16 << 20;
const MOST: usize = 12;

const AWAY: &str = "Can't be reached. FlowIsland will try again";
const GONE: &str = "Nothing is there. The link may have been reset";
const OTHER: &str = "That is not a calendar. The link has to be the one in iCal format";

#[derive(Serialize, Deserialize)]
struct Source {
    at: String,
    name: String,
    #[serde(skip)]
    events: Vec<Event>,
    #[serde(skip)]
    trouble: Option<&'static str>,
}

fn file() -> PathBuf {
    super::shell::data_dir().join("calendars.dat")
}

/// Encrypts for this user of this PC, or back.
fn seal(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock {
            CryptProtectData(&from, w!("FlowIsland calendars"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

fn load() -> Vec<Source> {
    let Ok(b) = std::fs::read(file()) else { return vec![] };
    let found = seal(&b, false).and_then(|b| serde_json::from_slice(&b).ok());
    if found.is_none() {
        super::log("the list of calendars can't be read"); // From another PC or account, perhaps.
    }
    found.unwrap_or_default()
}

fn keep(all: &[Source]) {
    let done = serde_json::to_vec(all).ok().and_then(|b| seal(&b, true)).is_some_and(|b| files::write_bytes(&file(), &b).is_ok());
    if !done {
        super::log("could not save the list of calendars");
    }
}

fn from_time(t: &SYSTEMTIME) -> i64 {
    // The same days as in the core, without leap seconds.
    let (y, m) = if t.wMonth <= 2 { (t.wYear as i64 - 1, t.wMonth as i64 + 9) } else { (t.wYear as i64, t.wMonth as i64 - 3) };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + t.wDay as i64 - 1 - 719_468;
    days * DAY + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
}

fn to_time(s: i64) -> SYSTEMTIME {
    let d = crate::core::agenda::date(s.div_euclid(DAY));
    let r = s.rem_euclid(DAY);
    SYSTEMTIME { wYear: d.year.clamp(1601, 9999) as u16, wMonth: d.month as u16, wDay: d.day as u16, wHour: (r / 3600) as u16, wMinute: (r / 60 % 60) as u16, wSecond: (r % 60) as u16, ..Default::default() }
}

/// What a clock here shows at this time, as seconds since 1970 here.
pub fn wall(unix: i64) -> i64 {
    let mut t = SYSTEMTIME::default();
    let ok = unsafe { SystemTimeToTzSpecificLocalTime(None, &to_time(unix), &mut t) };
    if ok.is_ok() { from_time(&t) } else { unix }
}

/// The real time when a clock here shows this.
pub fn here(shown: i64) -> i64 {
    let first = shown - (wall(shown) - shown);
    first - (wall(first) - shown) // Once more, as the clocks may change in between.
}

/// "10:30", as Windows writes it.
pub fn clock(unix: i64) -> String {
    let (t, mut b) = (to_time(wall(unix)), [0u16; 40]);
    let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&t), None, Some(&mut b)) }.max(1) as usize;
    String::from_utf16_lossy(&b[..n - 1])
}

/// "Tue"
pub fn day(unix: i64, format: PCWSTR) -> String {
    let (t, mut b) = (to_time(wall(unix)), [0u16; 80]);
    let n = unsafe { GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&t), format, Some(&mut b), None) }.max(1) as usize;
    String::from_utf16_lossy(&b[..n - 1])
}

fn fetch(at: &str) -> Result<(Vec<Event>, Option<String>), &'static str> {
    let bytes = if at.contains("://") {
        get(at, MAX, &|_| ()).map_err(|e| {
            super::log(&format!("calendar: {e}"));
            AWAY
        })?.ok_or(GONE)?
    } else {
        let size = std::fs::metadata(at).map_err(|_| GONE)?.len();
        if size > MAX as u64 {
            return Err(OTHER);
        }
        std::fs::read(at).map_err(|_| GONE)?
    };
    let text = String::from_utf8_lossy(&bytes);
    let now = unix();
    let events = read(&text, now - 45 * DAY, now + 200 * DAY, &here).ok_or(OTHER)?;
    Ok((events, name(&text)))
}

/// What to call one that doesn't say its name.
fn called(at: &str) -> String {
    match at.split_once("://") {
        Some((_, r)) => r.split(['/', ':']).next().unwrap_or("Calendar").into(),
        None => at.rsplit(['\\', '/']).next().unwrap_or(at).into(),
    }
}

/// `test` is an address to use without keeping it.
pub fn start(ui: Ui, test: Option<String>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let testing = test.is_some();
        let mut all = match test {
            Some(at) => vec![Source { name: called(&at), at, events: vec![], trouble: None }],
            None => load(),
        };
        let mut quick = [2, 5, 10, 20, 40].map(Duration::from_secs).into_iter();
        let mut next = Instant::now();
        let mut got = None::<Instant>;
        loop {
            let left = if all.is_empty() { Duration::from_secs(86_400) } else { next.saturating_duration_since(Instant::now()) };
            match rx.recv_timeout(left) {
                Ok(Cmd::Fresh) => {
                    if got.is_none_or(|g| g.elapsed() > SOON) {
                        next = next.min(Instant::now() + Duration::from_secs(1));
                    }
                    continue;
                }
                Ok(Cmd::Drop(i)) => {
                    if i < all.len() {
                        all.remove(i);
                    }
                    if !testing { keep(&all) }
                }
                Ok(Cmd::Add(s)) => {
                    let answer = match address(&s) {
                        None => Err("That is no link. It begins with https:// or webcal://, or is the place of an .ics file"),
                        Some(at) if all.iter().any(|o| o.at == at) => Err("That calendar is already there"),
                        Some(_) if all.len() >= MOST => Err("There is no room for more calendars"),
                        Some(at) => fetch(&at).map(|(events, name)| all.push(Source { name: name.unwrap_or_else(|| called(&at)), at, events, trouble: None })),
                    };
                    let news = match answer {
                        Ok(()) => {
                            if !testing { keep(&all) }
                            if all.len() == 1 { next = Instant::now() + EVERY }
                            News::Added
                        }
                        Err(e) => News::Refused(e),
                    };
                    if !ui.send(Msg::Agenda(news)) { return }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) if all.is_empty() => continue,
                Err(RecvTimeoutError::Timeout) => {
                    for s in &mut all {
                        // An older answer is better than none.
                        match fetch(&s.at) {
                            Ok((events, name)) => (s.events, s.trouble, s.name) = (events, None, name.unwrap_or_else(|| s.name.clone())),
                            Err(e) => s.trouble = Some(e),
                        }
                    }
                    got = Some(Instant::now());
                    let fine = all.iter().all(|s| s.trouble != Some(AWAY));
                    next = Instant::now() + if fine { EVERY } else { quick.next().unwrap_or(SOON) };
                }
            }
            let now = unix();
            let known = all.iter().map(|s| Known { name: s.name.clone(), state: s.trouble.map_or_else(|| Ok(s.events.iter().filter(|e| e.end > now).count()), Err) }).collect();
            if !ui.send(Msg::Agenda(News::Now(all.iter().flat_map(|s| s.events.clone()).collect(), known))) { return }
        }
    });
    tx
}
