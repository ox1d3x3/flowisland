//! Whether what covers the display is a game.
use serde::{Deserialize, Serialize};

/// When the island becomes a small view for playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gaming {
    Off,
    Games,
    /// In every app that covers the display.
    Any,
}

/// What covers the display of the island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cover {
    #[default]
    Nothing,
    App,
    Game,
}

impl Cover {
    pub fn plays(self, g: Gaming) -> bool {
        match g {
            Gaming::Off => false,
            Gaming::Games => self == Cover::Game,
            Gaming::Any => self != Cover::Nothing,
        }
    }
}

/// Where shops and launchers put games.
const PLACES: [&str; 14] = [
    "\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\",
    "\\hoyoplay\\games\\", "\\genshin impact\\", "\\wegameapps\\", "\\rockstar games\\", "\\battle.net games\\",
];
/// Not games, though they are in such a place or Windows takes them for one.
const OTHERS: [&str; 16] = [
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "vlc.exe", "mpc-hc64.exe", "mpv.exe", "potplayermini64.exe", "wallpaper32.exe", "wallpaper64.exe", "obs64.exe", "explorer.exe", "epicgameslauncher.exe", "riotclientux.exe",
];

/// `known` is what Windows itself has recognised as games so far.
pub fn is_game(path: &str, known: &[String]) -> bool {
    let p = path.replace('/', "\\").to_lowercase();
    let file = p.rsplit('\\').next().unwrap_or(&p);
    !OTHERS.contains(&file) && (PLACES.iter().any(|f| p.contains(f)) || known.iter().any(|k| k.replace('/', "\\").to_lowercase() == p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_games() {
        let known = ["D:/Play/Own Game/game.exe".to_string(), "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".into()];
        for p in ["E:\\SteamLibrary\\steamapps\\common\\Some Game\\bin\\game.exe", "C:\\Program Files\\Epic Games\\Thing\\a.exe", "d:\\play\\own game\\GAME.exe", "C:\\XboxGames\\X\\Content\\x.exe"] {
            assert!(is_game(p, &known), "{p}");
        }
        for p in ["C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", "C:\\Program Files\\VideoLAN\\VLC\\vlc.exe", "D:\\steamapps\\common\\wallpaper_engine\\wallpaper64.exe", "C:\\Windows\\System32\\notepad.exe", ""] {
            assert!(!is_game(p, &known), "{p}");
        }
        assert_eq!([Cover::Nothing, Cover::App, Cover::Game].map(|c| [Gaming::Off, Gaming::Games, Gaming::Any].map(|g| c.plays(g))), [[false; 3], [false, false, true], [false, true, true]]);
    }
}
