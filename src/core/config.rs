use super::audio::{Profile, MAX_PROFILES};
use super::device::Class;
use super::files;
use super::items::{Items, Thing, When};
use super::keys::Keys;
use super::rank::Habits;
use super::rules::{clock, Apps, Quiet, MAX_PEOPLE};
use super::theme::Mix;
use super::weather::Place;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::{BTreeMap, BTreeSet}, io, path::Path};

use super::games::Gaming;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IdleMode {
    Bright,
    Dim,
    Hide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    Black,
    White,
    /// Follows the Windows light or dark setting.
    Windows,
}

/// How the island moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    Calm,
    Fluid,
    Lively,
    Quick,
}

impl Motion {
    /// What to multiply the length of a movement and its bounce by.
    pub fn feel(self) -> (f32, f32) {
        match self {
            Motion::Calm => (1.45, 0.0),
            Motion::Fluid => (1.0, 1.0),
            Motion::Lively => (1.1, 1.9),
            Motion::Quick => (0.62, 0.35),
        }
    }
}

/// Where the accent colour comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Theme,
    /// Album art and app icons.
    Media,
    Windows,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub notch: bool,
    pub look: Look,
    /// Colours that take the place of `look`.
    pub theme: Option<Mix>,
    /// Accents are the theme's own, where there is one.
    pub theme_accent: bool,
    /// Combinations the user kept.
    pub mixes: Vec<Mix>,
    pub dynamic_theme: bool,
    /// No colour at all: accents use the text colour.
    pub mono: bool,
    /// Solid background. Off: the lower edge fades to glass.
    pub true_black: bool,
    pub pixel_shift: bool,
    /// What the closed island shows. Weather that is off is not asked for either.
    pub items: Items,
    /// Whether music shows on the closed island.
    pub music: When,
    /// None is wherever Windows says this PC is.
    pub place: Option<Place>,
    /// None follows the region Windows is set to.
    pub fahrenheit: Option<bool>,
    /// Resting the pointer on the island opens it.
    pub hover: bool,
    pub idle: IdleMode,
    pub sound: bool,
    pub volume: bool,
    /// Get out of the way of full-screen apps. Up to 1.0.1 this was `hide_fullscreen`, which was on
    /// for everyone, so its saved value says nothing about what the user wants.
    pub minimise_fullscreen: bool,
    /// None until it is chosen, see `gaming()`.
    pub gaming: Option<Gaming>,
    /// Hold pop-ups back while playing.
    pub game_quiet: bool,
    /// Light around the played part of the media bar.
    pub glow: bool,
    /// Read the batteries of wireless devices.
    pub devices: bool,
    /// Devices left off the closed island, by id.
    pub hidden_devices: BTreeSet<String>,
    /// What sound devices are, where the user knows better. By name, in lower case.
    pub kinds: BTreeMap<String, Class>,
    /// Remember battery levels, for the chart and the time left.
    pub battery_history: bool,
    pub connect_alerts: bool,
    /// Say and show when an app uses the microphone or the camera.
    pub sensors: bool,
    /// Show what a browser is downloading.
    pub downloads: bool,
    /// What Windows' Do not disturb was before the island turned it on, or nothing if it didn't.
    pub popups_before: Option<String>,
    /// Show apps and parts of Windows being installed or updated, in a bubble of their own.
    pub progress: bool,
    /// Whether files can be dropped on the island, and those that were.
    pub shelf_on: bool,
    #[serde(deserialize_with = "or_usual")]
    pub shelf: Vec<String>,
    /// How often an app was opened from the search, by its id.
    #[serde(deserialize_with = "or_usual")]
    pub used: std::collections::BTreeMap<String, u32>,
    /// Where the search looks on the web.
    #[serde(deserialize_with = "or_usual")]
    pub engine: super::search::Engine,
    /// Where the search opens.
    pub search_in: super::search::Spot,
    /// Words of the song that plays.
    pub lyrics: super::lyrics::Show,
    /// Remember what was copied, while the program runs.
    pub clips: bool,
    /// Control the displays: brightness, refresh rate, night light.
    pub screens: bool,
    /// The brightness on the open island and the shortcuts are for all displays at once.
    pub light_all: bool,
    /// Refresh rates that were tried and kept, by display and size. They need no asking again.
    #[serde(deserialize_with = "or_usual")]
    pub rates: BTreeSet<String>,
    /// Percentage for the low battery warning. 0 is off.
    pub low_battery: u8,
    /// Fetch and install new versions. Off: only when asked.
    pub auto_update: bool,
    /// Write down what happens in detail, to find faults with.
    pub detailed_log: bool,
    /// A version that did not run here, so it is not tried again.
    pub failed_update: String,
    pub scale_percent: u32,
    /// Windows' name for the display the island is on. Empty is the main one.
    pub display: String,
    pub motion: Motion,
    /// Strength of the coloured light, in percent.
    pub light: u32,
    /// Radius of the corners once the island is open.
    pub corners: u32,
    /// Distance from the top edge.
    pub gap: u32,
    /// Milliseconds the pointer rests on the island before it opens.
    /// Milliseconds. In 1.2.0 this was `hover_after`, whose usual 220 felt slow.
    pub hover_delay: u32,
    /// Milliseconds after the pointer leaves before the panel closes.
    pub close_after: u32,
    /// Seconds without activity before the island dims or hides.
    pub idle_after: u32,
    /// How visible it stays when dimmed, in percent.
    pub idle_light: u32,
    /// Greets, and says something short now and then.
    pub greet: bool,
    /// Minutes between two of those.
    pub greet_every: u32,
    /// What to call the user. Empty is the name of the Windows account.
    pub name: String,
    /// Say when a meeting comes up, and this many minutes before. 0 is only when it begins.
    pub meetings: bool,
    pub meeting_ahead: u32,
    pub welcomed: bool,
    pub habits: Habits,
    /// Rules for apps, and the apps that can be given one.
    #[serde(deserialize_with = "or_usual")]
    pub apps: Apps,
    #[serde(deserialize_with = "or_usual")]
    pub quiet: Quiet,
    #[serde(deserialize_with = "or_usual")]
    pub keys: Keys,
    /// Sound devices to switch to together.
    #[serde(deserialize_with = "or_usual")]
    pub profiles: Vec<Profile>,
}

/// A part this version can't read, such as one from a newer version, must not cost the rest.
fn or_usual<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

pub const MAX_MIXES: usize = 12;

/// Settings with a slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dial {
    Size,
    Light,
    Corners,
    Gap,
    HoverAfter,
    CloseAfter,
    IdleAfter,
    IdleLight,
    LowBattery,
    GreetEvery,
    MeetingAhead,
    QuietFrom,
    QuietTo,
}

impl Dial {
    pub const ALL: [Dial; 13] = [Dial::Size, Dial::Light, Dial::Corners, Dial::Gap, Dial::HoverAfter, Dial::CloseAfter, Dial::IdleAfter, Dial::IdleLight, Dial::LowBattery, Dial::GreetEvery, Dial::MeetingAhead, Dial::QuietFrom, Dial::QuietTo];
    /// Least, most and step.
    pub fn range(self) -> (u32, u32, u32) {
        match self {
            Dial::Size => (75, 150, 5),
            Dial::Light => (0, 200, 10),
            Dial::Corners => (8, 28, 1),
            Dial::Gap => (0, 40, 1),
            Dial::HoverAfter => (40, 1000, 20),
            Dial::CloseAfter => (200, 3000, 100),
            Dial::IdleAfter => (5, 120, 5),
            Dial::IdleLight => (10, 90, 2),
            Dial::LowBattery => (0, 50, 5),
            Dial::GreetEvery => (5, 60, 5),
            Dial::MeetingAhead => (0, 30, 1),
            Dial::QuietFrom | Dial::QuietTo => (0, 1425, 15),
        }
    }
    pub fn say(self, v: u32) -> String {
        match self {
            Dial::LowBattery if v == 0 => "Never".into(),
            Dial::Size | Dial::Light | Dial::IdleLight | Dial::LowBattery => format!("{v}%"),
            Dial::Corners | Dial::Gap => v.to_string(),
            Dial::HoverAfter | Dial::CloseAfter => format!("{:.1$} s", v as f32 / 1000.0, if self == Dial::HoverAfter { 2 } else { 1 }),
            Dial::IdleAfter => format!("{v} s"),
            Dial::MeetingAhead if v == 0 => "At the start".into(),
            Dial::GreetEvery | Dial::MeetingAhead => format!("{v} min"),
            Dial::QuietFrom | Dial::QuietTo => clock(v),
        }
    }
}

impl Config {
    /// Whoever had the island out of the way in full screen keeps it so.
    pub fn gaming(&self) -> Gaming {
        self.gaming.unwrap_or(if self.minimise_fullscreen { Gaming::Off } else { Gaming::Games })
    }

    pub fn weather(&self) -> bool {
        self.items.shows(Thing::Weather)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            notch: false,
            look: Look::Black,
            theme: None,
            theme_accent: true,
            mixes: vec![],
            dynamic_theme: true,
            mono: false,
            true_black: true,
            pixel_shift: true,
            items: Items::default(),
            music: When::Needed,
            place: None,
            fahrenheit: None,
            hover: true,
            idle: IdleMode::Dim,
            sound: true,
            volume: true,
            minimise_fullscreen: false,
            gaming: None,
            game_quiet: true,
            glow: true,
            devices: true,
            hidden_devices: BTreeSet::new(),
            kinds: BTreeMap::new(),
            connect_alerts: true,
            low_battery: 20,
            battery_history: true,
            sensors: true,
            downloads: true,
            popups_before: None,
            progress: true,
            shelf_on: true,
            shelf: vec![],
            clips: true,
            engine: Default::default(),
            search_in: Default::default(),
            screens: true,
            light_all: true,
            rates: BTreeSet::new(),
            lyrics: Default::default(),
            used: Default::default(),
            auto_update: true,
            detailed_log: false,
            failed_update: String::new(),
            scale_percent: 100,
            display: String::new(),
            motion: Motion::Fluid,
            light: 100,
            corners: 28,
            gap: 8,
            hover_delay: 80,
            close_after: 700,
            idle_after: 20,
            idle_light: 42,
            greet: true,
            greet_every: 10,
            name: String::new(),
            meetings: true,
            meeting_ahead: 10,
            welcomed: false,
            habits: Habits::default(),
            apps: Apps::default(),
            quiet: Quiet::default(),
            keys: Keys::default(),
            profiles: vec![],
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let old = std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|v| v.is_object() && v.get("items").is_none());
        let mut c: Self = files::read(path).unwrap_or_else(|s| s.map_or_else(Self::default, |s| Self::rescue(&s)));
        if let Some(v) = old {
            c.items = Items::from_switches(&v);
        }
        c.scale_percent = c.scale_percent.clamp(75, 150);
        c.low_battery = c.low_battery.min(50);
        for d in Dial::ALL {
            let v = c.dial(d);
            c.turn(d, v);
        }
        c.keys.grow();
        c.mixes.truncate(MAX_MIXES);
        c.profiles.truncate(MAX_PROFILES);
        c.quiet.people.truncate(MAX_PEOPLE);
        c
    }
    pub fn source(&self) -> Source {
        match () {
            _ if self.mono => Source::None,
            _ if self.theme.is_some() && self.theme_accent => Source::Theme,
            _ if self.dynamic_theme => Source::Media,
            _ => Source::Windows,
        }
    }
    pub fn take_from(&mut self, s: Source) {
        self.mono = s == Source::None;
        if !self.mono {
            self.theme_accent = s == Source::Theme;
            self.dynamic_theme = s != Source::Windows;
        }
    }
    pub fn dial(&self, d: Dial) -> u32 {
        match d {
            Dial::Size => self.scale_percent,
            Dial::Light => self.light,
            Dial::Corners => self.corners,
            Dial::Gap => self.gap,
            Dial::HoverAfter => self.hover_delay,
            Dial::CloseAfter => self.close_after,
            Dial::IdleAfter => self.idle_after,
            Dial::IdleLight => self.idle_light,
            Dial::LowBattery => self.low_battery as u32,
            Dial::GreetEvery => self.greet_every,
            Dial::MeetingAhead => self.meeting_ahead,
            Dial::QuietFrom => self.quiet.from,
            Dial::QuietTo => self.quiet.to,
        }
    }
    /// Sets a dial to the nearest step it has.
    pub fn turn(&mut self, d: Dial, v: u32) {
        let (min, max, step) = d.range();
        let v = min + (v.clamp(min, max) - min + step / 2) / step * step;
        match d {
            Dial::Size => self.scale_percent = v,
            Dial::Light => self.light = v,
            Dial::Corners => self.corners = v,
            Dial::Gap => self.gap = v,
            Dial::HoverAfter => self.hover_delay = v,
            Dial::CloseAfter => self.close_after = v,
            Dial::IdleAfter => self.idle_after = v,
            Dial::IdleLight => self.idle_light = v,
            Dial::LowBattery => self.low_battery = v as u8,
            Dial::GreetEvery => self.greet_every = v,
            Dial::MeetingAhead => self.meeting_ahead = v,
            Dial::QuietFrom => self.quiet.from = v,
            Dial::QuietTo => self.quiet.to = v,
        }
    }
    /// Everything as it was at first, except what the user made or what this PC taught.
    pub fn reset(&mut self) {
        *self = Self {
            mixes: std::mem::take(&mut self.mixes),
            habits: std::mem::take(&mut self.habits),
            apps: std::mem::take(&mut self.apps),
            profiles: std::mem::take(&mut self.profiles),
            quiet: Quiet { people: std::mem::take(&mut self.quiet.people), ..Quiet::default() },
            failed_update: std::mem::take(&mut self.failed_update),
            place: self.place.take(),
            name: std::mem::take(&mut self.name),
            welcomed: self.welcomed,
            ..Self::default()
        };
    }
    /// Writes to a temporary file first, so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        files::write(path, &self.text())
    }

    pub fn text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Keeps every setting that still makes sense, so that one that doesn't can't take the others with it.
    fn rescue(s: &str) -> Self {
        let Ok(Value::Object(saved)) = serde_json::from_str(s) else { return Self::default() };
        let Ok(Value::Object(mut all)) = serde_json::to_value(Self::default()) else { return Self::default() };
        for (k, v) in saved {
            let before = all.insert(k.clone(), v);
            if serde_json::from_value::<Self>(Value::Object(all.clone())).is_err() {
                match before {
                    Some(b) => all.insert(k, b),
                    None => all.remove(&k),
                };
            }
        }
        serde_json::from_value(Value::Object(all)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::theme::Hex;
    use std::fs;
    #[test]
    fn round_trip_and_corrupt() {
        let dir = std::env::temp_dir().join(format!("flowisland-test-{}", std::process::id()));
        let p = dir.join("s.json");
        assert_eq!(Config::load(&p), Config::default());
        let mut c = Config { notch: true, ..Default::default() };
        c.habits.record("app", true);
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p), c);
        fs::write(&p, "{ broken").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        assert_eq!(fs::read_to_string(p.with_extension("bad.json")).unwrap(), "{ broken"); // Not lost.
        fs::write(&p, r#"{"notch":true,"motion":"Warp","idle":"Hide","habits":3,"load_net":true,"date":false}"#).unwrap(); // One odd word.
        let c = Config::load(&p);
        assert!(c.items.when(Thing::Network) == When::Always && !c.items.shows(Thing::Date));
        assert!(c.notch && c.idle == IdleMode::Hide && c.motion == Motion::Fluid);
        fs::write(&p, r#"{"notch":true,"scale_percent":9000,"hide_fullscreen":true}"#).unwrap();
        let c = Config::load(&p);
        assert!(!c.minimise_fullscreen && c.look == Look::Black && !c.mono && c.notch && c.items == Items::default() && c.weather() && c.hover && c.place.is_none() && c.sound && c.glow && c.devices && c.auto_update && c.low_battery == 20 && c.scale_percent == 150);
        assert!(c.theme.is_none() && c.source() == Source::Media && c.gap == 8 && c.motion == Motion::Fluid && c.hover_delay == 80);
        // Colours survive, and a damaged one costs nothing else.
        fs::write(&p, r##"{"notch":true,"theme":{"back":"#0B1020","accent":"oops","second":"#B28DFF"},"gap":900,"hover_delay":0,"keys":{"on":true,"map":{"Fly":{}}},"apps":7,"quiet":{"schedule":true}}"##).unwrap();
        let c = Config::load(&p);
        assert!(c.apps == Default::default() && c.keys == Default::default() && c.quiet.schedule && c.quiet.from == 1320);
        assert_eq!(c.theme, Some(Mix { back: Hex(0x0B1020), accent: Hex(0), second: Hex(0xB28DFF) }));
        assert!(c.notch && c.gap == 40 && c.hover_delay == 40 && c.source() == Source::Theme);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn dials_and_sources() {
        let mut c = Config::default();
        for d in Dial::ALL {
            let was = c.dial(d);
            c.turn(d, was);
            assert_eq!(c.dial(d), was, "{d:?} starts between two steps");
            let (min, max, _) = d.range();
            c.turn(d, 0);
            assert_eq!(c.dial(d), min);
            c.turn(d, u32::MAX);
            assert_eq!(c.dial(d), max, "{d:?}");
        }
        c.theme = Some(crate::core::theme::THEMES[0].1);
        for s in [Source::Theme, Source::Media, Source::Windows, Source::None, Source::Theme] {
            c.take_from(s);
            assert_eq!(c.source(), s);
        }
        c.mixes.push(crate::core::theme::THEMES[1].1);
        c.reset();
        assert_eq!(c, Config { mixes: c.mixes.clone(), ..Default::default() });
        assert_eq!(c.mixes.len(), 1);
    }
}
