//! What somebody types into the search: an app, a file, a window, a sum, something to do.
use super::panes::PANES;
use super::state::Image;
use super::units;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Of apps, windows and the like before the files come.
pub const MOST: usize = 7;
const FILES: usize = 6;
/// With one kind chosen.
const MANY: usize = 60;
/// Apps whose use is counted.
const COUNTED: usize = 60;
const LONGEST: usize = 200;
/// How long a result takes to come in or to move, and by how much each is behind the one above.
const COME: f64 = 0.16;
const BEHIND: f64 = 0.018;
/// Nobody reads a question faster.
const PAUSE: f64 = 0.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub name: String,
    /// What Windows opens it by.
    pub id: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    pub path: String,
    pub folder: bool,
}

impl File {
    /// Its name, and the folder it is in.
    pub fn parts(&self) -> (&str, &str) {
        let p = self.path.trim_end_matches('\\');
        p.rsplit_once('\\').map_or((p, ""), |(d, n)| (n, d))
    }
}

/// A window of another program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub id: isize,
    pub title: String,
    pub app: String,
    /// What its picture is found by.
    pub icon: String,
}

/// Things the island can do itself, by the names somebody may type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Todo {
    Settings,
    Clipboard,
    Calendar,
    Weather,
    Shelf,
    Pc,
    Lyrics,
    Quiet,
    Mic,
    StopTimer,
    Lock,
    Sleep,
    Restart,
    ShutDown,
    SignOut,
    EmptyBin,
    Displays,
    Brighter,
    Darker,
    NightLight,
}

impl Todo {
    const ALL: [(Todo, &'static str, &'static str); 20] = [
        (Todo::Settings, "FlowIsland settings", "options preferences"),
        (Todo::Clipboard, "Clipboard", "copied paste history"),
        (Todo::Calendar, "Calendar", "meetings dates"),
        (Todo::Weather, "Weather", "forecast rain"),
        (Todo::Shelf, "File shelf", "files"),
        (Todo::Pc, "This PC's load", "processor cpu gpu memory ram"),
        (Todo::Lyrics, "Lyrics", "words song"),
        (Todo::Quiet, "Quiet, or not any more", "dnd do not disturb silent"),
        (Todo::Mic, "Mute or unmute the microphone", "mic"),
        (Todo::StopTimer, "Cancel the timer", "stop timer"),
        (Todo::Lock, "Lock this PC", "screen"),
        (Todo::Sleep, "Sleep", "standby suspend"),
        (Todo::Restart, "Restart this PC", "reboot"),
        (Todo::ShutDown, "Shut down this PC", "shutdown turn off power"),
        (Todo::SignOut, "Sign out", "log off logout"),
        (Todo::EmptyBin, "Empty the Recycle Bin", "trash delete"),
        (Todo::Displays, "Displays", "monitor brightness contrast refresh rate hz hdr input"),
        (Todo::Brighter, "Brighter display", "brightness monitor"),
        (Todo::Darker, "Darker display", "brightness dim monitor"),
        (Todo::NightLight, "Night light on or off", "blue warm"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|t| t.0 == self).map_or("", |t| t.1)
    }

    /// Takes a second Enter, as work may be lost.
    pub fn grave(self) -> bool {
        matches!(self, Todo::Restart | Todo::ShutDown | Todo::SignOut | Todo::EmptyBin)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    App(App),
    File(File),
    Window(Window),
    /// A page of Windows' settings, by its place in the list.
    Pane(usize),
    /// Something copied earlier: its number and its first line.
    Clip(u64, String),
    /// As it is shown, and as it is copied.
    Sum(String, String),
    /// Seconds.
    Timer(f64),
    Do(Todo),
    Link(String),
    /// To be looked for on the web.
    Web(String),
    /// A command, as in Windows' own Run.
    Run(String),
}

impl Hit {
    /// What Enter does.
    pub fn does(&self) -> &'static str {
        match self {
            Hit::App(_) | Hit::File(_) | Hit::Pane(_) | Hit::Link(_) => "Open",
            Hit::Window(_) => "Switch",
            Hit::Clip(..) | Hit::Sum(..) => "Copy",
            Hit::Timer(_) => "Start",
            Hit::Do(_) => "Go",
            Hit::Web(_) => "Search",
            Hit::Run(_) => "Run",
        }
    }

    /// What Ctrl and Enter do.
    pub fn also(&self) -> Option<&'static str> {
        match self {
            Hit::App(_) | Hit::Run(_) => Some("As administrator"),
            Hit::File(_) => Some("Show in folder"),
            Hit::Window(_) => Some("Close window"),
            _ => None,
        }
    }

    /// What Ctrl and C copy.
    pub fn copies(&self) -> Option<&str> {
        match self {
            Hit::File(f) => Some(&f.path),
            Hit::Link(s) | Hit::Sum(_, s) => Some(s),
            _ => None,
        }
    }

    /// Whether this is the same thing, maybe under a new name.
    fn same(&self, o: &Hit) -> bool {
        match (self, o) {
            (Hit::Window(a), Hit::Window(b)) => a.id == b.id,
            (Hit::Sum(..), Hit::Sum(..)) | (Hit::Web(_), Hit::Web(_)) | (Hit::Run(_), Hit::Run(_)) | (Hit::Timer(_), Hit::Timer(_)) => true,
            _ => self == o,
        }
    }
}

/// Only one kind of result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    #[default]
    All,
    Apps,
    Files,
    Windows,
    Settings,
    Clips,
    Web,
}

impl Only {
    pub const ALL: [(Only, &'static str); 7] = [(Only::All, "All"), (Only::Apps, "Apps"), (Only::Files, "Files"), (Only::Windows, "Windows"), (Only::Settings, "Settings"), (Only::Clips, "Clipboard"), (Only::Web, "Web")];
}

/// Where the search opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    /// A bar of its own in the middle of the screen.
    #[default]
    Middle,
    Island,
}

/// Where a search on the web goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    #[default]
    Google,
    Bing,
    DuckDuckGo,
    Brave,
}

impl Engine {
    pub const ALL: [Engine; 4] = [Engine::Google, Engine::Bing, Engine::DuckDuckGo, Engine::Brave];

    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::Bing => "Bing",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Brave => "Brave",
        }
    }

    pub fn address(self, q: &str) -> String {
        let at = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        let mut s = String::from(at);
        for b in q.bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => s.push(b as char),
                b => s.push_str(&format!("%{b:02X}")),
            }
        }
        s
    }
}

/// How a result moves: when it came, where it was before, and since when it goes to its new place.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    born: f64,
    from: f32,
    moved: f64,
}

impl Way {
    /// How far it is in, 0 to 1, and its place in the list.
    pub fn at(&self, i: usize, now: f64) -> (f32, f32) {
        let ease = |t: f64| 1.0 - (1.0 - (t / COME).clamp(0.0, 1.0) as f32).powi(3);
        (ease(now - self.born), self.from + (i as f32 - self.from) * ease(now - self.moved))
    }
}

#[derive(Default)]
pub struct Search {
    pub text: String,
    /// Where the next letter goes, counted in letters.
    pub caret: usize,
    /// All of the text is marked, so the next letter replaces it.
    pub marked: bool,
    pub only: Only,
    /// What can't be done on this PC.
    pub without: Vec<Todo>,
    pub hits: Vec<Hit>,
    /// Beside `hits`.
    pub ways: Vec<Way>,
    /// Which one Enter takes.
    pub at: usize,
    /// Enter was pressed once on something grave.
    pub sure: bool,
    asked: f64,
    /// When the last key was typed: the caret blinks from there.
    pub since: f64,
    pub apps: Vec<App>,
    pub windows: Vec<Window>,
    /// The number and the first line of what was copied.
    pub clips: Vec<(u64, String)>,
    /// What was found for `found_for`.
    pub files: Vec<File>,
    pub found_for: String,
    /// Files are being looked for.
    pub busy: bool,
    /// By the id of an app, or the path of a file.
    pub icons: BTreeMap<String, Option<Arc<Image>>>,
}

impl Search {
    fn byte(&self, at: usize) -> usize {
        self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0)
    }

    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn set(&mut self, s: &str) {
        self.text = s.chars().filter(|c| !c.is_control()).take(LONGEST).collect();
        (self.caret, self.marked) = (self.len(), false);
    }

    /// Nothing is typed, and no kind of result is chosen.
    pub fn idle(&self) -> bool {
        self.text.is_empty() && self.only == Only::All
    }

    /// Starts afresh.
    pub fn clear(&mut self) {
        self.set("");
        (self.only, self.sure, self.busy) = Default::default();
        (self.hits, self.ways, self.files, self.at) = Default::default();
        self.found_for.clear();
    }

    pub fn add(&mut self, c: char) -> bool {
        if c.is_control() || (self.marked || self.text.is_empty()) && c == ' ' {
            return false;
        }
        if self.marked {
            self.set("");
        }
        let fits = self.len() < LONGEST;
        if fits {
            self.text.insert(self.byte(self.caret), c);
            self.caret += 1;
        }
        fits
    }

    /// Takes away the letter before the caret, or the word.
    pub fn back(&mut self, word: bool) {
        if self.marked {
            return self.set("");
        }
        let to = self.caret;
        self.left(word);
        let (a, b) = (self.byte(self.caret), self.byte(to));
        self.text.replace_range(a..b, "");
    }

    pub fn delete(&mut self, word: bool) {
        if self.marked {
            return self.set("");
        }
        let from = self.caret;
        self.right(word);
        let (a, b) = (self.byte(from), self.byte(self.caret));
        self.text.replace_range(a..b, "");
        self.caret = from;
    }

    pub fn left(&mut self, word: bool) {
        if std::mem::take(&mut self.marked) {
            return self.caret = 0;
        }
        let c: Vec<char> = self.text.chars().take(self.caret).collect();
        let mut i = c.len().saturating_sub(1);
        if word {
            while i > 0 && !(c[i - 1].is_whitespace() && !c[i].is_whitespace()) { i -= 1 }
        }
        self.caret = i;
    }

    pub fn right(&mut self, word: bool) {
        let c: Vec<char> = self.text.chars().collect();
        if std::mem::take(&mut self.marked) {
            return self.caret = c.len();
        }
        let mut i = (self.caret + 1).min(c.len());
        if word {
            while i < c.len() && !(c[i - 1].is_whitespace() && !c[i].is_whitespace()) { i += 1 }
        }
        self.caret = i;
    }

    /// To the beginning or the end.
    pub fn jump(&mut self, end: bool) {
        (self.caret, self.marked) = (if end { self.len() } else { 0 }, false);
    }

    pub fn mark(&mut self) {
        self.marked = !self.text.is_empty();
        self.caret = self.len();
    }

    pub fn step(&mut self, by: isize) {
        self.sure = false;
        if !self.hits.is_empty() {
            self.at = (self.at as isize + by).rem_euclid(self.hits.len() as isize) as usize;
        }
    }

    /// Whether something grave may be done: asked for twice, and not by a double click.
    pub fn agree(&mut self, i: usize, now: f64) -> bool {
        if self.sure && i == self.at {
            return now - self.asked > PAUSE;
        }
        (self.at, self.sure, self.asked) = (i, true, now);
        false
    }

    /// The next kind of result, or the one before.
    pub fn turn(&mut self, by: isize) {
        let all = Only::ALL;
        let i = all.iter().position(|o| o.0 == self.only).unwrap_or(0) as isize;
        self.only = all[(i + by).rem_euclid(all.len() as isize) as usize].0;
    }

    /// What is missing of the first result's name, where the text is how it begins.
    pub fn rest(&self) -> Option<String> {
        let (Some(h), true) = (self.hits.get(self.at), self.caret == self.len() && !self.marked) else { return None };
        let whole = match h {
            Hit::App(a) => a.name.as_str(),
            Hit::File(f) if path(&self.text) => f.path.as_str(),
            Hit::File(f) => f.parts().0,
            Hit::Window(w) => &w.app,
            Hit::Pane(i) => PANES[*i].1,
            Hit::Do(t) => t.name(),
            _ => return None,
        };
        let mut w = whole.chars();
        for c in self.text.chars() {
            if !w.next()?.to_lowercase().eq(c.to_lowercase()) {
                return None;
            }
        }
        let mut s: String = w.collect();
        if matches!(h, Hit::File(f) if f.folder && path(&self.text)) {
            s.push('\\');
        }
        Some(s).filter(|s| !s.is_empty() && !self.text.is_empty())
    }

    /// Takes over what is missing. Returns whether there was any.
    pub fn complete(&mut self) -> bool {
        let Some(s) = self.rest() else { return false };
        self.set(&format!("{}{s}", self.text));
        true
    }

    /// What to look for among the files now, if anything.
    pub fn wants_files(&self) -> Option<&str> {
        let q = self.text.trim();
        let q = if path(q) { self.text.trim_start() } else { q };
        (matches!(self.only, Only::All | Only::Files) && !q.starts_with(['>', '?']) && (q.chars().count() > 1)).then_some(q)
    }

    /// Everything is where it belongs, for pictures.
    pub fn settle(&mut self) {
        self.ways.clear();
    }

    /// Files take a while, which is worth a sign.
    pub fn slow(&self, now: f64) -> bool {
        self.busy && (0.2..20.0).contains(&(now - self.since))
    }

    /// Something is on its way in, or to another place.
    pub fn moving(&self, now: f64) -> bool {
        self.ways.iter().any(|w| now - w.born < COME || now - w.moved < COME)
    }

    /// Looks again. `used` tells how often each app was opened from here. What was chosen stays
    /// chosen if only the results are newer than the text.
    pub fn look(&mut self, used: &BTreeMap<String, u32>, typed: bool, now: f64) {
        let old = std::mem::take(&mut self.hits);
        let chosen = old.get(self.at).filter(|_| !typed).cloned();
        self.sure &= !typed;
        self.hits = self.find(used);
        let still = chosen.and_then(|c| self.hits.iter().position(|h| h.same(&c)));
        self.sure &= still.is_some(); // The answer was meant for that one only.
        self.at = still.unwrap_or(0);
        let before = std::mem::take(&mut self.ways);
        let mut new = 0;
        self.ways = self.hits.iter().enumerate().map(|(i, h)| match old.iter().position(|o| o.same(h)).and_then(|j| Some((j, before.get(j)?))) {
            Some((j, w)) if i == j => *w,
            Some((j, w)) => Way { born: w.born, from: w.at(j, now).1, moved: now },
            None => {
                new += 1;
                Way { born: now + BEHIND * (new - 1).min(8) as f64, from: i as f32, moved: f64::MIN }
            }
        }).collect();
    }

    fn find(&self, used: &BTreeMap<String, u32>) -> Vec<Hit> {
        let q = self.text.trim();
        let only = self.only;
        let often = |a: &App| used.get(&a.id).copied().unwrap_or(0);
        let wants = |o: Only| only == Only::All || only == o;
        if q.is_empty() {
            let mut apps: Vec<&App> = if wants(Only::Apps) { self.apps.iter().filter(|a| only == Only::Apps || often(a) > 0).collect() } else { vec![] };
            apps.sort_by_key(|a| std::cmp::Reverse(often(a)));
            let mut v: Vec<Hit> = apps.into_iter().take(if only == Only::All { 5 } else { 400 }).cloned().map(Hit::App).collect();
            if wants(Only::Windows) {
                v.extend(self.windows.iter().take(if only == Only::All { 4 } else { MANY }).cloned().map(Hit::Window));
            }
            match only {
                Only::Settings => v.extend((0..PANES.len()).map(Hit::Pane)),
                Only::Clips => v.extend(self.clips.iter().map(|c| Hit::Clip(c.0, c.1.clone()))),
                _ => {}
            }
            return v;
        }
        if let Some(c) = q.strip_prefix('>') {
            let c = c.trim();
            return if c.is_empty() { vec![] } else { vec![Hit::Run(c.into())] };
        }
        if let Some(c) = q.strip_prefix('?') {
            let c = c.trim();
            return if c.is_empty() { vec![] } else { vec![Hit::Web(c.into())] };
        }
        if path(q) {
            return if wants(Only::Files) && path(&self.found_for) { self.files.iter().take(MANY).cloned().map(Hit::File).collect() } else { vec![] };
        }
        let mut out = vec![];
        if only == Only::All {
            if let Some(s) = timer(q) {
                out.push(Hit::Timer(s));
            } else if let Some(v) = sum(q) {
                let s = number(v);
                out.push(Hit::Sum(grouped(&s), s));
            }
            if let Some(s) = units::base(q) {
                out.push(Hit::Sum(s.clone(), s));
            } else if let Some((v, u)) = units::turn(q) {
                let s = number(rounded(v));
                out.push(Hit::Sum(format!("{} {u}", grouped(&s)), s));
            }
        }
        if let (Some(l), true) = (link(q), wants(Only::Web)) {
            out.push(Hit::Link(l));
        }
        let mut all: Vec<(i32, Hit)> = vec![];
        let q = &plain(q)[..];
        if wants(Only::Apps) {
            for a in &self.apps {
                if let Some(r) = rank(q, &a.name) {
                    // Use counts, but never more than a much better name.
                    let n = often(a);
                    all.push((r + if n > 0 { 8 + n.min(24) as i32 } else { 0 }, Hit::App(a.clone())));
                }
            }
        }
        let by = |name: &str, also: &str| rank(q, name).or_else(|| words(q, also).map(|r| r - 20));
        if only == Only::All {
            all.extend(Todo::ALL.iter().filter(|t| !self.without.contains(&t.0)).filter_map(|t| Some((by(t.1, t.2)? - 6, Hit::Do(t.0)))));
        }
        if wants(Only::Windows) {
            for w in &self.windows {
                if let Some(r) = rank(q, &w.app).max(rank(q, &w.title).map(|r| r - 4)) {
                    all.push((r + 2, Hit::Window(w.clone())));
                }
            }
        }
        if wants(Only::Settings) {
            all.extend(PANES.iter().enumerate().filter_map(|(i, p)| Some((by(p.1, p.2)? - 8, Hit::Pane(i)))));
        }
        if wants(Only::Clips) && (only == Only::Clips || q.len() > 2) {
            for (id, s) in &self.clips {
                if let Some(r) = rank(q, s) {
                    all.push((r.min(60) - 30, Hit::Clip(*id, s.clone())));
                }
            }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.0)); // Keeps the order of names where they are equal.
        let room = if only == Only::All { MOST.saturating_sub(out.len()) } else { MANY };
        out.extend(all.into_iter().map(|h| h.1).take(room));
        if wants(Only::Files) {
            // Those found for a shorter text stand in until the new ones are there.
            let mut files: Vec<(i32, &File)> = self.files.iter().filter_map(|f| Some((rank(q, f.parts().0).or_else(|| loose(q, f.parts().0))? + f.folder as i32 * 2, f))).collect();
            files.sort_by_key(|f| std::cmp::Reverse(f.0));
            out.extend(files.into_iter().take(if only == Only::All { FILES } else { MANY }).map(|f| Hit::File(f.1.clone())));
        }
        if wants(Only::Web) {
            out.push(Hit::Web(self.text.trim().into()));
        }
        out
    }
}

/// Typed as the way to a file: `C:\`, `~\`, `%temp%` or `\\server`.
pub fn path(q: &str) -> bool {
    let b = q.as_bytes();
    b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' || q.starts_with("~\\") || q.starts_with("\\\\") || q.starts_with('%') && q[1..].contains('%')
}

/// An address on the web, made complete.
fn link(q: &str) -> Option<String> {
    if q.contains(char::is_whitespace) {
        return None;
    }
    let low = q.to_lowercase();
    if low.strip_prefix("https://").or(low.strip_prefix("http://")).is_some_and(|r| !r.is_empty()) {
        return Some(q.into());
    }
    let host = low.split(['/', '?', '#']).next()?;
    let (name, port) = host.split_once(':').map_or((host, None), |(h, p)| (h, Some(p)));
    if port.is_some_and(|p| p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    if name == "localhost" {
        return Some(format!("http://{q}"));
    }
    const ENDS: &str = " com net org io dev app edu gov info co uk au us ca nz ie de fr it es nl be ch at se no dk fi pl pt jp cn kr in bd pk sg hk tw ru ua br mx za ae eu me tv gg ai xyz tech online site store shop blog cloud news wiki ";
    let (site, end) = name.rsplit_once('.')?;
    let fine = !site.is_empty() && site.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-')) && site.chars().any(char::is_alphabetic);
    (fine && ENDS.contains(&format!(" {end} "))).then(|| format!("https://{q}"))
}

/// Six digits are enough for a measure.
fn rounded(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() || v.fract() == 0.0 {
        return v;
    }
    let k = 10f64.powi((5 - v.abs().log10().floor() as i32).max(2));
    (v * k).round() / k
}

/// How well what was typed fits one of these other words.
fn words(q: &[char], also: &str) -> Option<i32> {
    if q.len() < 3 {
        return None;
    }
    let all = plain(also);
    let begins = |w: &[char]| all.windows(w.len()).enumerate().any(|(i, x)| x == w && (i == 0 || all[i - 1] == ' '));
    begins(q).then_some(60)
}

/// The best of very many files.
pub fn pick(all: &[File], q: &str, most: usize) -> Vec<File> {
    let q = plain(q.trim());
    let mut v: Vec<(i32, &File)> = all.iter().filter_map(|f| Some((rank(&q, f.parts().0).or_else(|| loose(&q, f.parts().0))?, f))).collect();
    v.sort_by_key(|f| std::cmp::Reverse(f.0));
    v.into_iter().take(most).map(|f| f.1.clone()).collect()
}

/// Every typed word is somewhere in the name.
fn loose(q: &[char], name: &str) -> Option<i32> {
    let n = plain(name);
    q.split(|c| c.is_whitespace()).filter(|w| !w.is_empty()).all(|w| n.windows(w.len()).any(|x| x == w)).then_some(10)
}

/// What `ms-settings:` calls a page of Windows' settings, and its name.
pub fn pane(i: usize) -> (&'static str, &'static str) {
    (PANES[i].0, PANES[i].1)
}

/// Counts an app as opened, and forgets the least used ones.
pub fn count(used: &mut BTreeMap<String, u32>, id: &str) {
    let n = used.entry(id.into()).or_default();
    *n = n.saturating_add(1);
    if *n > 1000 {
        used.values_mut().for_each(|n| *n /= 2);
    }
    while used.len() > COUNTED {
        let Some(least) = used.iter().filter(|u| u.0 != id).min_by_key(|u| u.1).map(|u| u.0.clone()) else { break };
        used.remove(&least);
    }
}

fn plain(s: &str) -> Vec<char> {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }).collect()
}

/// How well a name fits what was typed, which has gone through `plain`. None if it doesn't.
fn rank(q: &[char], name: &str) -> Option<i32> {
    let n = plain(name);
    if q.is_empty() || n.is_empty() {
        return None;
    }
    let short = -((n.len() as i32 - q.len() as i32).clamp(0, 20) / 4);
    let word = |i: usize| i == 0 || !n[i - 1].is_alphanumeric();
    if n == q {
        return Some(100);
    }
    if n.starts_with(q) {
        return Some(80 + short);
    }
    let found: Vec<usize> = n.windows(q.len()).enumerate().filter(|w| w.1 == q).map(|w| w.0).collect();
    if found.iter().any(|i| word(*i)) {
        return Some(65 + short);
    }
    // "vsc" for Visual Studio Code.
    let first: Vec<char> = (0..n.len()).filter(|i| n[*i].is_alphanumeric() && word(*i)).map(|i| n[i]).collect();
    let letters: Vec<char> = q.iter().copied().filter(|c| !c.is_whitespace()).collect();
    if letters.len() > 1 && first.starts_with(&letters) {
        return Some(60 + short);
    }
    // Each typed word begins one of the name.
    let words: Vec<&[char]> = q.split(|c| c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    if words.len() > 1 && words.iter().all(|w| n.windows(w.len()).enumerate().any(|(i, x)| x == *w && word(i))) {
        return Some(55 + short);
    }
    if !found.is_empty() && q.len() > 1 {
        return Some(40 + short);
    }
    // Letters left out, as in "ntepad".
    if letters.len() > 3 && n[0] == letters[0] {
        let mut at = n.iter();
        if letters.iter().all(|c| at.any(|x| x == c)) && n.len() < letters.len() * 2 + 2 {
            return Some(15 + short);
        }
    }
    None
}

/// "10 min", "timer 1h 30", "90s", "1:30 timer". A number alone is no timer.
fn timer(q: &str) -> Option<f64> {
    let q = q.to_lowercase();
    let mut named = false;
    let (mut total, mut last, mut any) = (0.0, 0.0, false);
    let mut rest = String::new();
    for w in q.split_whitespace() {
        if ["timer", "for", "in", "countdown"].contains(&w) { named |= w == "timer" || w == "countdown"; } else { rest.push_str(w); rest.push(' ') }
    }
    let c: Vec<char> = rest.trim().chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_whitespace() { i += 1; continue }
        let from = i;
        while i < c.len() && (c[i].is_ascii_digit() || matches!(c[i], '.' | ':' | ',')) { i += 1 }
        if from == i { return None }
        let n: String = c[from..i].iter().collect::<String>().replace(',', ".");
        while i < c.len() && c[i].is_whitespace() { i += 1 }
        let from = i;
        while i < c.len() && c[i].is_alphabetic() { i += 1 }
        let unit: String = c[from..i].iter().collect();
        if let Some((m, s)) = n.split_once(':') {
            if any || !unit.is_empty() || s.len() != 2 { return None }
            (total, any) = (m.parse::<u32>().ok()? as f64 * 60.0 + s.parse::<u32>().ok().filter(|s| *s < 60)? as f64, true);
            continue;
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            // "1h 30", and "timer 10".
            "" if last == 3600.0 || named && !any => 60.0,
            _ => return None,
        };
        named |= !unit.is_empty();
        total += n.parse::<f64>().ok()? * k;
        (last, any) = (k, true);
    }
    (any && named && (1.0..=86_400.0).contains(&total)).then_some(total.round())
}

/// Works out a sum. None for what is none, such as a number alone.
pub fn sum(q: &str) -> Option<f64> {
    let low = q.trim().trim_end_matches('=').to_lowercase().replace(" of ", " * ").replace("plus", "+").replace("minus", "-").replace("times", "*");
    let mut c: Vec<char> = vec![];
    let all: Vec<char> = low.chars().filter(|c| !c.is_whitespace() && *c != '_').collect();
    for (i, x) in all.iter().enumerate() {
        match x {
            // Thousands in "1,250", and otherwise the decimals of most of Europe.
            ',' => {
                let after = all[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                let before = i > 0 && all[i - 1].is_ascii_digit();
                if !(before && after == 3) { c.push('.') }
            }
            '×' | '·' => c.push('*'),
            'x' if i > 0 && all.get(i + 1).is_some_and(|n| n.is_ascii_digit() || *n == '(') => c.push('*'),
            '÷' | ':' => c.push('/'),
            '−' | '–' => c.push('-'),
            '²' => c.extend(['^', '2']),
            x => c.push(*x),
        }
    }
    let mut p = Parser { c: &c, i: 0, did: false, deep: 0 };
    let v = p.add()?;
    (p.i == c.len() && p.did && v.is_finite()).then_some(v)
}

struct Parser<'a> {
    c: &'a [char],
    i: usize,
    /// There was something to work out.
    did: bool,
    deep: u8,
}

impl Parser<'_> {
    fn eat(&mut self, c: char) -> bool {
        let yes = self.c.get(self.i) == Some(&c);
        self.i += yes as usize;
        yes
    }

    fn add(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 40 {
            return None;
        }
        let mut v = self.times()?.0;
        loop {
            let s = if self.eat('+') { 1.0 } else if self.eat('-') { -1.0 } else { break };
            self.did = true;
            // "80 + 20%" is 96, as on every pocket calculator.
            let (b, percent) = self.times()?;
            v += s * if percent { v * b } else { b };
        }
        self.deep -= 1;
        Some(v)
    }

    /// And whether it is a percentage alone.
    fn times(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut percent) = self.sign()?;
        loop {
            if self.eat('*') {
                v *= self.sign()?.0;
            } else if self.eat('/') {
                v /= self.sign()?.0;
            } else if self.c.get(self.i) == Some(&'(') {
                v *= self.sign()?.0;
            } else {
                break;
            }
            (self.did, percent) = (true, false);
        }
        Some((v, percent))
    }

    fn sign(&mut self) -> Option<(f64, bool)> {
        let (mut s, mut n) = (1.0, 0);
        while let Some(c @ ('-' | '+')) = self.c.get(self.i) {
            s *= if *c == '-' { -1.0 } else { 1.0 };
            (self.i, n) = (self.i + 1, n + 1);
            if n > 4 { return None }
        }
        let (v, p) = self.power()?;
        Some((s * v, p))
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        let mut v = self.one()?;
        if self.eat('^') {
            self.did = true;
            self.deep += 1;
            if self.deep > 40 { return None }
            v = v.powf(self.sign()?.0);
            self.deep -= 1;
        }
        let mut percent = false;
        while self.eat('%') {
            (v, percent, self.did) = (v / 100.0, true, true);
        }
        Some((v, percent))
    }

    fn one(&mut self) -> Option<f64> {
        if self.eat('(') {
            let v = self.add()?;
            return self.eat(')').then_some(v).or((self.i == self.c.len()).then_some(v)); // Still being typed.
        }
        if self.eat('√') {
            self.did = true;
            return Some(self.one()?.sqrt());
        }
        let from = self.i;
        while self.c.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.') { self.i += 1 }
        if self.i > from {
            return self.c[from..self.i].iter().collect::<String>().parse().ok();
        }
        while self.c.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) { self.i += 1 }
        match self.c[from..self.i].iter().collect::<String>().as_str() {
            "pi" => Some(std::f64::consts::PI),
            "sqrt" if self.c.get(self.i) == Some(&'(') => {
                self.did = true;
                Some(self.one()?.sqrt())
            }
            _ => None,
        }
    }
}

/// Without the tail that binary fractions leave, as in 0.1 + 0.2.
fn number(v: f64) -> String {
    if v != 0.0 && !(1e-6..1e15).contains(&v.abs()) {
        return format!("{v:.8e}").replace("e", "E").replace(".00000000", "");
    }
    let whole = (v.abs().log10().floor().max(0.0)) as usize + 1;
    let s = format!("{v:.*}", 14usize.saturating_sub(whole).min(10));
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.into() }
}

fn grouped(s: &str) -> String {
    if s.contains('E') {
        return s.into();
    }
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |s| ("-", s));
    let (w, f) = s.split_once('.').map_or((s, None), |(w, f)| (w, Some(f)));
    let mut out = String::from(sign);
    for (i, c) in w.chars().enumerate() {
        if i > 0 && (w.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    f.map_or(out.clone(), |f| format!("{out}.{f}"))
}

/// "1 h 30 min".
pub fn spell(s: f64) -> String {
    let s = s as u64;
    [(s / 3600, "h"), (s / 60 % 60, "min"), (s % 60, "s")].iter().filter(|p| p.0 > 0).map(|p| format!("{} {}", p.0, p.1)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_twice_before_something_grave() {
        let mut s = Search { hits: vec![Hit::Do(Todo::Sleep), Hit::Do(Todo::Restart)], ..Default::default() };
        assert!(!s.agree(1, 10.0));
        assert!(!s.agree(1, 10.2), "a double click");
        assert!(s.agree(1, 11.0));
        s.step(1);
        assert!(!s.agree(1, 12.0), "asked again after another was chosen");
        // The list changes and it is gone.
        s.look(&BTreeMap::new(), false, 13.0);
        assert!(!s.sure);
    }

    #[test]
    fn works_out_sums() {
        for (q, a) in [
            ("2+2", "4"), ("0.1 + 0.2", "0.3"), ("12*3.5", "42"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("2^3^2", "512"), ("-2^2", "-4"), ("15% of 80", "12"), ("80+20%", "96"), ("80-25%", "60"),
            ("1,250 * 2", "2500"), ("1,5*2", "3"), ("10/4", "2.5"), ("3 x 4", "12"), ("sqrt(16)+1", "5"), ("2(3+4)", "14"), ("2 * pi", "6.2831853072"), ("7 / 3 =", "2.3333333333"), ("(2+3", "5"),
            ("10^20*3", "3E20"), ("5-5", "0"), ("200*10%", "20"), ("12²", "144"), ("1/3*3", "1"), ("999999*999999", "999998000001"),
        ] {
            assert_eq!(sum(q).map(number).as_deref(), Some(a), "{q}");
        }
        for q in ["42", "", "notepad", "1/0", "2+", "c++", "3d", "7-zip", "-5", "x", "1.2.3+1", "2**3", "pi"] {
            assert_eq!(sum(q), None, "{q}");
        }
        assert_eq!(sum(&"(".repeat(5000)), None);
        assert_eq!((grouped("1234567.25"), grouped("-999"), grouped("1000")), ("1,234,567.25".into(), "-999".into(), "1,000".into()));
    }

    #[test]
    fn hears_timers() {
        for (q, s) in [("10 min", 600.0), ("timer 10", 600.0), ("10 timer", 600.0), ("1h 30", 5400.0), ("1h30m", 5400.0), ("90s", 90.0), ("timer 1:30", 90.0), ("1.5 hours", 5400.0), ("timer for 20 minutes", 1200.0), ("2 min 30 sec", 150.0)] {
            assert_eq!(timer(q), Some(s), "{q}");
        }
        for q in ["10", "1:30", "timer", "min", "10 apples", "timer 0", "400 h", "ten min", "5 m x"] {
            assert_eq!(timer(q), None, "{q}");
        }
        assert_eq!((spell(5400.0), spell(90.0), spell(600.0)), ("1 h 30 min".into(), "1 min 30 s".into(), "10 min".into()));
    }

    fn apps(names: &[&str]) -> Search {
        Search { apps: names.iter().map(|n| App { name: n.to_string(), id: format!("id-{n}") }).collect(), ..Default::default() }
    }

    fn names(s: &mut Search, q: &str, used: &BTreeMap<String, u32>) -> Vec<String> {
        s.set(q);
        s.look(used, true, 0.0);
        s.hits.iter().filter_map(|h| Some(match h {
            Hit::App(a) => a.name.clone(),
            Hit::Sum(s, _) => format!("={s}"),
            Hit::Timer(t) => spell(*t),
            Hit::Do(t) => t.name().into(),
            Hit::File(f) => f.path.clone(),
            Hit::Window(w) => w.title.clone(),
            Hit::Pane(i) => format!("@{}", PANES[*i].0),
            Hit::Clip(_, s) => s.clone(),
            Hit::Link(s) => s.clone(),
            Hit::Run(s) => format!(">{s}"),
            Hit::Web(_) => return None,
        })).collect()
    }

    #[test]
    fn finds_apps() {
        let mut s = apps(&["Calculator", "Notepad", "Notepad++", "Visual Studio Code", "Visual Studio Installer", "Word", "WordPad", "Café Player", "7-Zip File Manager", "Photos"]);
        let mut used = BTreeMap::new();
        assert_eq!(names(&mut s, "note", &used), ["Notepad", "Notepad++"]);
        assert_eq!(names(&mut s, "vsc", &used), ["Visual Studio Code"]);
        assert_eq!(names(&mut s, "code", &used), ["Visual Studio Code"]);
        assert_eq!(names(&mut s, "studio inst", &used), ["Visual Studio Installer"]);
        assert_eq!(names(&mut s, "cafe", &used), ["Café Player"]);
        assert_eq!(names(&mut s, "ntpad", &used), ["Notepad", "Notepad++"]);
        assert_eq!(names(&mut s, "7-zip", &used), ["7-Zip File Manager"]);
        assert_eq!(names(&mut s, "word", &used)[..2], ["Word", "WordPad"]);
        assert_eq!(names(&mut s, "12*12", &used), ["=144"]);
        assert_eq!(names(&mut s, "5 min", &used), ["5 min"]);
        assert_eq!(names(&mut s, "cal", &used), ["Calculator", "Calendar"]);
        assert_eq!(names(&mut s, "qqqq", &used), [""; 0]);
        // What is used often comes first, but not before the exact name.
        (0..30).for_each(|_| count(&mut used, "id-WordPad"));
        count(&mut used, "id-Calculator");
        assert_eq!(names(&mut s, "wor", &used)[0], "WordPad");
        assert_eq!(names(&mut s, "cal", &used)[0], "Calculator");
        assert_eq!(names(&mut s, "", &used), ["WordPad", "Calculator"]);
    }

    #[test]
    fn finds_everything_else() {
        let mut s = apps(&["Sound Recorder", "Paint"]);
        let used = BTreeMap::new();
        let f = |p: &str, folder| File { path: p.into(), folder };
        s.files = vec![f("C:\\Users\\me\\Documents\\Tax report 2026.pdf", false), f("C:\\Users\\me\\report", true), f("C:\\x\\quarterly_report.docx", false)];
        s.windows = vec![Window { id: 7, title: "Inbox".into(), app: "Mail".into(), ..Default::default() }];
        s.clips = vec![(3, "the sound of it".into())];
        assert_eq!(names(&mut s, "report", &used), ["C:\\Users\\me\\report", "C:\\Users\\me\\Documents\\Tax report 2026.pdf", "C:\\x\\quarterly_report.docx"]);
        assert_eq!(names(&mut s, "2026 tax", &used), ["C:\\Users\\me\\Documents\\Tax report 2026.pdf"]);
        assert_eq!(names(&mut s, "mail", &used), ["Inbox"]);
        assert_eq!(names(&mut s, "sound", &used), ["@sound", "Sound Recorder", "the sound of it"]);
        assert_eq!(names(&mut s, "hertz", &used), ["@display-advanced"]);
        assert_eq!(names(&mut s, "reboot", &used), ["Restart this PC"]);
        assert!(names(&mut s, "night", &used).contains(&"Night light on or off".into()));
        s.without = vec![Todo::NightLight];
        assert!(!names(&mut s, "night", &used).contains(&"Night light on or off".into()));
        assert_eq!(names(&mut s, "10 km in miles", &used), ["=6.21371 mi"]);
        assert_eq!(names(&mut s, "255 in hex", &used), ["=0xFF"]);
        assert_eq!(names(&mut s, "github.com/ox1d3x3", &used), ["https://github.com/ox1d3x3"]);
        assert_eq!(names(&mut s, "> ipconfig /all", &used), [">ipconfig /all"]);
        assert_eq!(names(&mut s, "? 12*12", &used), [""; 0]);
        assert_eq!(s.hits, [Hit::Web("12*12".into())]);
        assert_eq!(names(&mut s, "", &used), ["Inbox"]);
        s.only = Only::Settings;
        assert_eq!(names(&mut s, "sound", &used)[0], "@sound");
        assert!(names(&mut s, "", &used).len() == PANES.len() && s.wants_files().is_none());
        s.only = Only::Files;
        s.files = vec![f("C:\\Users", true)];
        s.found_for = "c:\\u".into();
        assert_eq!(names(&mut s, "c:\\us", &used), ["C:\\Users"]);
        assert_eq!(s.rest().as_deref(), Some("ers\\"));
        assert!(s.complete() && s.text == "c:\\users\\");
        for q in ["notes.txt", "1.5", "a b.com", "setup.exe", "..com", "foo.com:x", "192.168.1", "com", "http://"] {
            assert_eq!(link(q), None, "{q}");
        }
        assert_eq!(link("localhost:3000/a").as_deref(), Some("http://localhost:3000/a"));
        assert_eq!(Engine::DuckDuckGo.address("a+b é"), "https://duckduckgo.com/?q=a%2Bb%20%C3%A9");
        assert!(path("%temp%") && path("\\\\nas\\x") && !path("c:") && !path("50%") && !path("%"));
    }

    #[test]
    fn late_results_keep_the_choice() {
        let mut s = apps(&["Report maker", "Reporter"]);
        let used = BTreeMap::new();
        names(&mut s, "report", &used);
        s.step(1);
        let was = s.hits[1].clone();
        s.files = vec![File { path: "C:\\report".into(), folder: false }];
        s.look(&used, false, 1.0);
        assert!(s.hits[s.at] == was && s.hits.len() == 4 && s.moving(1.1) && !s.moving(1.5));
        assert_eq!(s.ways[0].at(0, 1.0), (1.0, 0.0));
        assert!(s.ways[2].at(2, 1.0).0 < 0.01);
        // Another app in front: the others move down from where they are.
        s.apps.insert(0, App { name: "Report".into(), id: "r".into() });
        s.look(&used, false, 2.0);
        assert!(s.hits[s.at] == was && s.ways[1].at(1, 2.0).1 == 0.0 && s.ways[1].at(1, 3.0).1 == 1.0);
        s.add('e');
        s.look(&used, true, 3.0);
        assert_eq!(s.at, 0);
    }

    #[test]
    fn is_fast() {
        let mut s = apps(&[]);
        s.apps = (0..600).map(|i| App { name: format!("Application number {i} for everything"), id: i.to_string() }).collect();
        s.files = (0..200).map(|i| File { path: format!("C:\\Users\\me\\Documents\\Some folder\\A file with a longer name {i}.docx"), folder: false }).collect();
        let t = std::time::Instant::now();
        for q in ["a", "ap", "numb", "longer name 1", "nothing at all"] {
            names(&mut s, q, &BTreeMap::new());
        }
        // Without optimisation, on a slow machine. Measured 5 ms for each there.
        assert!(t.elapsed().as_millis() < 1000, "{:?}", t.elapsed());
    }

    #[test]
    fn types_and_moves() {
        let mut s = apps(&["Aa", "Ab", "Ac"]);
        assert!(!s.add(' ') && s.add('a') && !s.add('\u{8}'));
        s.look(&BTreeMap::new(), true, 0.0);
        s.step(-1);
        assert_eq!(s.at, s.hits.len() - 1);
        s.step(1);
        assert_eq!(s.at, 0);
        assert_eq!(s.rest().as_deref(), Some("a"));
        s.set("one twö x");
        s.left(true);
        s.back(true);
        assert_eq!((s.text.as_str(), s.caret), ("one x", 4));
        s.add('é');
        s.left(false);
        s.delete(false);
        assert_eq!((s.text.as_str(), s.caret), ("one x", 4));
        s.jump(false);
        s.right(true);
        assert_eq!(s.caret, 4);
        s.delete(true);
        assert_eq!(s.text, "one ");
        s.mark();
        assert!(!s.add(' ') && s.add('z'));
        assert_eq!((s.text.as_str(), s.caret), ("z", 1));
        s.mark();
        s.back(false);
        assert_eq!((s.text.as_str(), s.caret), ("", 0));
        s.back(true);
        s.delete(true);
        s.turn(-1);
        assert_eq!(s.only, Only::Web);
        let mut used = BTreeMap::new();
        (0..90).for_each(|i| count(&mut used, &i.to_string()));
        assert_eq!((used.len(), used.contains_key("89")), (COUNTED, true));
    }
}
