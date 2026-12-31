//! Notices apps and parts of Windows being installed or brought up to date. Windows writes in its
//! log when something starts, so nothing is asked for until then.
use super::store::{Store, CANCELED, COMPLETED, ERROR};
use super::{Msg, Ui};
use crate::core::progress::{event, words, Event, Job, Source};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Management::Deployment::PackageManager;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::EventLog::*;
use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ};

const WHAT: PCWSTR = w!("*[System[Provider[@Name='Microsoft-Windows-WindowsUpdateClient'] and (EventID=19 or EventID=20 or EventID=43 or EventID=44)]]");
const OFTEN: Duration = Duration::from_millis(500);
/// How long to go on looking at the Store once nothing is left to see.
const QUIET: Duration = Duration::from_secs(20);
/// Windows doesn't always say how it ended.
const FORGET: Duration = Duration::from_secs(40 * 60);

pub enum Cmd {
    On(bool),
    Logged(Event),
}

pub fn start(ui: Ui, on: bool) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let me = tx.clone();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Kept for as long as the program runs.
        let to = Box::into_raw(Box::new(me));
        if let Err(e) = unsafe { EvtSubscribe(None, None, w!("System"), WHAT, None, Some(to as _), Some(heard), EvtSubscribeToFutureEvents.0 as u32) } {
            super::log(&format!("updates of Windows can't be followed: {e}"));
        }
        let mut w = Watch { ui, on, store: None, told: false, names: HashMap::new(), ours: HashSet::new(), windows: vec![] };
        let mut until = Some(Instant::now() + Duration::from_secs(2)); // Something may be under way already.
        loop {
            let busy = until.is_some() && w.on;
            let wait = if busy { OFTEN } else if w.windows.is_empty() { Duration::from_secs(86_400) } else { Duration::from_secs(10) };
            match rx.recv_timeout(wait) {
                Ok(Cmd::On(on)) => {
                    w.on = on;
                    if !on {
                        w.windows.clear();
                        w.tell(Source::Store, vec![], vec![]);
                        w.tell(Source::Windows, vec![], vec![]);
                    }
                }
                Ok(Cmd::Logged(_)) if !w.on => {}
                Ok(Cmd::Logged(e)) => {
                    let mut failed = vec![];
                    match e {
                        Event::Store => until = Some(Instant::now() + QUIET),
                        Event::Started(j) => {
                            w.windows.retain(|x| x.0.id != j.id);
                            w.windows.push((j, Instant::now()));
                        }
                        Event::Ended(id, well) => {
                            w.windows.retain(|x| x.0.id != id);
                            failed.extend((!well).then_some(id));
                        }
                    }
                    w.tell_windows(failed);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if busy {
                if w.look() {
                    until = Some(Instant::now() + QUIET);
                } else if until.is_some_and(|t| Instant::now() > t) {
                    until = None;
                    w.store = None; // Lets the Store's service go to sleep.
                }
            }
            if !w.windows.is_empty() {
                let n = w.windows.len();
                let waits = restart_needed();
                w.windows.retain(|x| x.1.elapsed() < FORGET && !(waits && x.1.elapsed() > Duration::from_secs(20)));
                if w.windows.len() != n {
                    w.tell_windows(vec![]);
                }
            }
        }
    });
    tx
}

struct Watch {
    ui: Ui,
    on: bool,
    store: Option<Store>,
    told: bool,
    names: HashMap<String, String>,
    /// Those that were seen at work, so that old failures in the list don't count.
    ours: HashSet<String>,
    windows: Vec<(Job, Instant)>,
}

impl Watch {
    fn tell(&self, source: Source, list: Vec<Job>, failed: Vec<String>) {
        self.ui.send(Msg::Installs(source, list, failed));
    }

    fn tell_windows(&self, failed: Vec<String>) {
        self.tell(Source::Windows, self.windows.iter().map(|w| w.0.clone()).collect(), failed);
    }

    /// Looks at what the Store is doing. True while it does something.
    fn look(&mut self) -> bool {
        if self.store.is_none() {
            self.store = Store::open().map_err(|e| if !std::mem::replace(&mut self.told, true) { super::log(&format!("the Store can't be asked: {e}")) }).ok();
        }
        let Some(all) = self.store.as_ref().and_then(|s| s.list().ok()) else { return false };
        let (mut jobs, mut failed) = (vec![], vec![]);
        for i in all {
            match i.state {
                COMPLETED | CANCELED => {}
                ERROR => if self.ours.contains(&i.product) { failed.push(i.product) },
                // Paused, or waiting for Wi-Fi or its turn.
                8 | 10.. => {}
                n => {
                    let name = self.names.entry(i.family.clone()).or_insert_with(|| app_name(&i.family)).clone();
                    jobs.push(Job { id: i.product, name, source: Source::Store, part: Some(if n < 3 { 0.0 } else { (i.percent / 100.0).clamp(0.0, 1.0) as f32 }) });
                }
            }
        }
        let busy = !jobs.is_empty();
        if busy || !self.ours.is_empty() {
            self.ours = jobs.iter().map(|j| j.id.clone()).chain(self.ours.iter().filter(|_| busy).cloned()).collect();
            self.tell(Source::Store, jobs, failed);
        }
        busy
    }
}

/// The name of an app that is there already, or its family in words.
fn app_name(family: &str) -> String {
    PackageManager::new()
        .and_then(|m| m.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family)))
        .ok()
        .and_then(|l| l.into_iter().next())
        .and_then(|p| p.DisplayName().ok())
        .map(|s| s.to_string_lossy())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| words(family))
}

/// Windows has done what it can and waits for a restart.
fn restart_needed() -> bool {
    let mut k = HKEY::default();
    let key = w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired");
    unsafe {
        let there = RegOpenKeyExW(HKEY_LOCAL_MACHINE, key, None, KEY_READ, &mut k) == ERROR_SUCCESS;
        if there {
            let _ = RegCloseKey(k);
        }
        there
    }
}

unsafe extern "system" fn heard(what: EVT_SUBSCRIBE_NOTIFY_ACTION, to: *const c_void, e: EVT_HANDLE) -> u32 {
    if what == EvtSubscribeActionDeliver {
        if let Some(e) = xml(e).and_then(|x| event(&x)) {
            let _ = (*(to as *const Sender<Cmd>)).send(Cmd::Logged(e));
        }
    }
    0
}

unsafe fn xml(e: EVT_HANDLE) -> Option<String> {
    let (mut used, mut n) = (0u32, 0u32);
    let mut b = vec![0u16; 8192];
    EvtRender(None, e, EvtRenderEventXml.0 as u32, (b.len() * 2) as u32, Some(b.as_mut_ptr() as _), &mut used, &mut n).ok()?;
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    Some(String::from_utf16_lossy(&b[..end]))
}
