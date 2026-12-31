use super::rank::Habits;
use super::weather::Place;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io, path::Path};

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub notch: bool,
    pub look: Look,
    pub dynamic_theme: bool,
    /// No colour at all: accents use the text colour.
    pub mono: bool,
    /// Solid background. Off: the lower edge fades to glass.
    pub true_black: bool,
    pub pixel_shift: bool,
    /// What the closed island shows while nothing is going on, with `date`, `weather` and
    /// `island_batteries`.
    pub time: bool,
    pub date: bool,
    /// Off also stops asking for it.
    pub weather: bool,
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
    /// Light around the played part of the media bar.
    pub glow: bool,
    /// Read the batteries of wireless devices.
    pub devices: bool,
    /// Keep batteries on the closed island.
    pub island_batteries: bool,
    /// Devices left off the closed island, by id.
    pub hidden_devices: BTreeSet<String>,
    pub connect_alerts: bool,
    /// Percentage for the low battery warning. 0 is off.
    pub low_battery: u8,
    /// Fetch and install new versions. Off: no connections at all.
    pub auto_update: bool,
    /// A version that did not run here, so it is not tried again.
    pub failed_update: String,
    pub scale_percent: u32,
    pub welcomed: bool,
    pub habits: Habits,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            notch: false,
            look: Look::Black,
            dynamic_theme: true,
            mono: false,
            true_black: true,
            pixel_shift: true,
            time: true,
            date: true,
            weather: true,
            place: None,
            fahrenheit: None,
            hover: true,
            idle: IdleMode::Dim,
            sound: true,
            volume: true,
            minimise_fullscreen: false,
            glow: true,
            devices: true,
            island_batteries: true,
            hidden_devices: BTreeSet::new(),
            connect_alerts: true,
            low_battery: 20,
            auto_update: true,
            failed_update: String::new(),
            scale_percent: 100,
            welcomed: false,
            habits: Habits::default(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let mut c: Self = fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        c.scale_percent = c.scale_percent.clamp(75, 150);
        c.low_battery = c.low_battery.min(50);
        c
    }
    /// Writes to a temporary file first, so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        fs::write(&p, r#"{"notch":true,"scale_percent":9000,"hide_fullscreen":true}"#).unwrap();
        let c = Config::load(&p);
        assert!(!c.minimise_fullscreen && c.look == Look::Black && !c.mono && c.notch && c.time && c.date && c.weather && c.hover && c.place.is_none() && c.sound && c.glow && c.devices && c.island_batteries && c.auto_update && c.low_battery == 20 && c.scale_percent == 150);
        fs::remove_dir_all(dir).unwrap();
    }
}
