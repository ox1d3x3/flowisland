//! Changes the settings kept in a mouse or keyboard while its page is open. The device is only
//! spoken to for that page, and only asked again now and then, since each question uses the radio.
use super::{hid, Msg, Ui};
use crate::core::battery::{find_slot, LOGITECH};
use crate::core::gear::Gear;
use crate::core::headset::{Set, State, Status};
use crate::core::receivers;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

/// A button on the mouse may have changed something.
const AGAIN: Duration = Duration::from_secs(12);
/// Asleep, most likely. It wakes when it is moved.
const RETRY: Duration = Duration::from_secs(2);

pub enum Cmd {
    Open { id: String, name: String, gear: Gear },
    Set(Set),
    Close,
}

/// The way to one device, found when its page opens.
struct Line {
    gear: Gear,
    port: hid::Open,
}

impl Line {
    fn find(name: &str, gear: &Gear) -> Option<(Line, State)> {
        let all = hid::list();
        let mut may: Vec<&hid::Entry> = all.iter().filter(|e| e.vid == gear.vid() && !e.bluetooth).collect();
        match gear {
            Gear::Compx { vid, pid } => {
                may.retain(|e| e.pid == *pid);
                let places: Vec<_> = may.iter().map(|e| (e.page, e.usage)).collect();
                let at = receivers::find(*vid, *pid, &places)?.at;
                may = vec![may[at]];
            }
            Gear::Logitech { .. } => may.retain(|e| logitech(e)),
            Gear::Razer { pid, .. } => may.retain(|e| e.pid == *pid),
            Gear::Asus { pid } | Gear::Pulsar { pid } | Gear::Rapoo { pid } | Gear::Keyboard { pid, .. } => may.retain(|e| e.pid == *pid && gear.listens_at(e.page, e.usage, e.interface)),
        }
        may.into_iter().find_map(|e| {
            let mut port = hid::connect(e, false)?;
            if let Gear::Logitech { device } = gear {
                find_slot(&mut port, *device).filter(|s| s.name == name)?; // Another receiver has other devices.
            }
            let s = gear.read(&mut port)?;
            Some((Line { gear: gear.clone(), port }, s))
        })
    }
}

/// The collections of a Logitech receiver, or of a device on its cable, that take commands.
pub fn logitech(e: &hid::Entry) -> bool {
    e.vid == LOGITECH && [(0xff00, 2), (0xff43, 0x0202)].contains(&(e.page, e.usage))
}

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut open: Option<(String, String, Gear)> = None;
        let mut line: Option<Line> = None;
        let mut wait = AGAIN;
        loop {
            let c = if open.is_some() { rx.recv_timeout(wait) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let mut order = None;
            match c {
                Ok(Cmd::Open { id, name, gear }) => {
                    if open.as_ref().is_none_or(|o| o.0 != id) {
                        line = None;
                    }
                    open = Some((id, name, gear));
                }
                Ok(Cmd::Set(s)) => order = Some(s),
                Ok(Cmd::Close) => (open, line) = (None, None),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let Some((id, name, gear)) = &open else { continue };
            let mut now = None;
            if line.is_none() {
                if let Some((l, s)) = Line::find(name, gear) {
                    (line, now) = (Some(l), Some(s));
                }
            }
            if let Some(l) = &mut line {
                if let Some(s) = order {
                    if !l.gear.set(&mut l.port, s) {
                        super::log(&format!("the device didn't take {s:?}"));
                    }
                    now = None;
                }
                now = now.or_else(|| l.gear.read(&mut l.port));
            }
            wait = if now.is_some() { AGAIN } else { RETRY };
            if now.is_none() {
                line = None;
            }
            if !ui.send(Msg::Headset(id.clone(), now.map_or(Status::Failed, Status::Ready))) {
                return;
            }
        }
    });
    tx
}

/// What can be changed on this one, for the report.
pub fn report(name: &str, gear: &Gear) -> String {
    let Some((mut l, s)) = Line::find(name, gear) else { return "no answer".into() };
    let all: Vec<String> = s.choices.iter().map(|c| format!("{:?} {:?} of {}", c.topic, c.now, c.options.iter().map(|o| o.1.as_ref()).collect::<Vec<_>>().join("/"))).collect();
    format!("{} {}", l.gear.who(&mut l.port), all.join(", "))
}
