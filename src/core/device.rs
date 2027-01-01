//! Wireless devices: what is connected, how full it is, and when to say so.
use super::gear::Gear;
use super::headset::{Brand, Powers};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Mouse,
    Keyboard,
    /// Over-ear or on-ear, with or without a microphone.
    Headset,
    Earbuds,
    Speaker,
    Controller,
    Phone,
    Watch,
    Pen,
    Laptop,
    Display,
    #[default]
    Other,
}

impl Class {
    pub fn worn(self) -> bool {
        matches!(self, Class::Headset | Class::Earbuds)
    }

    /// Bluetooth and Windows call earbuds headsets. The name often knows better.
    pub fn refine(self, name: &str) -> Class {
        match (self, class_from_name(name)) {
            (Class::Headset | Class::Speaker | Class::Other, c @ (Class::Earbuds | Class::Speaker)) => c,
            (Class::Speaker, Class::Headset) => Class::Headset,
            (Class::Other, c) => c,
            _ => self,
        }
    }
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
    /// Levels of each side and the case, where known.
    pub parts: Powers,
    /// Set when its settings can be changed from here.
    pub brand: Option<Brand>,
    /// The same for a mouse or keyboard.
    pub gear: Option<Gear>,
}

impl Device {
    /// Whether it has a page with its settings.
    pub fn controls(&self) -> bool {
        self.brand.is_some() || self.gear.is_some()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Connected(Device),
    Disconnected(Device),
    Low(Device),
    /// It won't last much longer.
    Empty(Device),
}

/// A device must climb this far above the limit before it can be reported low again.
const LOW_MARGIN: u8 = 5;

/// When to warn once more. Many devices only tell their level in steps of 5 or 10.
pub fn nearly_empty(low: u8) -> u8 {
    if low >= 20 { 10 } else { low / 2 }
}

#[derive(Clone, Default)]
pub struct Devices {
    pub list: Vec<Device>,
    /// The level at which each was reported last.
    warned: BTreeMap<String, u8>,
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
                d.parts = old.map(|o| o.parts).unwrap_or_default();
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
            } else if b <= low {
                let empty = nearly_empty(low);
                match self.warned.get(&d.id) {
                    Some(at) if *at <= empty || b > empty => continue,
                    _ => {}
                }
                self.warned.insert(d.id.clone(), b);
                out.push(if b <= empty { Event::Empty(d.clone()) } else { Event::Low(d.clone()) });
            }
        }
        list.sort_by(|a, b| (a.link == Link::Off, &a.name, &a.id).cmp(&(b.link == Link::Off, &b.name, &b.id)));
        self.list = list;
        if !std::mem::replace(&mut self.synced, true) {
            // Already connected before we started. A flat battery is still worth a word.
            out.retain(|e| matches!(e, Event::Low(_) | Event::Empty(_)));
        }
        out
    }

    pub fn present(&self) -> impl Iterator<Item = &Device> {
        self.list.iter().filter(|d| d.link != Link::Off)
    }

    /// Devices for the closed island: those with a known level that the user has not unticked.
    /// The emptiest comes first once it is low, so it is never the one left out.
    pub fn shown(&self, hidden: &BTreeSet<String>, low: u8) -> Vec<&Device> {
        let mut v: Vec<&Device> = self.present().filter(|d| d.battery.is_some() && !hidden.contains(&d.id)).collect();
        v.sort_by_key(|d| if d.charging { u8::MAX } else { d.battery.filter(|b| *b <= low).unwrap_or(u8::MAX) });
        v
    }
}

/// Best guess from the name, for devices that do not say what they are.
pub fn class_from_name(name: &str) -> Class {
    let n = name.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
    let buds = ["buds", "airpods", "airdots", "earbud", "wf-1000", "wf-c", "wf-l", "wf-sp", "linkbuds", "enco", "freeclip", "liberty", "in-ear", "ear (", "nothing ear", "soundcore p", "soundcore life p", "tune beam", "momentum true"];
    if has(&["controller", "gamepad", "dualsense", "dualshock", "joy-con", "8bitdo"]) {
        Class::Controller
    } else if has(&["keyboard", "keys", "keychron", "blackwidow"]) {
        Class::Keyboard
    } else if has(&["headset", "headphone", "wh-1000", "wh-ch", "wh-ult", "arctis", "cloud", "quietcomfort", "beats studio", "beats solo", "jabra evolve", "momentum",
        // Gaming headsets, which seldom say so.
        "virtual surround", "kraken", "blackshark", "barracuda", "razer nari", "virtuoso", "corsair void", "hs80", "hs70", "hs65", "astro a", "recon 70", "recon 200", "stealth 600", "stealth 700", "stealth pro", "g733", "g735", "g535", "g435", "g935", "pulse 3d", "pulse elite", "inzone h", "audeze", "maxwell", "jbl quantum", "rog delta", "rog fusion", "edifier w8", "mchose v9"]) && !has(&buds) {
        Class::Headset
    } else if has(&buds) || has(&["earphone"]) {
        // The last one only now: Windows says "Headset Earphone" for what is heard on any headset.
        Class::Earbuds
    } else if has(&["speaker", "soundlink", "jbl flip", "jbl charge", "jbl go", "boombox", "soundbar", "homepod", "soundcore motion", "wonderboom", "megaboom", "sonos", "speakerphone", "jabra speak", "pebble", "echo dot", "edifier r", "edifier mr", "edifier g"]) {
        Class::Speaker
    } else if has(&["watch", " band "]) {
        Class::Watch
    } else if has(&["stylus", "surface pen", "slim pen", "digital pen"]) {
        Class::Pen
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
        1 => Class::Laptop,
        4 => match cod >> 2 & 0x3f {
            5 | 7 | 8 | 10 => Class::Speaker,
            _ => Class::Headset,
        },
        7 => Class::Watch,
        5 => match (cod >> 6 & 3, cod >> 2 & 0xf) {
            (_, 1 | 2) => Class::Controller,
            (_, 7) => Class::Pen,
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
        // Once when low, once when nearly empty, and from the start again after charging.
        let mut e = Devices::default();
        let mut say = |b, charging| e.sync(vec![Device { charging, ..dev("m", Link::On, Some(b)) }], 20).into_iter().map(|e| match e { Event::Low(_) => 'l', Event::Empty(_) => 'e', _ => '?' }).collect::<String>();
        let all: String = [(50, false), (20, false), (15, false), (11, false), (10, false), (4, false), (12, false), (9, false), (60, true), (20, false), (3, false)].iter().map(|x| say(x.0, x.1)).collect();
        assert_eq!(all, "lele");
        assert_eq!((nearly_empty(20), nearly_empty(10), nearly_empty(0)), (10, 5, 0));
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
        assert_eq!(d.shown(&hidden, 20).into_iter().map(|d| (d.id.as_str(), d.battery)).collect::<Vec<_>>(), [("c", Some(100))]);
        assert_eq!(d.present().count(), 3);
    }

    #[test]
    fn low_ones_come_first() {
        let mut d = Devices::default();
        d.sync(vec![dev("a", Link::On, Some(90)), dev("b", Link::On, Some(40)), dev("c", Link::On, Some(15)), dev("d", Link::On, Some(8))], 20);
        let ids: String = d.shown(&BTreeSet::new(), 20).iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, "dcab");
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
        assert_eq!(class_from_cod(0x240414), Class::Speaker);
        assert_eq!(class_from_name("Headset Earphone (HyperX Virtual Surround Sound)"), Class::Headset);
        assert_eq!(class_from_name("Headset Earphone (Galaxy Buds3 Pro)"), Class::Earbuds);
        assert_eq!(class_from_name("Baseus Earphone"), Class::Earbuds);
        assert_eq!(class_from_name("PRO X SUPERLIGHT 2"), Class::Mouse);
        assert_eq!(class_from_name("HyperX Alloy keyboard"), Class::Keyboard);
        assert_eq!(Class::Headset.refine("AirPods Pro"), Class::Earbuds);
        assert_eq!(Class::Headset.refine("Ear (2)"), Class::Earbuds);
        assert_eq!(Class::Headset.refine("Cloud Buds"), Class::Earbuds);
        assert_eq!(Class::Headset.refine("WH-1000XM5"), Class::Headset);
        assert_eq!(Class::Speaker.refine("Arctis Nova 7"), Class::Headset);
        assert_eq!(Class::Speaker.refine("Realtek"), Class::Speaker);
        assert_eq!(Class::Mouse.refine("Enco"), Class::Mouse);
    }
}
