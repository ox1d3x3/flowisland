//! What somebody types into the quick search: an app, a sum, a timer, or something the island does.
use super::state::Image;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MOST: usize = 6;
/// Apps whose use is counted.
const COUNTED: usize = 60;
const LONGEST: usize = 120;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub name: String,
    /// What Windows opens it by.
    pub id: String,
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
}

impl Todo {
    const ALL: [(Todo, &'static str, &'static str); 11] = [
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
        (Todo::Lock, "Lock this PC", "sign out"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|t| t.0 == self).map_or("", |t| t.1)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    App(App),
    /// As it is shown, and as it is copied.
    Sum(String, String),
    /// Seconds.
    Timer(f64),
    Do(Todo),
}

#[derive(Default)]
pub struct Search {
    pub text: String,
    pub hits: Vec<Hit>,
    /// Which one Enter takes.
    pub at: usize,
    /// When the last key was typed: the caret blinks from there.
    pub since: f64,
    pub apps: Vec<App>,
    /// By the id of an app.
    pub icons: BTreeMap<String, Option<Arc<Image>>>,
}

impl Search {
    pub fn add(&mut self, c: char) -> bool {
        let fits = !c.is_control() && self.text.chars().count() < LONGEST && !(c == ' ' && self.text.is_empty());
        if fits {
            self.text.push(c);
        }
        fits
    }

    /// Takes away the last letter, or the last word.
    pub fn back(&mut self, word: bool) {
        self.text.pop();
        while word && self.text.chars().last().is_some_and(|c| !c.is_whitespace()) {
            self.text.pop();
        }
    }

    pub fn step(&mut self, by: isize) {
        if !self.hits.is_empty() {
            self.at = (self.at as isize + by).rem_euclid(self.hits.len() as isize) as usize;
        }
    }

    /// Looks again. `used` tells how often each app was opened from here.
    pub fn look(&mut self, used: &BTreeMap<String, u32>) {
        self.at = 0;
        self.hits.clear();
        let q = self.text.trim();
        if q.is_empty() {
            let mut often: Vec<&App> = self.apps.iter().filter(|a| used.contains_key(&a.id)).collect();
            often.sort_by_key(|a| std::cmp::Reverse(used[&a.id]));
            self.hits = often.into_iter().take(MOST).cloned().map(Hit::App).collect();
            return;
        }
        if let Some(s) = timer(q) {
            self.hits.push(Hit::Timer(s));
        } else if let Some(v) = sum(q) {
            let s = number(v);
            self.hits.push(Hit::Sum(grouped(&s), s));
        }
        let mut all: Vec<(i32, Hit)> = vec![];
        for a in &self.apps {
            if let Some(r) = rank(q, &a.name) {
                // Use counts, but never more than a much better name.
                let often = used.get(&a.id).map_or(0, |n| 8 + (*n).min(24) as i32);
                all.push((r + often, Hit::App(a.clone())));
            }
        }
        for (t, name, also) in Todo::ALL {
            let r = rank(q, name).or_else(|| q.chars().count().gt(&2).then(|| also.split(' ').filter_map(|w| rank(q, w)).max()).flatten().map(|r| r - 20));
            if let Some(r) = r {
                all.push((r - 6, Hit::Do(t)));
            }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.0)); // Keeps the order of names where they are equal.
        self.hits.extend(all.into_iter().map(|h| h.1));
        self.hits.truncate(MOST);
    }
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
    s.to_lowercase().chars().map(|c| match c {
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

/// How well a name fits what was typed. None if it doesn't.
fn rank(q: &str, name: &str) -> Option<i32> {
    let (q, n) = (plain(q), plain(name));
    if q.is_empty() || n.is_empty() {
        return None;
    }
    let short = -((n.len() as i32 - q.len() as i32).clamp(0, 20) / 4);
    let word = |i: usize| i == 0 || !n[i - 1].is_alphanumeric();
    if n == q {
        return Some(100);
    }
    if n.starts_with(&q) {
        return Some(80 + short);
    }
    let found: Vec<usize> = n.windows(q.len()).enumerate().filter(|w| w.1 == &q[..]).map(|w| w.0).collect();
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
        s.text = q.into();
        s.look(used);
        s.hits.iter().map(|h| match h { Hit::App(a) => a.name.clone(), Hit::Sum(s, _) => format!("={s}"), Hit::Timer(t) => spell(*t), Hit::Do(t) => t.name().into() }).collect()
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
    fn types_and_moves() {
        let mut s = apps(&["Aa", "Ab", "Ac"]);
        assert!(!s.add(' ') && s.add('a') && !s.add('\u{8}'));
        s.look(&BTreeMap::new());
        s.step(-1);
        assert_eq!(s.at, s.hits.len() - 1);
        s.step(1);
        assert_eq!(s.at, 0);
        s.text = "one two".into();
        s.back(true);
        assert_eq!(s.text, "one ");
        s.back(false);
        assert_eq!(s.text, "one");
        let mut used = BTreeMap::new();
        (0..90).for_each(|i| count(&mut used, &i.to_string()));
        assert_eq!((used.len(), used.contains_key("89")), (COUNTED, true));
    }
}
