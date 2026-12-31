//! Apps and parts of Windows that are being installed or brought up to date, for the bubble beside the island.

/// Who is at work, which also says where a click leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A file a browser is saving.
    Browser,
    FlowIsland,
    Store,
    Windows,
    /// Shows what it looks like.
    Sample,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub source: Source,
    /// How much is done, 0 to 1, where that is known.
    pub part: Option<f32>,
    /// Bytes so far, where nobody tells how many there will be.
    pub got: Option<u64>,
}

/// How something ended that didn't simply get done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Failed,
    /// Paused, called off, or nobody knows.
    Halted,
}

/// Seconds the bubble stays to say that all is done.
const THANKS: f64 = 2.6;
/// Longer for a file, which can be clicked.
const THANKS_FILE: f64 = 7.0;

#[derive(Default)]
pub struct Progress {
    pub list: Vec<Job>,
    /// How many of the same lot are through already, so that the percentage doesn't fall back.
    behind: usize,
    /// One of the lot failed.
    ill: bool,
    /// What the ring shows, which follows the truth softly.
    pub eased: f32,
    /// Everything ended, well or not, and until when to say so.
    done: Option<(bool, Job, f64)>,
}

impl Progress {
    /// Takes everything one source is at. `ends` names those that didn't end well.
    pub fn sync(&mut self, source: Source, now_on: Vec<Job>, ends: &[(String, End)], t: f64) {
        let gone: Vec<Job> = self.list.iter().filter(|j| j.source == source && !now_on.iter().any(|n| n.id == j.id)).cloned().collect();
        if self.list.is_empty() && !now_on.is_empty() {
            self.eased = 0.0;
            (self.behind, self.ill) = (0, false);
        }
        let end = |j: &Job| ends.iter().find(|e| e.0 == j.id).map(|e| e.1);
        self.behind += gone.iter().filter(|j| j.part.is_some() && end(j) != Some(End::Halted)).count();
        self.ill |= gone.iter().any(|j| end(j) == Some(End::Failed));
        self.list.retain(|j| j.source != source);
        for j in now_on {
            self.list.push(j);
        }
        if !self.list.is_empty() {
            self.done = None;
        } else if let Some(last) = gone.iter().rfind(|j| end(j) != Some(End::Halted)) {
            let long = if last.source == Source::Browser { THANKS_FILE } else { THANKS };
            self.done = Some((!self.ill, last.clone(), t + long));
        }
    }

    /// Forgets the thanks once they were seen.
    pub fn tidy(&mut self, t: f64) {
        if self.done.as_ref().is_some_and(|d| t >= d.2) {
            self.done = None;
        }
    }

    /// Takes up room beside the island.
    pub fn busy(&self) -> bool {
        !self.list.is_empty() || self.done.is_some()
    }

    pub fn shown(&self, t: f64) -> bool {
        !self.list.is_empty() || self.finished(t).is_some()
    }

    /// The file that has just arrived, to be named and clicked.
    pub fn arrived(&self) -> Option<&Job> {
        self.done.as_ref().filter(|d| d.0 && d.1.source == Source::Browser).map(|d| &d.1)
    }

    /// Whether it went well and the name of the last one, for a moment after everything ended.
    pub fn finished(&self, t: f64) -> Option<(bool, &Job)> {
        self.done.as_ref().filter(|d| t < d.2).map(|d| (d.0, &d.1))
    }

    pub fn deadline(&self, t: f64) -> Option<f64> {
        self.done.as_ref().map(|d| d.2).filter(|d| *d > t)
    }

    /// All together, or None while nobody tells how far it is.
    pub fn part(&self) -> Option<f32> {
        let known: Vec<f32> = self.list.iter().filter_map(|j| j.part).collect();
        (!known.is_empty()).then(|| (known.iter().sum::<f32>() + self.behind as f32) / (known.len() + self.behind) as f32)
    }

    /// Bytes so far, for the time that nobody tells how far it is.
    pub fn got(&self) -> Option<u64> {
        let known: Vec<u64> = self.list.iter().filter_map(|j| j.got).collect();
        (self.part().is_none() && !known.is_empty()).then(|| known.iter().sum())
    }

    /// The one to name, and how many others there are.
    pub fn first(&self) -> Option<(&Job, usize)> {
        let j = self.list.iter().max_by(|a, b| a.part.unwrap_or(-1.0).total_cmp(&b.part.unwrap_or(-1.0)))?;
        Some((j, self.list.len() - 1))
    }

    /// Lets the ring follow. True while it moves.
    pub fn ease(&mut self, dt: f32) -> bool {
        let to = if self.list.is_empty() && self.done.is_some() { 1.0 } else { self.part().unwrap_or(self.eased) };
        self.eased += (to - self.eased) * (1.0 - (-dt * 5.0).exp());
        if (to - self.eased).abs() < 0.002 {
            self.eased = to;
        }
        self.eased != to
    }
}

/// "Microsoft.WindowsCalculator_8wekyb3d8bbwe" in words, for apps that don't tell their name yet.
pub fn words(family: &str) -> String {
    let name = family.split('_').next().unwrap_or(family).rsplit('.').next().unwrap_or(family);
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, x) in c.iter().enumerate() {
        if i > 0 && x.is_uppercase() && (c[i - 1].is_lowercase() || c.get(i + 1).is_some_and(|n| n.is_lowercase())) {
            out.push(' ');
        }
        out.push(*x);
    }
    out
}

/// What Windows writes in its own log about an update.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Started(Job),
    /// Its id, and whether it went well.
    Ended(String, bool),
    /// The Store is at work, which has better news itself.
    Store,
}

/// Reads one entry of Windows' update log, given as XML.
pub fn event(xml: &str) -> Option<Event> {
    let number: u32 = between(xml, "<EventID", "</EventID>")?.rsplit('>').next()?.parse().ok()?;
    let field = |n: &str| ['\'', '"'].iter().find_map(|q| between(xml, &format!("<Data Name={q}{n}{q}>"), "</Data>")).map(plain);
    let title = field("updateTitle").unwrap_or_default();
    let id = field("updateGuid").unwrap_or_else(|| title.clone());
    // Apps from the Store carry their number there in front.
    let store = title.split_once('-').is_some_and(|(n, _)| n.len() == 12 && n.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase()));
    if store {
        return Some(Event::Store);
    }
    match number {
        // Virus definitions come several times a day and take seconds.
        43 | 44 if title.contains("KB2267602") => None,
        43 | 44 if title.is_empty() => Some(Event::Store),
        43 | 44 => Some(Event::Started(Job { id, name: title, source: Source::Windows, part: None, got: None })),
        19 | 20 => Some(Event::Ended(id, number == 19)),
        _ => None,
    }
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let rest = &s[s.find(a)? + a.len()..];
    Some(&rest[..rest.find(b)?])
}

fn plain(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, source: Source, part: Option<f32>) -> Job {
        Job { id: id.into(), name: id.to_uppercase(), source, part, got: None }
    }

    #[test]
    fn follows_several_and_says_when_done() {
        let mut p = Progress::default();
        assert!(!p.shown(0.0) && p.part().is_none());
        p.sync(Source::Store, vec![job("a", Source::Store, Some(0.2)), job("b", Source::Store, Some(0.6))], &[], 1.0);
        p.sync(Source::Windows, vec![job("c", Source::Windows, None)], &[], 1.0);
        assert!((p.part().unwrap() - 0.4).abs() < 1e-6 && p.first().unwrap().1 == 2 && p.first().unwrap().0.id == "b");
        assert!(p.ease(0.016) && p.eased > 0.0 && p.eased < 0.1);
        p.sync(Source::Store, vec![], &[], 2.0);
        assert!(p.shown(2.0) && p.finished(2.0).is_none() && p.part().is_none()); // Windows still works.
        p.sync(Source::Windows, vec![], &[("c".into(), End::Failed)], 3.0);
        assert_eq!(p.finished(3.0).map(|(w, j)| (w, j.name.as_str())), Some((false, "C")));
        (0..200).for_each(|_| { p.ease(0.016); });
        assert!(p.eased == 1.0 && p.deadline(3.0).is_some() && !p.shown(9.0) && p.deadline(9.0).is_none());
        // What gets done counts, and what is paused ends without thanks.
        p.sync(Source::Store, vec![job("a", Source::Store, Some(0.0)), job("b", Source::Store, Some(0.5))], &[], 9.0);
        p.sync(Source::Store, vec![job("b", Source::Store, Some(0.5))], &[], 9.0);
        assert_eq!(p.part(), Some(0.75));
        p.sync(Source::Store, vec![], &[("b".into(), End::Halted)], 9.0);
        assert!(!p.shown(9.0));
        // Nothing new says nothing.
        p.sync(Source::Windows, vec![], &[], 10.0);
        assert!(!p.shown(10.0));
        p.sync(Source::Sample, vec![job("d", Source::Sample, Some(0.1))], &[], 11.0);
        assert_eq!(p.eased, 0.0);
    }

    #[test]
    fn counts_what_a_browser_saves() {
        let mut p = Progress::default();
        let file = |id: &str, got| Job { got: Some(got), ..job(id, Source::Browser, None) };
        p.sync(Source::Browser, vec![file("a", 300), file("b", 50)], &[], 0.0);
        assert!(p.got() == Some(350) && p.part().is_none() && p.arrived().is_none());
        p.sync(Source::Store, vec![job("c", Source::Store, Some(0.5))], &[], 0.0);
        assert!(p.got().is_none() && p.part() == Some(0.5)); // A percentage says more.
        p.sync(Source::Store, vec![], &[], 1.0);
        p.sync(Source::Browser, vec![file("a", 400)], &[], 1.0);
        p.sync(Source::Browser, vec![], &[], 2.0);
        assert!(p.arrived().unwrap().id == "a" && p.shown(8.0) && !p.shown(9.5));
        p.sync(Source::Browser, vec![file("a", 1)], &[], 10.0);
        p.sync(Source::Browser, vec![], &[("a".into(), End::Halted)], 11.0);
        assert!(!p.shown(11.0) && p.arrived().is_none()); // Called off, or paused.
    }

    #[test]
    fn reads_windows_log() {
        let xml = |n: u32, title: &str| format!("<Event xmlns='x'><System><Provider Name='Microsoft-Windows-WindowsUpdateClient'/><EventID>{n}</EventID></System><EventData><Data Name='updateTitle'>{title}</Data><Data Name='updateGuid'>{{1-2}}</Data></EventData></Event>");
        assert_eq!(event(&xml(43, "Intel &amp; Co - Display - 31.0")), Some(Event::Started(Job { id: "{1-2}".into(), name: "Intel & Co - Display - 31.0".into(), source: Source::Windows, part: None, got: None })));
        assert_eq!(event(&xml(19, "Intel")), Some(Event::Ended("{1-2}".into(), true)));
        assert_eq!(event(&xml(20, "Intel")), Some(Event::Ended("{1-2}".into(), false)));
        assert_eq!(event(&xml(43, "9WZDNCRFHVN5-Microsoft.WindowsCalculator")), Some(Event::Store));
        assert_eq!(event(&xml(43, "Security Intelligence Update (KB2267602)")), None);
        assert!(event(&xml(7, "x")).is_none() && event("").is_none() && event("<EventID>43").is_none());
    }

    #[test]
    fn names_from_families() {
        assert_eq!(words("Microsoft.WindowsCalculator_8wekyb3d8bbwe"), "Windows Calculator");
        assert_eq!((words("SpotifyAB.SpotifyMusic_z"), words("5319275A.WhatsAppDesktop_c"), words("Microsoft.HEIFImageExtension")), ("Spotify Music".into(), "Whats App Desktop".into(), "HEIF Image Extension".into()));
    }
}
