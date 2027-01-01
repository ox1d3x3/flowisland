//! Keyboard shortcuts that work in every app.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Hotkey {
    Island,
    Open,
    Dismiss,
    Mic,
    Output,
    Profile,
    Quiet,
    Clipboard,
    Search,
    Brighter,
    Darker,
    NightLight,
}

impl Hotkey {
    pub const ALL: [Hotkey; 12] = [Hotkey::Island, Hotkey::Open, Hotkey::Dismiss, Hotkey::Mic, Hotkey::Output, Hotkey::Profile, Hotkey::Quiet, Hotkey::Clipboard, Hotkey::Search, Hotkey::Brighter, Hotkey::Darker, Hotkey::NightLight];
    pub fn name(self) -> &'static str {
        match self {
            Hotkey::Island => "Open or close the island",
            Hotkey::Open => "Open the notification on show",
            Hotkey::Dismiss => "Dismiss the notification on show",
            Hotkey::Mic => "Mute the microphone",
            Hotkey::Output => "Next sound output",
            Hotkey::Profile => "Next sound profile",
            Hotkey::Quiet => "Quiet now",
            Hotkey::Clipboard => "Show what was copied",
            Hotkey::Search => "Search",
            Hotkey::Brighter => "Brighter display",
            Hotkey::Darker => "Darker display",
            Hotkey::NightLight => "Night light",
        }
    }
}

/// A key with what is held down. `key` is Windows' number for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: u16,
}

impl Combo {
    pub const ALT_SPACE: Combo = Combo { ctrl: false, alt: true, shift: false, win: false, key: 0x20 };
    pub const CTRL_SPACE: Combo = Combo { ctrl: true, alt: false, shift: false, win: false, key: 0x20 };

    fn usual(key: u8) -> Self {
        Self { ctrl: true, alt: true, shift: false, win: false, key: key as u16 }
    }
    /// Shift alone would take a letter away from typing. The keys above F12 do nothing else.
    pub fn fits(&self) -> bool {
        key_name(self.key).is_some() && (self.ctrl || self.alt || self.win || self.key >= 0x7C)
    }
}

impl std::fmt::Display for Combo {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (on, s) in [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")] {
            if on {
                write!(f, "{s} + ")?;
            }
        }
        f.write_str(&key_name(self.key).unwrap_or_default())
    }
}

/// Keys that mean the same on every keyboard layout.
fn key_name(k: u16) -> Option<String> {
    Some(match k {
        0x30..=0x39 | 0x41..=0x5A => (k as u8 as char).to_string(),
        0x60..=0x69 => format!("Num {}", k - 0x60),
        0x70..=0x87 => format!("F{}", k - 0x6F),
        0x20 => "Space".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub on: bool,
    /// The one for the search works by itself.
    pub search: bool,
    pub map: BTreeMap<Hotkey, Combo>,
    /// How many there were when this was saved, as one that is missing may just be newer.
    #[serde(default = "before")]
    known: usize,
}

fn before() -> usize {
    7
}

/// The last three are Page Up, Page Down and L.
const USUAL: &[u8; 12] = b"INDMOPQC \x21\x22L";

impl Default for Keys {
    fn default() -> Self {
        Self { on: false, search: true, known: Hotkey::ALL.len(), map: Hotkey::ALL.into_iter().zip(USUAL).map(|(h, k)| (h, Combo::usual(*k))).collect() }
    }
}

impl Keys {
    /// Gives those that came with a newer version their usual keys, where these are free.
    pub fn grow(&mut self) {
        for (h, k) in Hotkey::ALL.into_iter().zip(USUAL).skip(self.known) {
            let c = Combo::usual(*k);
            if self.map.values().all(|x| *x != c) {
                self.map.entry(h).or_insert(c);
            }
        }
        self.known = Hotkey::ALL.len();
    }

    /// Those to ask Windows for.
    pub fn live(&self) -> BTreeMap<Hotkey, Combo> {
        self.map.iter().filter(|(h, _)| if **h == Hotkey::Search { self.search } else { self.on }).map(|(h, c)| (*h, *c)).collect()
    }

    /// What opens the search from anywhere.
    pub fn for_search(&self) -> Option<Combo> {
        self.map.get(&Hotkey::Search).copied().filter(|_| self.search)
    }

    /// One combination does one thing: whatever had it before loses it.
    pub fn set(&mut self, h: Hotkey, c: Option<Combo>) {
        match c {
            Some(c) => {
                self.map.retain(|_, x| *x != c);
                self.map.insert(h, c);
            }
            None => { self.map.remove(&h); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations() {
        let mut k = Keys::default();
        assert!(k.map.len() == 12 && k.map.values().all(Combo::fits) && !k.on);
        let c = k.map[&Hotkey::Mic];
        assert_eq!(c.to_string(), "Ctrl + Alt + M");
        k.set(Hotkey::Island, Some(c));
        assert!(k.map[&Hotkey::Island] == c && !k.map.contains_key(&Hotkey::Mic));
        // Without the others, the one for the search is still there.
        assert_eq!(k.live().into_keys().collect::<Vec<_>>(), [Hotkey::Search]);
        k.set(Hotkey::Search, Some(Combo::ALT_SPACE));
        assert_eq!(k.for_search().unwrap().to_string(), "Alt + Space");
        k.search = false;
        assert!(k.live().is_empty() && k.for_search().is_none());
        k.set(Hotkey::Island, None);
        assert_eq!(k.map.len(), 10);
        let bare = |key| Combo { ctrl: false, alt: false, shift: true, win: false, key };
        assert!(!bare(0x41).fits() && !bare(0x70).fits() && bare(0x7C).fits() && !Combo::usual(0x0D).fits());
        let s = serde_json::to_string(&k).unwrap();
        assert_eq!(serde_json::from_str::<Keys>(&s).unwrap(), k);
        // From a version that had seven, with one of them taken away.
        let mut k: Keys = serde_json::from_str(r#"{"on":true,"map":{"Mic":{"ctrl":true,"alt":true,"shift":false,"win":false,"key":77}}}"#).unwrap();
        k.grow();
        assert_eq!(k.map.keys().copied().collect::<Vec<_>>(), [Hotkey::Mic, Hotkey::Clipboard, Hotkey::Search, Hotkey::Brighter, Hotkey::Darker, Hotkey::NightLight]);
    }
}
