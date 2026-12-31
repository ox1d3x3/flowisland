//! Sound devices and levels, as shown on the Sound page.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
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

    pub fn lines(&self) -> Vec<Line> {
        let mut v = vec![Line::Heading("Output")];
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
    fn page_lines_follow_what_exists() {
        let mut a = Audio::default();
        assert_eq!(a.lines(), [Line::Heading("Output")]);
        a.outputs = vec![Endpoint::default(), Endpoint { default: true, id: "x".into(), ..Default::default() }];
        a.out = Some(Level { at: 0.5, muted: false });
        a.apps = vec![AppSound { pid: 7, ..Default::default() }];
        assert_eq!(a.lines().len(), 6);
        assert_eq!(a.output().unwrap().id, "x");
        a.level_mut(Channel::App(7)).unwrap().at = 0.3;
        assert_eq!(a.level(Channel::App(7)).unwrap().at, 0.3);
        assert!(a.level(Channel::Mic).is_none() && a.level_mut(Channel::App(8)).is_none());
    }
}
