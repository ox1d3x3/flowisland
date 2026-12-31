//! Finds wireless devices and their batteries, on a thread of its own.
use super::pnp::{guid, ids, node, property, text};
use super::{hid, Msg, Ui};
use crate::core::battery::{self, Reading, Slot, DIRECT, LOGITECH, RAZER, SONY};
use crate::core::device::{class_from_cod, class_from_name, Class, Device, Link};
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Wdk::Devices::Bluetooth::DEVPKEY_Bluetooth_ClassOfDevice;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPKEY_NAME};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::UI::Input::XboxController::*;

const fn key(fmtid: u128, pid: u32) -> DEVPROPKEY {
    DEVPROPKEY { fmtid: GUID::from_u128(fmtid), pid }
}
// Used by Windows' own Bluetooth settings page.
const BATTERY: DEVPROPKEY = key(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5, 2);
const CONNECTED: DEVPROPKEY = key(0x83da6326_97a6_4088_9453_a1923f573b29, 15);

const BLUETOOTH: &str = "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}";
const SYSTEM: &str = "{4d36e97d-e325-11ce-bfc1-08002be10318}";
const KEYBOARDS: &str = "{4d36e96b-e325-11ce-bfc1-08002be10318}";
const MICE: &str = "{4d36e96f-e325-11ce-bfc1-08002be10318}";

/// Asking Windows is cheap; asking a receiver uses the radio, so that is rarer.
const LOOK: Duration = Duration::from_secs(15);
const READ: Duration = Duration::from_secs(60);
/// Empty Logitech slots are tried again this often.
const RESCAN: Duration = Duration::from_secs(300);

pub enum Cmd {
    /// Something was plugged in, removed, connected or disconnected.
    Changed,
    Enable(bool),
}

pub fn start(ui: Ui, enabled: bool) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut w = Watch::default();
        let mut on = enabled;
        let mut changed = true;
        loop {
            if on && !ui.send(Msg::Devices(w.look(std::mem::take(&mut changed)))) {
                return;
            }
            let first = if on { rx.recv_timeout(LOOK) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let mut next = match first {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // One device arriving causes a burst of messages. Wait until it is over, but not for ever.
            let limit = Instant::now() + Duration::from_secs(4);
            while let Some(c) = next {
                match c {
                    Cmd::Changed => changed = true,
                    Cmd::Enable(e) => (on, changed) = (e, true),
                }
                next = if Instant::now() < limit { rx.recv_timeout(Duration::from_millis(600)).ok() } else { None };
            }
        }
    });
    tx
}

/// Everything found, in words, for bug reports. Leaves out addresses and serial numbers.
pub fn report() -> String {
    let mut w = Watch::default();
    let list = w.look(true);
    let mut s = String::from("Receivers and cables (vendor:product page:usage interface)\n");
    for e in &w.entries {
        s += &format!("  {:04x}:{:04x} {:04x}:{:04x} {:?}{}\n", e.vid, e.pid, e.page, e.usage, e.interface, if e.bluetooth { " bluetooth" } else { "" });
    }
    s += "Devices\n";
    for d in list {
        s += &format!("  {} ({:?}): {:?}, level {:?}, charging {}\n", d.name, d.class, d.link, d.battery, d.charging);
    }
    s
}

struct Found {
    d: Device,
    container: Option<GUID>,
}

#[derive(Default)]
struct Watch {
    entries: Vec<hid::Entry>,
    /// Receivers' devices from the last reading.
    usb: Vec<Found>,
    read_at: Option<Instant>,
    slots: HashMap<String, (Vec<Slot>, Instant)>,
}

impl Watch {
    fn look(&mut self, changed: bool) -> Vec<Device> {
        if changed {
            self.entries = hid::list(&[LOGITECH, RAZER, SONY, 0x1038, 0x03f0, 0x0951, 0x1b1c]);
            let paths = &self.entries;
            self.slots.retain(|p, _| paths.iter().any(|e| e.path == *p));
        }
        if changed || self.read_at.is_none_or(|t| t.elapsed() >= READ) {
            self.read_at = Some(Instant::now());
            self.usb = self.read(changed);
        }
        let mut all = bluetooth();
        for u in &self.usb {
            // A controller on Bluetooth is listed by Windows too, but without its level.
            match all.iter_mut().find(|b| u.container.is_some() && b.container == u.container) {
                Some(b) => {
                    b.d.class = u.d.class;
                    if u.d.battery.is_some() {
                        (b.d.battery, b.d.charging) = (u.d.battery, u.d.charging);
                    }
                }
                None => all.push(Found { d: u.d.clone(), container: u.container }),
            }
        }
        let mut all: Vec<Device> = all.into_iter().map(|f| f.d).collect();
        // The same controller must not appear twice when it is connected over Bluetooth.
        if !all.iter().any(|d| d.link == Link::On && d.name.contains("Xbox")) {
            all.extend(xbox());
        }
        all
    }

    fn read(&mut self, changed: bool) -> Vec<Found> {
        let mut out: Vec<Found> = Vec::new();
        let mut add = |container, id: String, name: &str, class, r: Reading, old: &[Found]| {
            let known = old.iter().find(|f| f.d.id == id);
            let (battery, charging, link) = match r {
                Reading::Level { percent, charging } => (Some(percent), charging, Link::On),
                Reading::Off => (None, false, Link::Off),
                // Silence from something never heard means nothing is there.
                Reading::Silent => match known {
                    Some(f) if f.d.link != Link::Off => (f.d.battery, false, Link::Asleep),
                    _ => (None, false, Link::Off),
                },
            };
            let d = Device { id, name: name.into(), class, battery, charging, link };
            // A mouse on its cable and its idle receiver share a name: keep the one that answers.
            match out.iter_mut().find(|f| f.d.id == d.id) {
                Some(f) if f.d.link != Link::On => *f = Found { d, container },
                Some(_) => {}
                None => out.push(Found { d, container }),
            }
        };
        let old = std::mem::take(&mut self.usb);
        let mut seen: Vec<(u16, u16)> = Vec::new();
        for e in &self.entries {
            if e.vid == LOGITECH && (e.page, e.usage) == (0xff00, 2) || (e.page, e.usage) == (0xff43, 0x0202) && e.vid == LOGITECH && battery::model(e.vid, e.pid).is_none() {
                if e.bluetooth {
                    continue; // Windows reads these itself.
                }
                let Some(mut p) = hid::connect(e, false) else { continue };
                let (slots, at) = self.slots.entry(e.path.clone()).or_insert_with(|| (vec![], Instant::now() - RESCAN));
                if changed || at.elapsed() >= RESCAN {
                    *at = Instant::now();
                    for n in [DIRECT, 1, 2, 3, 4, 5, 6] {
                        if !slots.iter().any(|s| s.device == n) {
                            slots.extend(battery::find_slot(&mut p, n));
                        }
                        if n == DIRECT && slots.iter().any(|s| s.device == n) {
                            break; // On its cable: there is no receiver to look behind.
                        }
                    }
                }
                for s in slots.iter() {
                    add(None, format!("logi:{}:{}", s.device, s.name), &s.name, s.class, battery::read_slot(&mut p, s), &old);
                }
                continue;
            }
            if seen.contains(&(e.vid, e.pid)) {
                continue;
            }
            if let Some(m) = battery::model(e.vid, e.pid) {
                if !m.place.fits(e.page, e.usage, e.interface) {
                    continue;
                }
                let r = hid::connect(e, false).map_or(Reading::Silent, |mut p| battery::read_model(&mut p, m, e.pid));
                if r != Reading::Silent {
                    seen.push((e.vid, e.pid)); // This collection answered, so the others need not be asked.
                }
                add(None, format!("usb:{}", m.name), m.name, m.class, r, &old);
            } else if let Some(m) = (e.vid == RAZER).then(|| battery::razer(e.pid)).flatten() {
                let r = hid::connect(e, false).map_or(Reading::Silent, |mut p| battery::read_razer(&mut p, m.1));
                if r != Reading::Silent {
                    seen.push((e.vid, e.pid));
                }
                add(None, format!("usb:{}", m.2), m.2, m.3, r, &old);
            } else if let Some(name) = (e.vid == SONY && (e.page, e.usage) == (1, 5)).then(|| battery::sony(e.pid)).flatten() {
                let r = hid::connect(e, true).map_or(Reading::Silent, |mut p| battery::read_sony(&mut p, e.pid, e.bluetooth));
                add(e.container.filter(|_| e.bluetooth), format!("usb:{name}"), name, Class::Controller, r, &old);
            }
        }
        out
    }
}

/// Address inside an id such as `BTHENUM\DEV_001122AABBCC\7&...`.
fn address(id: &str) -> Option<&str> {
    let rest = id.strip_prefix("BTHENUM\\DEV_").or_else(|| id.strip_prefix("BTHLE\\DEV_"))?;
    rest.get(..12)
}

/// Paired Bluetooth devices, with the level Windows itself keeps for them.
fn bluetooth() -> Vec<Found> {
    let mut out: Vec<(String, Found)> = Vec::new();
    let mut parts: HashMap<[u8; 16], u8> = HashMap::new();
    for (class, bit) in [(KEYBOARDS, 1), (MICE, 2)] {
        for n in ids(class).iter().filter_map(|i| node(i)) {
            if let Some(Ok(c)) = property(n, &DEVPKEY_Device_ContainerId).map(<[u8; 16]>::try_from) {
                *parts.entry(c).or_default() |= bit;
            }
        }
    }
    for id in ids(BLUETOOTH) {
        let id = id.to_uppercase();
        let Some(mac) = address(&id) else { continue };
        let Some(n) = node(&id) else { continue };
        let name = property(n, &DEVPKEY_NAME).map(|b| text(&b)).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Bluetooth device".into());
        let battery = property(n, &BATTERY).and_then(|b| b.first().copied()).filter(|b| *b <= 100);
        let on = property(n, &CONNECTED).and_then(|b| b.first().copied()).map_or(battery.is_some(), |b| b != 0);
        let what = property(n, &DEVPKEY_Device_ContainerId).and_then(|b| <[u8; 16]>::try_from(b).ok()).and_then(|c| parts.get(&c));
        let cod = property(n, &DEVPKEY_Bluetooth_ClassOfDevice).and_then(|b| Some(u32::from_le_bytes(b.try_into().ok()?)));
        let class = [cod.map_or(Class::Other, class_from_cod), class_from_name(&name), match what { Some(1) => Class::Keyboard, Some(2) => Class::Mouse, _ => Class::Other }]
            .into_iter()
            .find(|c| *c != Class::Other)
            .unwrap_or_default()
            .refine(&name);
        let d = Device { id: format!("bt:{mac}"), name, class, battery, charging: false, link: if on { Link::On } else { Link::Off } };
        let f = Found { d, container: guid(n, &DEVPKEY_Device_ContainerId) };
        // Some devices are paired twice, as classic and low energy.
        match out.iter_mut().find(|o| o.0 == mac) {
            Some((_, o)) => {
                o.d.battery = o.d.battery.or(f.d.battery);
                if f.d.link == Link::On { o.d.link = Link::On }
                if o.d.class == Class::Other { o.d.class = f.d.class }
            }
            None => out.push((mac.to_string(), f)),
        }
    }
    // Classic headsets: Windows keeps the level on their hands-free service instead.
    for id in ids(SYSTEM) {
        let id = id.to_uppercase();
        if !id.starts_with("BTHENUM\\") {
            continue;
        }
        let Some(o) = out.iter_mut().find(|o| o.1.d.battery.is_none() && id.contains(&format!("&{}_C", o.0))) else { continue };
        o.1.d.battery = node(&id).and_then(|n| property(n, &BATTERY)).and_then(|b| b.first().copied()).filter(|b| *b <= 100);
    }
    out.into_iter().map(|o| o.1).collect()
}

/// Controllers on Microsoft's own wireless receiver.
fn xbox() -> Vec<Device> {
    (0..4u32)
        .filter_map(|i| {
            let mut b = XINPUT_BATTERY_INFORMATION::default();
            let r = unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) };
            // Wired controllers have neither kind of battery.
            if r != 0 || !matches!(b.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH) {
                return None;
            }
            // Only four steps are reported.
            let level = [5, 35, 65, 100][(b.BatteryLevel.0 as usize).min(3)];
            Some(Device { id: format!("xbox:{i}"), name: format!("Xbox controller {}", i + 1), class: Class::Controller, battery: Some(level), charging: false, link: Link::On })
        })
        .collect()
}
