//! Sound devices and levels, as shown on the volume card and the Sound page.
use super::device::Class;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub kind: Class,
    pub default: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    /// 0 to 1.
    pub at: f32,
    pub muted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppSound {
    pub pid: u32,
    pub name: String,
    pub level: Level,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    pub outputs: Vec<Endpoint>,
    pub inputs: Vec<Endpoint>,
    pub out: Option<Level>,
    pub mic: Option<Level>,
    pub apps: Vec<AppSound>,
}

/// An output and a microphone that belong together. Each is an id and a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub out: Option<(String, String)>,
    pub mic: Option<(String, String)>,
}

pub const MAX_PROFILES: usize = 6;

/// The device itself, or one of the same name: another port gives it another id.
fn known<'a>(all: &'a [Endpoint], want: &Option<(String, String)>) -> Option<&'a Endpoint> {
    let (id, name) = want.as_ref()?;
    all.iter().find(|e| e.id == *id).or_else(|| all.iter().find(|e| e.name == *name))
}

/// Which volume a slider or mute button belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Out,
    Mic,
    App(u32),
}

/// One line of the Sound page.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Heading(&'static str),
    /// Index into the profiles.
    Profile(usize),
    Slider(Channel),
    /// Index into outputs.
    Output(usize),
    /// Index into inputs.
    Input(usize),
}

impl Line {
    pub fn height(&self) -> f32 {
        match self {
            Line::Heading(_) => 30.0,
            Line::Slider(_) => 38.0,
            _ => 34.0,
        }
    }
}

impl Audio {
    pub fn output(&self) -> Option<&Endpoint> {
        self.outputs.iter().find(|e| e.default)
    }

    /// The output `by` places along, going round at the ends.
    pub fn step_output(&self, by: i32) -> Option<&Endpoint> {
        let n = self.outputs.len() as i32;
        let i = self.outputs.iter().position(|e| e.default)? as i32;
        (n > 1).then(|| &self.outputs[(i + by).rem_euclid(n) as usize])
    }

    /// Up to `max` outputs for the volume card, always with the one in use.
    pub fn few_outputs(&self, max: usize) -> Vec<&Endpoint> {
        let mut v: Vec<&Endpoint> = self.outputs.iter().take(max).collect();
        if let Some(e) = self.output().filter(|e| !v.iter().any(|x| x.default) && !e.id.is_empty()) {
            v.pop();
            v.push(e);
        }
        v
    }

    pub fn level(&self, c: Channel) -> Option<Level> {
        match c {
            Channel::Out => self.out,
            Channel::Mic => self.mic,
            Channel::App(p) => self.apps.iter().find(|a| a.pid == p).map(|a| a.level),
        }
    }

    pub fn level_mut(&mut self, c: Channel) -> Option<&mut Level> {
        match c {
            Channel::Out => self.out.as_mut(),
            Channel::Mic => self.mic.as_mut(),
            Channel::App(p) => self.apps.iter_mut().find(|a| a.pid == p).map(|a| &mut a.level),
        }
    }

    /// What is in use now, to come back to.
    pub fn profile(&self) -> Option<Profile> {
        let of = |v: &[Endpoint]| v.iter().find(|e| e.default && !e.id.is_empty()).map(|e| (e.id.clone(), e.name.clone()));
        let (out, mic) = (of(&self.outputs), of(&self.inputs));
        let name = out.as_ref().or(mic.as_ref())?.1.clone();
        Some(Profile { name, out, mic })
    }

    /// The devices of a profile that are connected: output, microphone.
    pub fn devices_of(&self, p: &Profile) -> (Option<&Endpoint>, Option<&Endpoint>) {
        (known(&self.outputs, &p.out), known(&self.inputs, &p.mic))
    }

    /// Whether all of a profile is in use.
    pub fn uses(&self, p: &Profile) -> bool {
        let (o, m) = self.devices_of(p);
        (o.is_some() || m.is_some()) && o.is_some() == p.out.is_some() && m.is_some() == p.mic.is_some() && o.into_iter().chain(m).all(|e| e.default)
    }

    /// The profile after the one in use, among those with something connected.
    pub fn next_profile(&self, all: &[Profile]) -> Option<usize> {
        let at = all.iter().position(|p| self.uses(p));
        let first = at.map_or(0, |i| i + 1);
        (first..first + all.len()).map(|i| i % all.len()).find(|i| Some(*i) != at && self.devices_of(&all[*i]) != (None, None))
    }

    pub fn lines(&self, profiles: &[Profile]) -> Vec<Line> {
        let mut v = vec![];
        if !profiles.is_empty() {
            v.push(Line::Heading("Profiles"));
            v.extend((0..profiles.len()).map(Line::Profile));
        }
        v.push(Line::Heading("Output"));
        v.extend(self.out.map(|_| Line::Slider(Channel::Out)));
        v.extend((0..self.outputs.len()).map(Line::Output));
        if !self.inputs.is_empty() {
            v.push(Line::Heading("Microphone"));
            v.extend(self.mic.map(|_| Line::Slider(Channel::Mic)));
            v.extend((0..self.inputs.len()).map(Line::Input));
        }
        if !self.apps.is_empty() {
            v.push(Line::Heading("Apps"));
            v.extend(self.apps.iter().map(|a| Line::Slider(Channel::App(a.pid))));
        }
        v
    }
}

/// "Headphones (Arctis Nova 7)" reads better as "Arctis Nova 7", and "Speakers (Realtek(R) Audio)" as "Speakers".
pub fn short_name(full: &str) -> &str {
    let Some((kind, rest)) = full.split_once(" (") else { return full };
    let inner = rest.strip_suffix(')').unwrap_or(rest);
    // Windows adds "3- " to a device it has seen on another port, and some drivers add the profile.
    let inner = inner.split_once("- ").filter(|p| !p.0.is_empty() && p.0.bytes().all(|b| b.is_ascii_digit())).map_or(inner, |p| p.1);
    let inner = inner.strip_suffix("( Stereo )").unwrap_or(inner).trim();
    let generic = ["realtek", "high definition audio", "usb audio device", "nvidia", "amd ", "intel"].iter().any(|g| inner.to_lowercase().contains(g));
    if generic || inner.is_empty() { kind } else { inner }
}

/// Whether a sound device and a wireless device are the same thing. Windows and the
/// receiver rarely agree on the exact name.
pub fn same_device(sound: &str, device: &str) -> bool {
    let (a, b) = (sound.to_lowercase(), device.to_lowercase());
    if a.contains(&b) || (a.len() > 4 && b.contains(&a)) {
        return true;
    }
    // At least two words in common, such as "arctis 7".
    let words: Vec<&str> = b.split_whitespace().filter(|w| !matches!(*w, "wireless" | "headset" | "gaming")).collect();
    a.split_whitespace().filter(|w| words.contains(w)).count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(short_name("Headphones (Arctis Nova 7)"), "Arctis Nova 7");
        assert_eq!(short_name("Speakers (Realtek(R) Audio)"), "Speakers");
        assert_eq!(short_name("DELL U2723QE (NVIDIA High Definition Audio)"), "DELL U2723QE");
        assert_eq!(short_name("Plain"), "Plain");
        assert_eq!(short_name("Headphones (Ear (2)( Stereo ))"), "Ear (2)");
        assert_eq!(short_name("Microphone (3- USB PnP Audio Device)"), "USB PnP Audio Device");
    }
    #[test]
    fn matching() {
        assert!(same_device("SteelSeries Arctis 7", "SteelSeries Arctis 7"));
        assert!(same_device("Arctis 7 Game", "SteelSeries Arctis 7"));
        assert!(same_device("WH-1000XM5 Stereo", "WH-1000XM5"));
        assert!(!same_device("Speakers", "WH-1000XM5"));
        assert!(!same_device("PRO X Wireless Gaming Headset", "Arctis Nova Wireless Headset"));
    }
    #[test]
    fn choosing_outputs() {
        let e = |id: &str, default| Endpoint { id: id.into(), default, ..Default::default() };
        let mut a = Audio { outputs: vec![e("a", false), e("b", false), e("c", true)], ..Default::default() };
        assert_eq!(a.step_output(1).unwrap().id, "a");
        assert_eq!(a.step_output(-1).unwrap().id, "b");
        let ids = |a: &Audio| a.few_outputs(2).iter().map(|e| e.id.clone()).collect::<String>();
        assert_eq!(ids(&a), "ac");
        a.outputs.truncate(2);
        assert!(a.step_output(1).is_none() && ids(&a) == "ab");
        assert!(Audio::default().few_outputs(3).is_empty());
    }
    #[test]
    fn page_lines_follow_what_exists() {
        let mut a = Audio::default();
        assert_eq!(a.lines(&[]), [Line::Heading("Output")]);
        a.outputs = vec![Endpoint::default(), Endpoint { default: true, id: "x".into(), ..Default::default() }];
        a.out = Some(Level { at: 0.5, muted: false });
        a.apps = vec![AppSound { pid: 7, ..Default::default() }];
        assert_eq!(a.lines(&[]).len(), 6);
        assert_eq!(a.output().unwrap().id, "x");
        a.level_mut(Channel::App(7)).unwrap().at = 0.3;
        assert_eq!(a.level(Channel::App(7)).unwrap().at, 0.3);
        assert!(a.level(Channel::Mic).is_none() && a.level_mut(Channel::App(8)).is_none());
    }
    #[test]
    fn profiles() {
        let e = |id: &str, name: &str, default| Endpoint { id: id.into(), name: name.into(), default, ..Default::default() };
        let mut a = Audio { outputs: vec![e("a", "Speakers", true), e("b", "Headset", false)], inputs: vec![e("m", "Webcam", true), e("n", "Headset", false)], ..Default::default() };
        let first = a.profile().unwrap();
        assert!(first.name == "Speakers" && a.uses(&first));
        let d = |id: &str, name: &str| Some((id.to_string(), name.to_string()));
        // On another port, so known by name only.
        let second = Profile { name: "Calls".into(), out: d("old", "Headset"), mic: d("n", "Headset") };
        let gone = Profile { name: "Gone".into(), out: d("x", "Ear"), mic: None };
        let all = [first.clone(), gone.clone(), second.clone()];
        assert_eq!(a.devices_of(&second).0.unwrap().id, "b");
        assert_eq!(a.next_profile(&all), Some(2)); // Past the one that isn't connected.
        a.outputs.iter_mut().chain(&mut a.inputs).for_each(|e| e.default ^= true);
        assert!(a.uses(&second) && !a.uses(&first) && !a.uses(&gone));
        assert_eq!(a.next_profile(&all), Some(0));
        assert_eq!((a.next_profile(&all[1..2]), a.next_profile(&all[2..]), a.next_profile(&[])), (None, None, None));
        // Without its microphone it is not all there, but can still be chosen.
        a.inputs.pop();
        assert!(!a.uses(&second) && a.devices_of(&second).0.is_some());
        assert!(Audio::default().profile().is_none() && a.lines(&all).len() == a.lines(&[]).len() + 4);
    }
}
