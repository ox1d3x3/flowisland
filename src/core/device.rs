//! Wireless devices: what is connected, how full it is, and when to say so.
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Class {
    Mouse,
    Keyboard,
    Headset,
    Controller,
    Phone,
    #[default]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
    On,
    /// Silent for now, as a mouse is after a few minutes. Keeps its last level.
    Asleep,
    #[default]
    Off,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub class: Class,
    pub battery: Option<u8>,
    pub charging: bool,
    pub link: Link,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Connected(Device),
    Disconnected(Device),
    Low(Device),
}

/// A device must climb this far above the limit before it can be reported low again.
const LOW_MARGIN: u8 = 5;

#[derive(Default)]
pub struct Devices {
    pub list: Vec<Device>,
    warned: BTreeSet<String>,
    synced: bool,
}

impl Devices {
    /// Takes the full current list. Returns what is worth telling the user.
    pub fn sync(&mut self, mut list: Vec<Device>, low: u8) -> Vec<Event> {
        let mut out = Vec::new();
        for d in &mut list {
            d.battery = d.battery.map(|b| b.min(100));
            let old = self.list.iter().find(|o| o.id == d.id);
            if d.battery.is_none() {
                d.battery = old.and_then(|o| o.battery);
            }
            let was = old.map_or(Link::Off, |o| o.link);
            match (was, d.link) {
                (Link::Off, Link::On) => out.push(Event::Connected(d.clone())),
                (Link::On | Link::Asleep, Link::Off) => out.push(Event::Disconnected(d.clone())),
                _ => {}
            }
        }
        // Gone altogether: a receiver was unplugged or a device was unpaired.
        for o in self.list.iter().filter(|o| o.link != Link::Off && !list.iter().any(|d| d.id == o.id)) {
            out.push(Event::Disconnected(Device { link: Link::Off, ..o.clone() }));
        }
        for d in &list {
            let Some(b) = d.battery.filter(|_| d.link == Link::On) else { continue };
            if d.charging || b > low.saturating_add(LOW_MARGIN) {
                self.warned.remove(&d.id);
            } else if b <= low && self.warned.insert(d.id.clone()) {
                out.push(Event::Low(d.clone()));
            }
        }
        list.sort_by(|a, b| (a.link == Link::Off, &a.name, &a.id).cmp(&(b.link == Link::Off, &b.name, &b.id)));
        self.list = list;
        if !std::mem::replace(&mut self.synced, true) {
            // Already connected before we started. A flat battery is still worth a word.
            out.retain(|e| matches!(e, Event::Low(_)));
        }
        out
    }

    pub fn present(&self) -> impl Iterator<Item = &Device> {
        self.list.iter().filter(|d| d.link != Link::Off)
    }

    /// Devices for the closed island: those with a known level that the user has not unticked.
    pub fn shown<'a>(&'a self, hidden: &'a BTreeSet<String>) -> impl Iterator<Item = &'a Device> {
        self.present().filter(move |d| d.battery.is_some() && !hidden.contains(&d.id))
    }
}

/// Best guess from the name, for devices that do not say what they are.
pub fn class_from_name(name: &str) -> Class {
    let n = name.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
    if has(&["controller", "gamepad", "dualsense", "dualshock", "joy-con", "8bitdo"]) {
        Class::Controller
    } else if has(&["keyboard", "keys", "keychron", "blackwidow"]) {
        Class::Keyboard
    } else if has(&["headset", "headphone", "earphone", "buds", "airpods", "airdots", "wh-1000", "wf-1000", "arctis", "cloud", "quietcomfort", "bose", "beats", "jabra", "soundcore", "enco", "freeclip"]) {
        Class::Headset
    } else if has(&["mouse", "master", "anywhere", "trackball", "superlight", "deathadder", "viper", "basilisk"]) {
        Class::Mouse
    } else if has(&["phone", "galaxy s", "pixel "]) {
        Class::Phone
    } else {
        Class::Other
    }
}

/// Reads the Bluetooth "class of device" number.
pub fn class_from_cod(cod: u32) -> Class {
    match cod >> 8 & 0x1f {
        2 => Class::Phone,
        4 => Class::Headset,
        5 => match (cod >> 6 & 3, cod >> 2 & 0xf) {
            (_, 1 | 2) => Class::Controller,
            (1, _) => Class::Keyboard,
            (2, _) => Class::Mouse,
            _ => Class::Other,
        },
        _ => Class::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, link: Link, battery: Option<u8>) -> Device {
        Device { id: id.into(), name: id.into(), link, battery, ..Default::default() }
    }

    #[test]
    fn says_nothing_at_start_then_reports_changes() {
        let mut d = Devices::default();
        assert!(d.sync(vec![dev("a", Link::On, Some(80))], 20).is_empty());
        let e = d.sync(vec![dev("a", Link::Off, None), dev("b", Link::On, None)], 20);
        assert!(matches!(&e[..], [Event::Disconnected(a), Event::Connected(b)] if a.id == "a" && a.battery == Some(80) && b.id == "b"));
        let e = d.sync(vec![dev("a", Link::Off, None)], 20);
        assert!(matches!(&e[..], [Event::Disconnected(b)] if b.id == "b"));
        assert!(d.sync(vec![], 20).is_empty());
    }

    #[test]
    fn sleeping_is_not_disconnecting() {
        let mut d = Devices::default();
        d.sync(vec![dev("m", Link::On, Some(55))], 20);
        assert!(d.sync(vec![dev("m", Link::Asleep, None)], 20).is_empty());
        assert_eq!(d.list[0].battery, Some(55));
        assert!(d.sync(vec![dev("m", Link::On, Some(54))], 20).is_empty());
    }

    #[test]
    fn low_is_said_once_per_discharge() {
        let mut d = Devices::default();
        let mut at = |b, charging| d.sync(vec![Device { charging, ..dev("m", Link::On, Some(b)) }], 20).len();
        assert_eq!([at(21, false), at(20, false), at(19, false), at(22, false), at(20, false)], [0, 1, 0, 0, 0]);
        assert_eq!([at(18, true), at(20, false)], [0, 1]);
    }

    #[test]
    fn hidden_and_levelless_stay_off_the_island() {
        let mut d = Devices::default();
        d.sync(vec![dev("a", Link::On, Some(10)), dev("b", Link::On, None), dev("c", Link::On, Some(250)), dev("d", Link::Off, Some(9))], 0);
        let hidden = BTreeSet::from(["a".to_string()]);
        assert_eq!(d.shown(&hidden).map(|d| (d.id.as_str(), d.battery)).collect::<Vec<_>>(), [("c", Some(100))]);
        assert_eq!(d.present().count(), 3);
    }

    #[test]
    fn classes() {
        assert_eq!(class_from_cod(0x240404), Class::Headset);
        assert_eq!(class_from_cod(0x002580), Class::Mouse);
        assert_eq!(class_from_cod(0x002540), Class::Keyboard);
        assert_eq!(class_from_cod(0x002508), Class::Controller);
        assert_eq!(class_from_name("MX Master 3S"), Class::Mouse);
        assert_eq!(class_from_name("MX Keys"), Class::Keyboard);
        assert_eq!(class_from_name("Xbox Wireless Controller"), Class::Controller);
        assert_eq!(class_from_name("ABC"), Class::Other);
    }
}
