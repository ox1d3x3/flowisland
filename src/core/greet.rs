//! Greets, and now and then says something short while nothing else goes on.
use super::weather::{degrees, hour, sky, words, Sky, Weather};
use std::collections::HashMap;

/// Seconds before the first greeting where the start was not the user's: after an update, or a crash.
pub const FIRST: f64 = 60.0;
/// Weather that comes this long after the greeting still belongs to it.
const LATE: f64 = 300.0;
/// Away for this long, and coming back is worth a greeting.
const GONE: f64 = 30.0 * 60.0;
/// Without a key or the mouse for this long, nobody is there to read.
const ABSENT: f64 = 120.0;
/// The same news again after this long.
const AGAIN: f64 = 60.0 * 60.0;
/// Different news about the same thing after this long.
const SOONER: f64 = 20.0 * 60.0;
/// How long each line stays.
const STAYS: f64 = 4.2;
/// How long where there are more to come.
const MANY: f64 = 3.4;
/// Likely enough to take an umbrella, and unlikely enough to leave it.
const WET: u8 = 50;
const DRY: u8 = 30;
/// A battery above this is no news.
const PLENTY: u8 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Morning,
    Afternoon,
    Evening,
}

/// Which part of the day this is, by minutes since midnight.
pub fn part(minute: u32) -> Part {
    match minute / 60 {
        5..=11 => Part::Morning,
        12..=17 => Part::Afternoon,
        _ => Part::Evening,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Part(Part),
    /// Weather code, and whether the sun is up.
    Sky(u8, bool),
    Battery(u8),
    Bell,
    Calendar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub sign: Sign,
    pub title: String,
    pub about: String,
}

/// What is on the island, and since when.
#[derive(Clone, Debug, PartialEq)]
pub struct Brief {
    pub lines: Vec<Line>,
    pub at: usize,
    pub since: f64,
}

impl Brief {
    pub fn new(lines: Vec<Line>, now: f64) -> Option<Self> {
        (!lines.is_empty()).then_some(Self { lines, at: 0, since: now })
    }
    pub fn line(&self) -> &Line {
        &self.lines[self.at]
    }
    pub fn until(&self) -> f64 {
        self.since + if self.lines.len() > 2 { MANY } else { STAYS }
    }
    /// Goes on to the next line when it is time. False after the last one.
    pub fn step(&mut self, now: f64) -> bool {
        if now >= self.until() {
            (self.at, self.since) = (self.at + 1, now);
        }
        self.at < self.lines.len()
    }
}

/// What there is to talk about.
pub struct Facts<'a> {
    pub now: f64,
    pub unix: i64,
    /// Any number that is different every day.
    pub day: i64,
    /// Since midnight.
    pub minute: u32,
    pub name: &'a str,
    pub date: &'a str,
    pub fahrenheit: bool,
    /// The clock says AM and PM.
    pub twelve: bool,
    pub weather: Option<&'a Weather>,
    /// The emptiest wireless device that isn't charging: its name, level and time left.
    pub battery: Option<(String, u8, Option<String>)>,
    /// The next meeting today, and when.
    pub meeting: Option<(String, String)>,
    /// Notifications in the list.
    pub waiting: usize,
    /// Seconds since the last key or movement of the mouse.
    pub idle: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Topic {
    Change,
    Battery,
    Now,
    Tomorrow,
    Waiting,
    Meeting,
}

#[derive(Default)]
pub struct Greeter {
    /// Nothing before this time.
    pub from: f64,
    /// The first greeting was given without the weather, at this time.
    owes: Option<f64>,
    /// The same for the next meeting.
    owes_meeting: Option<f64>,
    /// The part of the day last greeted, and when.
    hello: Option<(i64, Part, f64)>,
    /// The user went away since.
    gone: bool,
    /// When something was last shown.
    last: f64,
    said: HashMap<Topic, (String, f64)>,
}

impl Greeter {
    pub fn new(from: f64) -> Self {
        Self { from, ..Default::default() }
    }
    /// What to show now, if anything. To be asked about every second. `every` is in minutes, and
    /// `free` says that nothing else wants the island; until then things wait.
    pub fn next(&mut self, every: u32, free: bool, f: &Facts) -> Option<Vec<Line>> {
        self.gone |= f.idle > GONE;
        if !free || f.idle > ABSENT || f.now < self.from {
            return None;
        }
        let here = part(f.minute);
        let (greet, back) = match self.hello {
            None => (true, false),
            // At night the day changes, but not what to say.
            Some((day, p, _)) => (self.gone || p != here || day != f.day && here == Part::Morning, self.gone && p == here && day == f.day),
        };
        let lines = if greet {
            let first = self.hello.replace((f.day, here, f.now)).is_none();
            self.gone = false;
            let mut v = self.hello(here, back, f);
            if first {
                self.owes = f.weather.is_none().then_some(f.now);
                self.owes_meeting = f.meeting.is_none().then_some(f.now);
                self.summary(&mut v, f);
            }
            v
        } else if f.now - self.last >= every as f64 * 60.0 {
            // Nothing new now may be something new in a minute.
            self.news(f).into_iter().collect()
        } else {
            vec![]
        };
        if lines.is_empty() {
            return None;
        }
        self.last = f.now;
        Some(lines)
    }

    /// The weather and the next meeting, where that was not known yet when the PC started and is now.
    pub fn late(&mut self, f: &Facts) -> Vec<Line> {
        let mut v = vec![];
        if f.meeting.is_some() && self.owes_meeting.take().is_some_and(|t| f.now - t < LATE) {
            v.extend(about(Topic::Meeting, f));
            self.last = f.now;
        }
        if f.weather.is_some() && self.owes.take().is_some_and(|t| f.now - t < LATE) {
            self.weather(&mut v, f);
            self.last = f.now;
        }
        v
    }

    /// All there is to say, for a look at it.
    pub fn sample(&mut self, f: &Facts) -> Vec<Line> {
        self.last = f.now;
        self.said.clear();
        let mut v = self.hello(part(f.minute), false, f);
        self.summary(&mut v, f);
        v
    }

    /// More that is good to know at the start of the day's work.
    fn summary(&mut self, v: &mut Vec<Line>, f: &Facts) {
        for t in [Topic::Meeting, Topic::Battery, Topic::Tomorrow, Topic::Waiting] {
            // Here the level is worth a line also while it is fine.
            let l = about(t, f).or_else(|| charge(f).filter(|_| t == Topic::Battery));
            if let Some(l) = l.filter(|_| v.len() < 5) {
                self.said.insert(t, (l.title.clone(), f.now));
                v.push(l);
            }
        }
    }

    fn hello(&mut self, p: Part, back: bool, f: &Facts) -> Vec<Line> {
        let words = match p {
            _ if back => "Welcome back",
            Part::Morning => "Good morning",
            Part::Afternoon => "Good afternoon",
            Part::Evening => "Good evening",
        };
        let title = if f.name.is_empty() { words.to_string() } else { format!("{words}, {}", f.name) };
        let mut v = vec![Line { sign: Sign::Part(p), title, about: f.date.into() }];
        self.weather(&mut v, f);
        v
    }

    fn weather(&mut self, v: &mut Vec<Line>, f: &Facts) {
        for t in [Topic::Now, Topic::Change] {
            if let Some(l) = about(t, f) {
                self.said.insert(t, (l.title.clone(), f.now));
                v.push(l);
            }
        }
    }

    /// What was not said for the longest time, of what is new or was long ago.
    fn news(&mut self, f: &Facts) -> Option<Line> {
        let mut best: Option<(f64, Topic, Line)> = None;
        for t in [Topic::Change, Topic::Battery, Topic::Now, Topic::Tomorrow, Topic::Waiting] {
            let Some(l) = about(t, f) else { continue };
            let at = match self.said.get(&t) {
                None => f64::MIN,
                Some((s, at)) if f.now - at >= if *s == l.title { AGAIN } else { SOONER } => *at,
                _ => continue,
            };
            if best.as_ref().is_none_or(|b| at < b.0) {
                best = Some((at, t, l));
            }
        }
        let (_, t, l) = best?;
        self.said.insert(t, (l.title.clone(), f.now));
        Some(l)
    }
}

/// The emptiest device.
fn charge(f: &Facts) -> Option<Line> {
    let (name, level, left) = f.battery.as_ref()?;
    let about = match left {
        Some(l) => format!("About {l} left"),
        None if *level <= PLENTY => "Time to think of charging it".into(),
        None => "The lowest of your wireless devices".into(),
    };
    Some(Line { sign: Sign::Battery(*level), title: format!("{name} is at {level}%"), about })
}

fn about(t: Topic, f: &Facts) -> Option<Line> {
    let deg = |c| degrees(c, f.fahrenheit);
    Some(match t {
        Topic::Now => {
            let w = f.weather?;
            let today = w.days.first().map_or(String::new(), |d| format!(", {} to {} today", deg(d.low), deg(d.high)));
            Line { sign: Sign::Sky(w.code, w.day), title: format!("{} and {}", deg(w.temp), words(w.code).to_lowercase()), about: format!("Feels like {}{today}", deg(w.feels)) }
        }
        Topic::Change => {
            let w = f.weather?;
            let falls = |c| matches!(sky(c), Sky::Drizzle | Sky::Rain | Sky::Snow | Sky::Storm);
            let soon = w.hours.iter().filter(|h| h.time > f.unix && h.time < f.unix + 12 * 3600);
            let wet_now = falls(w.code);
            let h = soon.clone().find(|h| if wet_now { h.wet.is_some_and(|p| p < DRY) && !falls(h.code) } else { h.wet.is_some_and(|p| p >= WET) })?;
            let at = hour((h.time + w.offset).rem_euclid(86_400) / 3600, f.twelve);
            let chance = h.wet.unwrap_or(0);
            if wet_now {
                Line { sign: Sign::Sky(h.code, h.day), title: format!("Dry again around {at}"), about: format!("{}, {}", deg(h.temp), words(h.code).to_lowercase()) }
            } else {
                let what = match sky(h.code) { Sky::Snow => "Snow", Sky::Storm => "A thunderstorm", _ => "Rain" };
                // The hour's own sign may be a cloud, as rain is only likely.
                Line { sign: Sign::Sky(if falls(h.code) { h.code } else { 61 }, h.day), title: format!("{what} around {at}"), about: format!("{chance}% likely, {}", deg(h.temp)) }
            }
        }
        Topic::Tomorrow => {
            let d = f.weather?.days.get(1).filter(|_| f.minute >= 17 * 60)?;
            Line { sign: Sign::Sky(d.code, true), title: format!("Tomorrow {} to {}", deg(d.low), deg(d.high)), about: words(d.code).into() }
        }
        Topic::Battery => {
            f.battery.as_ref().filter(|b| b.1 <= PLENTY)?;
            charge(f)?
        }
        Topic::Meeting => {
            let (title, when) = f.meeting.as_ref()?;
            Line { sign: Sign::Calendar, title: title.clone(), about: format!("Next today, {when}") }
        }
        Topic::Waiting => {
            let n = (f.waiting > 0).then_some(f.waiting)?;
            Line { sign: Sign::Bell, title: format!("{n} notification{} waiting", if n == 1 { "" } else { "s" }), about: "Open the island to see them".into() }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::weather::{Day, Hour};

    fn weather() -> Weather {
        let day = |time, code| Day { time, code, low: 12.4, high: 24.0 };
        Weather { place: "Perth".into(), temp: 18.2, feels: 16.0, humidity: 50, wind: 9.0, code: 2, day: true, offset: 8 * 3600, hours: vec![], days: vec![day(0, 2), day(86_400, 0)] }
    }
    fn facts<'a>(now: f64, minute: u32, w: Option<&'a Weather>) -> Facts<'a> {
        Facts { now, unix: 0, day: 1, minute, name: "Sam", date: "Friday", fahrenheit: false, twelve: false, weather: w, battery: None, meeting: None, waiting: 0, idle: 0.0 }
    }

    #[test]
    fn greets_once_for_each_part_of_the_day() {
        let (mut g, w) = (Greeter { from: 60.0, ..Default::default() }, weather());
        assert_eq!(g.next(10, true, &facts(59.0, 540, Some(&w))), None);
        assert_eq!(g.next(10, false, &facts(61.0, 540, Some(&w))), None); // Music plays. It waits.
        let v = g.next(10, true, &facts(200.0, 544, Some(&w))).unwrap();
        assert_eq!((v[0].title.as_str(), v[1].title.as_str(), v[1].about.as_str(), v.len()), ("Good morning, Sam", "18° and partly cloudy", "Feels like 16°, 12° to 24° today", 2));
        assert_eq!(g.next(10, true, &facts(201.0, 544, Some(&w))), None);
        assert_eq!(g.next(10, true, &facts(900.0, 720, Some(&w))).unwrap()[0].title, "Good afternoon, Sam");
        assert_eq!(g.next(10, true, &facts(1800.0, 18 * 60, None)).unwrap(), vec![Line { sign: Sign::Part(Part::Evening), title: "Good evening, Sam".into(), about: "Friday".into() }]);
        // Past midnight it is still the evening. In the morning it isn't.
        assert_eq!(g.next(10, true, &Facts { day: 2, ..facts(9000.0, 30, None) }), None);
        assert_eq!(g.next(10, true, &Facts { day: 2, ..facts(9900.0, 300, None) }).unwrap()[0].title, "Good morning, Sam");
        assert_eq!(g.next(10, true, &Facts { day: 3, name: "", ..facts(99_900.0, 400, None) }).unwrap()[0].title, "Good morning");
    }

    #[test]
    fn welcomes_back_and_says_nothing_to_nobody() {
        let mut g = Greeter::default();
        g.next(10, true, &facts(60.0, 540, None)).unwrap();
        assert_eq!(g.next(10, true, &Facts { waiting: 2, idle: 200.0, ..facts(900.0, 541, None) }), None);
        assert_eq!(g.next(10, true, &Facts { idle: 1900.0, ..facts(2000.0, 560, None) }), None);
        assert_eq!(g.next(10, true, &facts(2001.0, 560, None)).unwrap()[0].title, "Welcome back, Sam");
        assert_eq!(g.next(10, true, &facts(2002.0, 560, None)), None);
    }

    #[test]
    fn takes_turns_and_stays_quiet_without_news() {
        let (mut g, w) = (Greeter::default(), weather());
        g.next(10, true, &facts(60.0, 540, Some(&w))).unwrap();
        let with = |now, w, level| Facts { battery: Some(("Ear (2)".into(), level, Some("2 h".into()))), waiting: 1, ..facts(now, 545, w) };
        assert_eq!(g.next(10, true, &with(600.0, Some(&w), 40)), None); // Not ten minutes yet.
        let v = g.next(10, true, &with(660.0, Some(&w), 40)).unwrap();
        assert_eq!((v[0].title.as_str(), v[0].about.as_str(), v.len()), ("Ear (2) is at 40%", "About 2 h left", 1));
        assert_eq!(g.next(10, true, &with(1260.0, Some(&w), 40)).unwrap()[0].title, "1 notification waiting");
        // Everything was said, and nothing is different.
        assert_eq!(g.next(10, true, &with(1900.0, Some(&w), 40)), None);
        let w = Weather { temp: 21.0, ..weather() };
        assert_eq!(g.next(10, true, &with(1901.0, Some(&w), 40)).unwrap()[0].title, "21° and partly cloudy");
        // An hour later the same may be said again.
        assert_eq!(g.next(10, true, &with(4300.0, Some(&w), 80)), None);
        assert_eq!(g.next(10, true, &with(4900.0, Some(&w), 80)).unwrap()[0].title, "1 notification waiting");
    }

    #[test]
    fn says_at_the_start_what_is_good_to_know() {
        let (mut g, w) = (Greeter::default(), weather());
        let all = |now, w| Facts { battery: Some(("Ear (2)".into(), 80, None)), waiting: 2, ..facts(now, 1100, w) };
        let v = g.next(10, true, &all(1.5, None)).unwrap();
        assert_eq!(v.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Good evening, Sam", "Ear (2) is at 80%", "2 notifications waiting"]);
        assert_eq!(g.late(&all(2.0, None)), vec![]);
        // The network was not there yet.
        assert_eq!(g.late(&all(4.0, Some(&w)))[0].title, "18° and partly cloudy");
        assert_eq!(g.late(&all(5.0, Some(&w))), vec![]);
        let mut g = Greeter::default();
        let v = g.next(10, true, &all(1.5, Some(&w))).unwrap();
        assert_eq!((v.len(), v[1].title.as_str(), v[3].title.as_str()), (5, "18° and partly cloudy", "Tomorrow 12° to 24°"));
        assert_eq!(g.late(&all(5.0, Some(&w))), vec![]);
    }

    #[test]
    fn rain_and_tomorrow() {
        let mut w = weather();
        let hour = |h: i64, code, wet| Hour { time: h * 3600, temp: 15.0, code, day: true, wet: Some(wet) };
        w.hours = vec![hour(1, 2, 10), hour(7, 3, 70), hour(9, 61, 90)];
        let l = about(Topic::Change, &facts(0.0, 600, Some(&w))).unwrap();
        assert_eq!((l.title.as_str(), l.about.as_str(), l.sign), ("Rain around 15:00", "70% likely, 15°", Sign::Sky(61, true)));
        assert_eq!(about(Topic::Change, &Facts { twelve: true, ..facts(0.0, 600, Some(&w)) }).unwrap().title, "Rain around 3 PM");
        assert_eq!([0, 11, 12, 23].map(|h| super::hour(h, true)), ["12 AM", "11 AM", "12 PM", "11 PM"]);
        w.code = 63;
        assert_eq!(about(Topic::Change, &facts(0.0, 600, Some(&w))).unwrap().title, "Dry again around 09:00");
        w.hours.clear();
        assert_eq!(about(Topic::Change, &facts(0.0, 600, Some(&w))), None);
        assert_eq!(about(Topic::Tomorrow, &facts(0.0, 600, Some(&w))), None);
        assert_eq!(about(Topic::Tomorrow, &facts(0.0, 1080, Some(&w))).unwrap().title, "Tomorrow 12° to 24°");
    }

    #[test]
    fn lines_follow_each_other() {
        let l = |s: &str| Line { sign: Sign::Bell, title: s.into(), about: String::new() };
        assert!(Brief::new(vec![], 0.0).is_none());
        let mut b = Brief::new(vec![l("a"), l("b")], 10.0).unwrap();
        assert!(b.step(12.0) && b.line().title == "a");
        assert!(b.step(b.until()) && b.line().title == "b");
        assert!(!b.step(b.until()));
    }
}
