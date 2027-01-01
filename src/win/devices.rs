//! Finds wireless devices and their batteries, on a thread of its own.
use super::pnp::{all_ids, guid, ids, node, property, text};
use super::airpods::Ears;
use super::{headset, hid, Msg, Ui};
use crate::core::battery::{self, Reading, Slot, DIRECT, LOGITECH, RAZER, SONY};
use crate::core::gear::Gear;
use crate::core::device::{class_from_cod, class_from_name, Class, Device, Link};
use crate::core::headset::{apple, Brand, Powers, SERVICES};
use crate::core::receivers;
use crate::core::table::{Present, Spot, Table};
use std::collections::{HashMap, HashSet};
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
/// Everything built into the PC shares this container.
const THIS_PC: GUID = GUID::from_u128(0x00000000_0000_0000_ffff_ffffffffffff);
const KEYBOARDS: &str = "{4d36e96b-e325-11ce-bfc1-08002be10318}";
const MICE: &str = "{4d36e96f-e325-11ce-bfc1-08002be10318}";

/// Asking Windows is cheap; asking a receiver uses the radio, so that is rarer.
const LOOK: Duration = Duration::from_secs(15);
const READ: Duration = Duration::from_secs(60);
/// Empty Logitech slots are tried again this often.
/// Nobody sees the levels while the display is off. Devices that come and go still tell.
const DARK: Duration = Duration::from_secs(120);
const RESCAN: Duration = Duration::from_secs(300);

pub enum Cmd {
    /// Something was plugged in, removed, connected or disconnected.
    Changed,
    Enable(bool),
    /// The display went off, or on again.
    Dark(bool),
}

pub fn start(ui: Ui, enabled: bool) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut w = Watch::default();
        let mut on = enabled;
        let mut changed = true;
        let mut dark = false;
        loop {
            if on {
                let _w = super::watch::work("devices");
                // Earbuds take a moment to answer, so show what is known first.
                if !ui.send(Msg::Devices(w.look(std::mem::take(&mut changed)))) || (w.ask_buds() && !ui.send(Msg::Devices(w.look(false)))) {
                    return;
                }
            }
            let first = if on { rx.recv_timeout(if dark { DARK } else { LOOK }) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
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
                    Cmd::Dark(d) => dark = d,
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
    w.look(true);
    w.ask_buds();
    let list = w.look(false);
    let mut s = String::from("Receivers and cables (vendor:product page:usage interface)\n");
    let all = groups(&w.entries);
    let known: Vec<_> = present(&all).iter().enumerate().filter(|(n, p)| {
        let places: Vec<_> = p.spots.iter().map(|s| (s.page, s.usage)).collect();
        receivers::find(p.vid, p.pid, &places).is_some() || w.table.as_ref().is_some_and(|t| t.find(*n, "").is_some())
            || Gear::of(p.vid, p.pid).is_some() || [LOGITECH, SONY].contains(&p.vid) || p.vid == RAZER && battery::razer(p.pid).is_some()
    }).map(|(_, p)| (p.vid, p.pid)).collect();
    for e in &w.entries {
        let ours = if known.contains(&(e.vid, e.pid)) { "" } else { " (unknown to FlowIsland)" };
        s += &format!("  {:04x}:{:04x} {:04x}:{:04x} {:?} {:?}{} \"{}\"{ours}\n", e.vid, e.pid, e.page, e.usage, e.interface, e.sizes(), if e.bluetooth { " bluetooth" } else { "" }, e.product);
    }
    s += "Devices\n";
    for d in list {
        s += &format!("  {} ({:?}): {:?}, level {:?}, charging {}\n", d.name, d.class, d.link, d.battery, d.charging);
        if let Some(g) = &d.gear {
            s += &format!("    settings: {}\n", super::gear::report(&d.name, g));
        }
    }
    for b in &w.known.brands {
        s += &format!("  Headset kind {:?}, asked directly: {:?}\n", b.1, w.buds.get(b.0).map(|b| &b.said));
    }
    if !w.known.apple.is_empty() {
        std::thread::sleep(Duration::from_secs(6)); // They announce themselves every few seconds.
        s += &format!("  AirPods or Beats heard: {:?}\n", w.known.apple.values().map(|p| w.ears.levels(*p)).collect::<Vec<_>>());
    }
    s
}

/// The last answer of a headset asked on its own channel.
struct Buds {
    said: Result<Powers, String>,
    next: Instant,
    failed: u32,
}

/// Connected headsets by Bluetooth address, and what they are.
#[derive(Default)]
struct Known {
    brands: HashMap<String, Brand>,
    /// AirPods and Beats, with their product number.
    apple: HashMap<String, u16>,
    /// Those Windows itself has no level for.
    levelless: HashSet<String>,
    names: HashMap<String, String>,
}

struct Found {
    d: Device,
    container: Option<GUID>,
}

#[derive(Default)]
struct Watch {
    entries: Vec<hid::Entry>,
    /// What the table says about each of the `groups`.
    table: Option<Table>,
    /// Receivers' devices from the last reading.
    usb: Vec<Found>,
    read_at: Option<Instant>,
    slots: HashMap<String, (Vec<Slot>, Instant)>,
    /// How often in a row a device that may have settings didn't answer.
    mute: HashMap<String, u8>,
    /// By Bluetooth address, while they are connected.
    buds: HashMap<String, Buds>,
    known: Known,
    ears: Ears,
}

impl Watch {
    fn look(&mut self, changed: bool) -> Vec<Device> {
        if changed {
            self.entries = hid::list();
            self.table = Some(Table::of(&present(&groups(&self.entries))));
            let paths = &self.entries;
            self.slots.retain(|p, _| paths.iter().any(|e| e.path == *p));
        }
        if changed || self.read_at.is_none_or(|t| t.elapsed() >= if self.usb.iter().any(|f| f.d.battery.is_none()) { LOOK } else { READ }) {
            self.read_at = Some(Instant::now());
            self.usb = self.read(changed);
        }
        let (mut all, known) = windows_knows();
        self.known = known;
        self.buds.retain(|mac, _| self.known.brands.contains_key(mac));
        self.ears.listen(!self.known.apple.is_empty());
        for f in &mut all {
            let Some(mac) = f.d.id.strip_prefix("bt:") else { continue };
            f.d.brand = self.known.brands.get(mac).copied().filter(|b| b.controls());
            let heard = self.known.apple.get(mac).and_then(|p| self.ears.levels(*p));
            let said = self.buds.get(mac).and_then(|b| b.said.clone().ok());
            if let Some(p) = heard.or(said) {
                if let Some(w) = p.worn() {
                    (f.d.battery, f.d.charging, f.d.parts) = (Some(w.level), w.charging, p);
                }
            }
        }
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

    /// Asks connected headsets for their level when it is time. True if there is something new.
    fn ask_buds(&mut self) -> bool {
        let mut new = false;
        for (mac, brand) in &self.known.brands {
            let old = self.buds.get(mac);
            let Some(address) = headset::address(&format!("bt:{mac}")) else { continue };
            // The others only when Windows doesn't know: asking takes the channel from the phone's app for a moment.
            let needed = *brand == Brand::Nothing || self.known.levelless.contains(mac);
            if !needed || headset::held(address) || old.is_some_and(|b| Instant::now() < b.next) {
                continue;
            }
            let said = headset::read(address, self.known.names.get(mac).map_or("", |n| n), *brand);
            // A failure is not repeated as often, and less so each time.
            let failed = if said.is_ok() { 0 } else { old.map_or(0, |o| o.failed) + 1 };
            let wait = [120, 60, 300, 900][failed.min(3) as usize];
            if let Err(e) = &said {
                if failed == 1 {
                    super::log(&format!("{brand:?} headset: {e}"));
                }
            }
            new |= said.is_ok() && old.is_none_or(|o| o.said != said);
            self.buds.insert(mac.clone(), Buds { said, next: Instant::now() + Duration::from_secs(wait), failed });
        }
        new
    }

    fn read(&mut self, changed: bool) -> Vec<Found> {
        let mut out: Vec<Found> = Vec::new();
        let mut add = |container, id: String, name: &str, class, gear: Option<Gear>, r: Reading, old: &[Found]| {
            let known = old.iter().find(|f| f.d.id == id);
            let (battery, charging, link) = match r {
                Reading::Level { percent, charging } => (Some(percent), charging, Link::On),
                Reading::Present => (None, false, Link::On),
                Reading::Off => (None, false, Link::Off),
                // Silence from something never heard means nothing is there.
                Reading::Silent => match known {
                    Some(f) if f.d.link != Link::Off => (f.d.battery, false, Link::Asleep),
                    _ => (None, false, Link::Off),
                },
            };
            let d = Device { id, name: name.into(), class, battery, charging, link, gear, ..Default::default() };
            // A mouse on its cable and its idle receiver share a name: keep the one that answers.
            match out.iter_mut().find(|f| f.d.id == d.id) {
                Some(f) if f.d.link != Link::On => *f = Found { d, container },
                Some(_) => {}
                None => out.push(Found { d, container }),
            }
        };
        let old = std::mem::take(&mut self.usb);
        let mut seen: Vec<(u16, u16)> = Vec::new();
        let groups = groups(&self.entries);
        let present = present(&groups);
        let table = self.table.get_or_insert_with(|| Table::of(&present));
        for (n, g) in groups.iter().enumerate() {
            let (vid, pid) = (g[0].vid, g[0].pid);
            let places: Vec<_> = g.iter().map(|e| (e.page, e.usage)).collect();
            let Some(f) = receivers::find(vid, pid, &places).filter(|_| !g[0].bluetooth) else {
                // Over Bluetooth Windows tells the level itself, except for controllers.
                if let Some((name, class)) = table.find(n, &present[n].product).filter(|f| !g[0].bluetooth || f.1 == Class::Controller) {
                    let r = table.read(n, pid, &present[n].spots, |i| Some(Box::new(hid::connect(g[i], false)?)));
                    let gear = Gear::of(vid, pid).filter(|w| w.class() == class && !g[0].bluetooth);
                    add(g[0].container.filter(|_| g[0].bluetooth), format!("usb:{name}"), &name, class, gear, r, &old);
                    seen.push((vid, pid));
                } else if let Some((gear, e)) = Gear::of(vid, pid).filter(|_| !g[0].bluetooth).and_then(|w| g.iter().find(|e| w.listens_at(e.page, e.usage, e.interface)).map(|e| (w, e))) {
                    let class = gear.class();
                    let name = receivers::name(vid, &present[n].product, class);
                    let id = format!("usb:{name}");
                    let known = old.iter().any(|f| f.d.id == id);
                    let mute = self.mute.entry(e.path.clone()).or_default();
                    // What never answers has nothing to set, like most keyboards.
                    if *mute < 3 || known {
                        let r = hid::connect(e, false).map_or(Reading::Silent, |mut p| gear.level(&mut p));
                        *mute = if r == Reading::Silent { mute.saturating_add(1) } else { 0 };
                        if known || r != Reading::Silent {
                            add(None, id, &name, class, Some(gear), r, &old);
                        }
                    }
                    seen.push((vid, pid));
                }
                continue;
            };
            let mut second = match f.kind {
                receivers::Kind::Mouse { answers: Some(n) } => hid::connect(g[n], false),
                _ => None,
            };
            let r = hid::connect(g[f.at], false).map_or(Reading::Silent, |mut p| {
                receivers::read(f, vid, pid, &mut p, second.as_mut().map(|s| s as &mut dyn battery::Port))
            });
            let name = receivers::name(vid, &g[0].product, f.class());
            let gear = (f.kind == receivers::Kind::Mouse { answers: None } || matches!(f.kind, receivers::Kind::Mouse { .. }) && g[f.at].sizes().0 > 0).then_some(Gear::Compx { vid, pid });
            add(None, format!("usb:{name}"), &name, f.class(), gear, r, &old);
        }
        for e in &self.entries {
            if seen.contains(&(e.vid, e.pid)) {
                continue;
            }
            if super::gear::logitech(e) {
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
                    add(None, format!("logi:{}:{}", s.device, s.name), &s.name, s.class, matches!(s.class, Class::Mouse | Class::Keyboard).then_some(Gear::Logitech { device: s.device }), battery::read_slot(&mut p, s), &old);
                }
                continue;
            }
            if let Some(m) = (e.vid == RAZER).then(|| battery::razer(e.pid)).flatten() {
                let r = hid::connect(e, false).map_or(Reading::Silent, |mut p| battery::read_razer(&mut p, m.1));
                if r != Reading::Silent {
                    seen.push((e.vid, e.pid));
                }
                add(None, format!("usb:{}", m.2), m.2, m.3, (m.3 == Class::Mouse).then_some(Gear::Razer { pid: e.pid, transaction: m.1 }), r, &old);
            } else if let Some(name) = (e.vid == SONY && (e.page, e.usage) == (1, 5)).then(|| battery::sony(e.pid)).flatten() {
                let r = hid::connect(e, true).map_or(Reading::Silent, |mut p| battery::read_sony(&mut p, e.pid, e.bluetooth));
                add(e.container.filter(|_| e.bluetooth), format!("usb:{name}"), name, Class::Controller, None, r, &old);
            }
        }
        out
    }
}

/// The collections of each device. One device shows up as several, and which ones tells the chip inside.
fn groups(entries: &[hid::Entry]) -> Vec<Vec<&hid::Entry>> {
    let mut out: Vec<Vec<&hid::Entry>> = Vec::new();
    for e in entries {
        match out.iter_mut().find(|g| (g[0].vid, g[0].pid, g[0].container) == (e.vid, e.pid, e.container)) {
            Some(g) => g.push(e),
            None => out.push(vec![e]),
        }
    }
    out
}

fn present(groups: &[Vec<&hid::Entry>]) -> Vec<Present> {
    let spot = |e: &&hid::Entry| Spot { page: e.page, usage: e.usage, interface: e.interface, path: e.path.clone() };
    groups.iter().map(|g| Present { vid: g[0].vid, pid: g[0].pid, product: g[0].product.clone(), spots: g.iter().map(spot).collect() }).collect()
}

/// Address inside an id such as `BTHENUM\DEV_001122AABBCC\7&...`.
fn address(id: &str) -> Option<&str> {
    let rest = id.strip_prefix("BTHENUM\\DEV_").or_else(|| id.strip_prefix("BTHLE\\DEV_"))?;
    rest.get(..12)
}

/// Paired Bluetooth devices and anything else Windows itself keeps a level for.
/// Also tells which connected ones are headsets we can talk to or listen for.
fn windows_knows() -> (Vec<Found>, Known) {
    let mut known = Known::default();
    let mut services: HashMap<String, Vec<u128>> = HashMap::new();
    let names = SERVICES.map(|s| (format!("{:?}", GUID::from_u128(s.0)).to_uppercase(), s.0));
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
        let d = Device { id: format!("bt:{mac}"), name, class, battery, charging: false, link: if on { Link::On } else { Link::Off }, ..Default::default() };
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
    // Windows may keep a level on any part of a device: a headset's hands-free service, or the
    // keyboard behind a Bluetooth address. So look at everything, whatever it calls itself.
    let mut more: Vec<Found> = Vec::new();
    for id in all_ids() {
        let id = id.to_uppercase();
        if id.starts_with("BTHENUM\\{") {
            if let Some(mac) = out.iter().map(|o| &o.0).find(|m| id.contains(*m)) {
                services.entry(mac.clone()).or_default().extend(names.iter().filter(|n| id.contains(&n.0)).map(|n| n.1));
                known.apple.extend(apple::product(&id).map(|p| (mac.clone(), p)));
            }
        }
        let Some(n) = node(&id) else { continue };
        let Some(level) = property(n, &BATTERY).and_then(|b| b.first().copied()).filter(|b| *b <= 100) else { continue };
        let container = guid(n, &DEVPKEY_Device_ContainerId).filter(|c| *c != THIS_PC && *c != GUID::zeroed());
        let owner = out.iter_mut().find(|o| id.contains(&o.0) || (container.is_some() && o.1.container == container));
        if let Some((_, o)) = owner {
            o.d.battery = o.d.battery.or(Some(level));
            continue;
        }
        // Not a Bluetooth device, but it has a level all the same.
        let (Some(c), Some(name)) = (container, property(n, &DEVPKEY_NAME).map(|b| text(&b)).filter(|s| !s.trim().is_empty())) else { continue };
        if !more.iter().any(|f| f.container == container) {
            let d = Device { id: format!("dev:{c:?}"), class: class_from_name(&name), name, battery: Some(level), link: Link::On, ..Default::default() };
            more.push(Found { d, container });
        }
    }
    for (mac, f) in out.iter().filter(|o| o.1.d.link == Link::On) {
        // A phone can carry a headset maker's name too.
        if f.d.class.worn() || matches!(f.d.class, Class::Speaker | Class::Other) {
            let brand = if known.apple.contains_key(mac) { None } else { Brand::find(&f.d.name, services.get(mac).map_or(&[], |s| s)) };
            known.brands.extend(brand.map(|b| (mac.clone(), b)));
            known.names.insert(mac.clone(), f.d.name.clone());
            if f.d.battery.is_none() {
                known.levelless.insert(mac.clone());
            }
        }
    }
    known.apple.retain(|mac, _| known.names.contains_key(mac));
    (out.into_iter().map(|o| o.1).chain(more).collect(), known)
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
            Some(Device { id: format!("xbox:{i}"), name: format!("Xbox controller {}", i + 1), class: Class::Controller, battery: Some(level), link: Link::On, ..Default::default() })
        })
        .collect()
}
