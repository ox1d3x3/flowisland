//! Which apps are using the microphone or the camera, and when to say so.
use std::collections::HashMap;

/// An app that opens the microphone again within this many seconds isn't news.
const AGAIN: f64 = 30.0;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Use {
    pub app: String,
    pub mic: bool,
    pub camera: bool,
}

impl Use {
    pub fn what(&self) -> &'static str {
        match (self.camera, self.mic) {
            (true, true) => "Camera and microphone",
            (true, false) => "Camera",
            _ => "Microphone",
        }
    }
}

/// One entry for each app, sorted by name.
pub fn combine(mic: Vec<String>, camera: Vec<String>) -> Vec<Use> {
    let mut v: Vec<Use> = Vec::new();
    for (app, is_mic) in mic.into_iter().map(|a| (a, true)).chain(camera.into_iter().map(|a| (a, false))) {
        let i = v.iter().position(|u| u.app == app).unwrap_or_else(|| {
            v.push(Use { app, ..Default::default() });
            v.len() - 1
        });
        if is_mic { v[i].mic = true } else { v[i].camera = true }
    }
    v.sort();
    v
}

#[derive(Default)]
pub struct Sensors {
    pub list: Vec<Use>,
    /// When each app was last seen with the microphone and the camera.
    seen: HashMap<String, (f64, f64)>,
    synced: bool,
}

impl Sensors {
    pub fn mic(&self) -> bool {
        self.list.iter().any(|u| u.mic)
    }

    pub fn camera(&self) -> bool {
        self.list.iter().any(|u| u.camera)
    }

    /// Takes what is in use now. Returns an app that just began, with what it began to use.
    pub fn sync(&mut self, list: Vec<Use>, now: f64) -> Option<Use> {
        // Those in use until now were seen until now.
        for u in &self.list {
            let s = self.seen.entry(u.app.clone()).or_insert((f64::MIN, f64::MIN));
            if u.mic { s.0 = now }
            if u.camera { s.1 = now }
        }
        let first = !std::mem::replace(&mut self.synced, true);
        self.list = list;
        let mut news: Vec<Use> = self.list.iter().filter_map(|u| {
            let s = self.seen.get(&u.app).copied().unwrap_or((f64::MIN, f64::MIN));
            let n = Use { app: u.app.clone(), mic: u.mic && now - s.0 > AGAIN, camera: u.camera && now - s.1 > AGAIN };
            (n.mic || n.camera).then_some(n)
        }).collect();
        // The camera matters most.
        news.sort_by_key(|u| !u.camera);
        news.into_iter().next().filter(|_| !first)
    }
}

/// "WindowsCamera" to "Windows Camera", for apps from the Store: "Microsoft.WindowsCamera_8wekyb3d8bbwe".
pub fn package_name(family: &str) -> String {
    let s = family.split('_').next().unwrap_or(family);
    let s: Vec<char> = s.rsplit('.').next().unwrap_or(s).chars().collect();
    let mut out = String::new();
    for (i, c) in s.iter().enumerate() {
        let new = i > 0 && c.is_uppercase() && (s[i - 1].is_lowercase() || s.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if new && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push(*c);
    }
    out
}

/// Windows keeps the path of other programs with '#' for each backslash.
pub fn program_path(key: &str) -> String {
    key.replace('#', "\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn says_who_began_once() {
        let mut x = Sensors::default();
        // Already in use when FlowIsland starts.
        assert_eq!(x.sync(combine(s(&["Recorder"]), vec![]), 0.0), None);
        assert!(x.mic() && !x.camera());
        let n = x.sync(combine(s(&["Recorder", "Zoom"]), s(&["Zoom"])), 5.0).unwrap();
        assert_eq!((n.app.as_str(), n.what()), ("Zoom", "Camera and microphone"));
        // The camera goes off and on again: soon after it isn't news, later it is.
        assert_eq!(x.sync(combine(s(&["Zoom"]), vec![]), 50.0), None);
        assert_eq!(x.sync(combine(s(&["Zoom"]), s(&["Zoom"])), 60.0), None);
        assert_eq!(x.sync(combine(s(&["Zoom"]), vec![]), 70.0), None);
        assert_eq!(x.sync(combine(s(&["Zoom"]), s(&["Zoom"])), 200.0).unwrap().what(), "Camera");
        assert_eq!(x.sync(vec![], 300.0), None);
        assert!(!x.mic() && !x.camera());
    }

    #[test]
    fn names() {
        assert_eq!(package_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Windows Camera");
        assert_eq!(package_name("MSTeams_8wekyb3d8bbwe"), "MS Teams");
        assert_eq!(package_name("5319275A.WhatsAppDesktop_cv1g1gvanyjgm"), "Whats App Desktop");
        assert_eq!(program_path("C:#Program Files#Zoom#bin#Zoom.exe"), "C:\\Program Files\\Zoom\\bin\\Zoom.exe");
    }
}
