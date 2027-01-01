//! Reads every Windows notification and passes the full list to the island.
use super::{load_image, wait, Msg, Ui};
use crate::core::state::{Image, Raw};
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Foundation::{Size, TypedEventHandler};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

pub enum Cmd {
    Changed,
    Remove(Vec<u32>),
    /// The display went off, or on again.
    Dark(bool),
}

const POLL: Duration = Duration::from_millis(900);
/// With live events working, polling is only a safety net.
/// With nobody to see them. They still make their sound soon enough.
const POLL_DARK: Duration = Duration::from_secs(4);
const POLL_WITH_EVENTS: Duration = Duration::from_secs(15);

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let events = tx.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut pause = 1;
        let listener = loop {
            match UserNotificationListener::Current() {
                Ok(l) => break l,
                Err(e) => {
                    super::shell::log(&format!("notification listener unavailable: {e}"));
                    ui.send(Msg::Access(false));
                    std::thread::sleep(Duration::from_secs(pause));
                    pause = (pause * 2).min(30);
                }
            }
        };
        let _ = wait(listener.RequestAccessAsync());
        let live = listener
            .NotificationChanged(&TypedEventHandler::new(move |_, _| {
                let _ = events.send(Cmd::Changed);
                Ok(())
            }))
            .is_ok();
        super::shell::log(if live { "notifications: live events" } else { "notifications: checking every second" });
        let mut w = Worker { listener, known: HashMap::new(), icons: HashMap::new(), last: None, access: None, ui, failed: false };
        let mut dark = false;
        loop {
            let work = super::watch::work("notifications");
            if !w.refresh() {
                return;
            }
            drop(work);
            let until = Instant::now() + if live && w.access == Some(true) { POLL_WITH_EVENTS } else if dark { POLL_DARK } else { POLL };
            loop {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(Cmd::Changed) => {
                        // Let a burst finish arriving.
                        std::thread::sleep(Duration::from_millis(40));
                        break;
                    }
                    Ok(Cmd::Dark(d)) => {
                        dark = d;
                        break;
                    }
                    Ok(Cmd::Remove(ids)) => {
                        for id in ids {
                            let _ = w.listener.RemoveNotification(id);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    });
    tx
}

struct Worker {
    listener: UserNotificationListener,
    /// Already parsed, by id and creation time.
    known: HashMap<(u32, i64), Raw>,
    icons: HashMap<String, Option<Arc<Image>>>,
    last: Option<Vec<(u32, i64)>>,
    access: Option<bool>,
    ui: Ui,
    failed: bool,
}

impl Worker {
    fn refresh(&mut self) -> bool {
        let ok = self.listener.GetAccessStatus().is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if self.access != Some(ok) {
            self.access = Some(ok);
            if !self.ui.send(Msg::Access(ok)) {
                return false;
            }
        }
        if !ok {
            return true;
        }
        let list = match wait(self.listener.GetNotificationsAsync(NotificationKinds::Toast)) {
            Ok(l) => l,
            Err(e) => {
                // Keep what is shown; try again on the next round.
                if !std::mem::replace(&mut self.failed, true) {
                    super::shell::log(&format!("reading notifications failed: {e}"));
                }
                return true;
            }
        };
        self.failed = false;
        let mut keys = Vec::new();
        let mut out = Vec::new();
        for n in &list {
            let Ok(id) = n.Id() else { continue };
            let ticks = n.CreationTime().map_or(0, |t| t.universal_time);
            let raw = match self.known.get(&(id, ticks)) {
                Some(r) => r.clone(),
                None => self.parse(&n, id, ticks),
            };
            keys.push((id, ticks));
            out.push(raw);
        }
        keys.sort_unstable();
        if self.last.as_ref() == Some(&keys) {
            return true;
        }
        self.known = out.iter().map(|r| ((r.id, 0), r.clone())).collect::<HashMap<_, _>>();
        // Re-key with exact creation times so an updated toast is read again.
        let by_id: HashMap<u32, i64> = keys.iter().copied().collect();
        self.known = std::mem::take(&mut self.known).into_iter().map(|((id, _), r)| ((id, by_id[&id]), r)).collect();
        self.last = Some(keys);
        self.ui.send(Msg::Notices(out))
    }

    /// Some apps leave out parts of this, so every field is optional.
    fn parse(&mut self, n: &UserNotification, id: u32, ticks: i64) -> Raw {
        let time = if ticks > 0 { ticks / 10_000_000 - 11_644_473_600 } else { super::unix() };
        let mut raw = Raw { id, time, ..Default::default() };
        if let Ok(info) = n.AppInfo() {
            raw.app_id = info.AppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
            if let Ok(d) = info.DisplayInfo() {
                raw.app = d.DisplayName().map(|s| s.to_string_lossy()).unwrap_or_default();
                raw.icon = self
                    .icons
                    .entry(raw.app_id.clone())
                    .or_insert_with(|| d.GetLogo(Size { Width: 200.0, Height: 200.0 }).and_then(|l| load_image(&l.cast()?, 200)).ok())
                    .clone();
            }
        }
        if raw.app.is_empty() {
            raw.app = short_name(&raw.app_id);
        }
        let mut t = texts(n).unwrap_or_default().into_iter().filter(|s| !s.trim().is_empty());
        raw.title = t.next().unwrap_or_default();
        raw.body = t.collect::<Vec<_>>().join(" ");
        raw
    }
}

fn short_name(id: &str) -> String {
    let s = id.split('!').next().unwrap_or(id).split('_').next().unwrap_or(id);
    s.rsplit(['.', '\\']).find(|p| p.len() > 2 && *p != "exe").unwrap_or(s).to_string()
}

fn texts(n: &UserNotification) -> Result<Vec<String>> {
    let v = n.Notification()?.Visual()?;
    let b = match v.GetBinding(&KnownNotificationBindings::ToastGeneric()?) {
        Ok(b) => b,
        Err(_) => v.Bindings()?.GetAt(0)?,
    };
    Ok((&b.GetTextElements()?).into_iter().filter_map(|t| t.Text().ok()).map(|s| s.to_string_lossy()).collect())
}
