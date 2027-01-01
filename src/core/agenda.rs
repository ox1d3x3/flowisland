//! Appointments from calendars that are shared as a link or a file, in the iCalendar format.
use super::calendar::{days_in, weekday, Date};
use std::collections::{HashMap, HashSet};

const DAY: i64 = 86_400;
/// More appointments than anyone looks at.
const MOST: usize = 3000;
/// Repeats looked at for one appointment. Enough for a daily one over fifty years.
const REPEATS: usize = 20_000;
/// An appointment that began this long ago is still worth joining.
const BEGUN: i64 = 10 * 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub title: String,
    /// Seconds since 1970.
    pub start: i64,
    pub end: i64,
    pub place: String,
    /// To join it, for the services that are known.
    pub link: Option<String>,
    pub all_day: bool,
}

/// How long before, or that it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Soon,
    Now,
}

/// The next one, as the island shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    pub title: String,
    /// "12 min"
    pub left: String,
    /// So soon that it matters now.
    pub close: bool,
    pub link: Option<String>,
}

/// A line of the calendar page.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub time: String,
    pub title: String,
    pub place: String,
    pub link: Option<String>,
    /// Going on.
    pub now: bool,
}

/// A calendar that was added, for the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub name: String,
    /// How many there are from now on, or what is wrong.
    pub state: Result<usize, &'static str>,
}

/// Everything known, in order.
#[derive(Clone, Debug, Default)]
pub struct Agenda {
    pub list: Vec<Event>,
    /// What was said already.
    told: HashSet<(i64, String, Stage)>,
}

impl Agenda {
    pub fn set(&mut self, mut list: Vec<Event>) {
        list.sort_by(|a, b| (a.start, !a.all_day, &a.title).cmp(&(b.start, !b.all_day, &b.title)));
        // The same meeting is often in two calendars.
        list.dedup_by(|a, b| a.start == b.start && a.end == b.end && a.title == b.title);
        list.truncate(MOST);
        self.list = list;
        let first = self.list.first().map_or(i64::MAX, |e| e.start);
        self.told.retain(|t| t.0 >= first);
    }

    /// The next one with a time, or the one that just began.
    pub fn next(&self, now: i64) -> Option<&Event> {
        self.list.iter().find(|e| !e.all_day && e.start > now - BEGUN && e.end > now)
    }

    /// The next one within a day.
    pub fn meeting(&self, now: i64) -> Option<Meeting> {
        let e = self.next(now).filter(|e| e.start - now < DAY)?;
        let left = until(e.start, now);
        Some(Meeting { title: e.title.clone(), left: left.trim_start_matches("in ").into(), close: e.start - now <= 30 * 60, link: e.link.clone() })
    }

    /// From `from` until `to`, for a list.
    pub fn between(&self, from: i64, to: i64) -> impl Iterator<Item = &Event> {
        self.list.iter().filter(move |e| e.start < to && e.end > from)
    }

    /// What should be said now, once each. `ahead` is in minutes, 0 for only when it begins.
    pub fn due(&mut self, now: i64, ahead: u32) -> Option<(Event, Stage)> {
        for e in self.list.iter().filter(|e| !e.all_day) {
            let left = e.start - now;
            let stage = match left {
                // Not for one that began while the PC was off.
                -90..=0 => Stage::Now,
                1.. if left <= ahead as i64 * 60 => Stage::Soon,
                _ => continue,
            };
            if self.told.insert((e.start, e.title.clone(), stage)) {
                return Some((e.clone(), stage));
            }
        }
        None
    }
}

/// "in 12 min"
pub fn until(start: i64, now: i64) -> String {
    let left = start - now;
    match (left + 59).div_euclid(60) {
        m if m >= 24 * 60 => format!("in {} d", m / (24 * 60)),
        m if m >= 60 && m % 60 == 0 => format!("in {} h", m / 60),
        m if m >= 60 => format!("in {} h {} min", m / 60, m % 60),
        m if m >= 1 => format!("in {m} min"),
        _ if left > -60 => "now".into(),
        _ => format!("for {} min", -left / 60),
    }
}

// Times. "Wall" is what a clock at the place shows, as seconds since 1970 there.

pub fn days(d: Date) -> i64 {
    let y = if d.month <= 2 { d.year - 1 } else { d.year } as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((d.month as i64 + 9) % 12) + 2) / 5 + d.day as i64 - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn date(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let m = (5 * doy + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 } as u32;
    Date { year: (yoe + era * 400 + (month <= 2) as i64) as i32, month, day: (doy - (153 * m + 2) / 5 + 1) as u32 }
}

fn add_months(d: Date, n: i64) -> (i32, u32) {
    let m = d.year as i64 * 12 + d.month as i64 - 1 + n;
    (m.div_euclid(12) as i32, m.rem_euclid(12) as u32 + 1)
}

/// "20270104T093000", and whether it ends in Z. A date alone has no time.
fn stamp(s: &str) -> Option<(i64, bool, bool)> {
    let s = s.trim();
    let n = |a: usize, b: usize| s.get(a..b).filter(|t| t.bytes().all(|c| c.is_ascii_digit()))?.parse::<u32>().ok();
    let d = Date { year: n(0, 4)? as i32, month: n(4, 6).filter(|m| (1..=12).contains(m))?, day: n(6, 8).filter(|d| (1..=31).contains(d))? };
    let day = days(d) * DAY;
    if s.len() < 15 {
        return Some((day, false, true));
    }
    Some((day + n(9, 11)? as i64 * 3600 + n(11, 13)? as i64 * 60 + n(13, 15)? as i64, s.ends_with('Z'), false))
}

/// "+0530"
fn offset(s: &str) -> Option<i64> {
    let (sign, d) = match s.trim().split_at_checked(1)? {
        ("-", d) => (-1, d),
        ("+", d) => (1, d),
        _ => return None,
    };
    let n = |a: usize| d.get(a..a + 2).map_or(Some(0), |t| t.parse::<i64>().ok());
    Some(sign * (n(0)? * 3600 + n(2)? * 60 + n(4)?))
}

/// "P1DT2H", "-PT15M"
fn span(s: &str) -> Option<i64> {
    let (minus, s) = s.trim().strip_prefix('-').map_or((false, s.trim().trim_start_matches('+')), |r| (true, r));
    let (mut all, mut n) = (0, 0i64);
    for c in s.strip_prefix('P')?.chars() {
        if let Some(d) = c.to_digit(10) {
            n = n.checked_mul(10)?.checked_add(d as i64)?;
            continue;
        }
        let k = match c { 'W' => 7 * DAY, 'D' => DAY, 'H' => 3600, 'M' => 60, 'S' => 1, 'T' => 0, _ => return None };
        all += n.checked_mul(k)?;
        n = 0;
    }
    Some(if minus { -all } else { all })
}

/// One line: its name, its parameters and its value.
struct Line {
    name: String,
    with: Vec<(String, String)>,
    value: String,
}

impl Line {
    fn read(s: &str) -> Option<Self> {
        let mut quoted = false;
        let colon = s.find(|c| {
            quoted ^= c == '"';
            c == ':' && !quoted
        })?;
        let mut parts = s[..colon].split(';');
        let name = parts.next()?.to_ascii_uppercase();
        let with = parts.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_string())).collect();
        Some(Self { name, with, value: s[colon + 1..].into() })
    }
    fn with(&self, k: &str) -> Option<&str> {
        self.with.iter().find(|w| w.0 == k).map(|w| w.1.as_str())
    }
}

/// Long lines are folded: what goes on begins with a space or a tab.
fn lines(text: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for l in text.lines() {
        match (l.strip_prefix([' ', '\t']), v.last_mut()) {
            (Some(more), Some(last)) => last.push_str(more),
            _ => v.push(l.trim_end_matches('\r').into()),
        }
    }
    v
}

fn words(s: &str) -> String {
    let mut out = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        match (x, if x == '\\' { c.next() } else { None }) {
            ('\\', Some('n' | 'N')) => out.push('\n'),
            ('\\', Some(y)) => out.push(y),
            (x, _) => out.push(x),
        }
    }
    out.trim().into()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug)]
struct Rule {
    freq: Freq,
    every: i64,
    count: Option<usize>,
    /// Wall time, or the real one with Z.
    until: Option<(i64, bool)>,
    /// Which one in the month, 0 for each, and the weekday from Monday.
    days: Vec<(i32, u32)>,
    month_days: Vec<i32>,
    months: Vec<u32>,
    places: Vec<i32>,
    week_start: u32,
}

fn day_name(s: &str) -> Option<u32> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| *d == s).map(|d| d as u32)
}

impl Rule {
    fn read(s: &str) -> Option<Self> {
        let mut r = Rule { freq: Freq::Daily, every: 1, count: None, until: None, days: vec![], month_days: vec![], months: vec![], places: vec![], week_start: 0 };
        let mut known = false;
        for (k, v) in s.split(';').filter_map(|p| p.split_once('=')) {
            let all = || v.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
            match k.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    r.freq = match v { "DAILY" => Freq::Daily, "WEEKLY" => Freq::Weekly, "MONTHLY" => Freq::Monthly, "YEARLY" => Freq::Yearly, _ => return None };
                    known = true;
                }
                "INTERVAL" => r.every = v.parse().ok().filter(|n| (1..1000).contains(n))?,
                "COUNT" => r.count = v.parse().ok(),
                "UNTIL" => r.until = stamp(v).map(|(t, z, day)| (if day { t + DAY - 1 } else { t }, z)),
                "BYDAY" => r.days = v.split(',').filter_map(|d| {
                    let d = d.trim();
                    let at = d.len().checked_sub(2)?;
                    Some((if at == 0 { 0 } else { d.get(..at)?.parse().ok()? }, day_name(d.get(at..)?)?))
                }).collect(),
                "BYMONTHDAY" => r.month_days = all().collect(),
                "BYMONTH" => r.months = all().filter(|m| (1..=12).contains(m)).map(|m| m as u32).collect(),
                "BYSETPOS" => r.places = all().collect(),
                "WKST" => r.week_start = day_name(v).unwrap_or(0),
                _ => {}
            }
        }
        known.then_some(r)
    }

    fn in_month(&self, (year, month): (i32, u32), first: Date, out: &mut Vec<i64>) {
        let (n, begin) = (days_in(year, month) as i32, days(Date { year, month, day: 1 }));
        let w = weekday(Date { year, month, day: 1 }) as i32;
        if self.month_days.is_empty() && self.days.is_empty() {
            if first.day as i32 <= n {
                out.push(begin + first.day as i64 - 1);
            }
            return;
        }
        for d in 1..=n {
            let by_number = self.month_days.is_empty() || self.month_days.iter().any(|m| *m == d || *m == d - n - 1);
            let by_name = self.days.is_empty() || self.days.iter().any(|(nth, day)| {
                (w + d - 1) % 7 == *day as i32 && match *nth { 0 => true, k if k > 0 => (d - 1) / 7 + 1 == k, k => (n - d) / 7 + 1 == -k }
            });
            if by_number && by_name {
                out.push(begin + d as i64 - 1);
            }
        }
    }

    /// Days of the period `k` after the one with `first`.
    fn period(&self, first: Date, k: i64) -> Vec<i64> {
        let (day, step) = (days(first), k * self.every);
        let mut v = vec![];
        match self.freq {
            Freq::Daily => {
                let d = day + step;
                if self.days.is_empty() || self.days.iter().any(|x| x.1 == weekday(date(d))) {
                    v.push(d);
                }
            }
            Freq::Weekly => {
                let begin = day - (weekday(first) + 7 - self.week_start) as i64 % 7 + step * 7;
                if self.days.is_empty() {
                    v.push(day + step * 7);
                }
                v.extend(self.days.iter().map(|d| begin + (d.1 + 7 - self.week_start) as i64 % 7));
            }
            Freq::Monthly => self.in_month(add_months(first, step), first, &mut v),
            Freq::Yearly => {
                let year = first.year + step as i32;
                let all: Vec<u32> = if !self.months.is_empty() { self.months.clone() } else if self.days.is_empty() && self.month_days.is_empty() || self.days.iter().any(|d| d.0 != 0) { vec![first.month] } else { (1..=12).collect() };
                all.into_iter().for_each(|m| self.in_month((year, m), first, &mut v));
            }
        }
        v.retain(|d| self.months.is_empty() || self.months.contains(&date(*d).month));
        v.sort_unstable();
        v.dedup();
        if !self.places.is_empty() {
            let n = v.len() as i32;
            v = v.iter().enumerate().filter(|(i, _)| self.places.iter().any(|p| *p == *i as i32 + 1 || *p == *i as i32 - n)).map(|x| *x.1).collect();
        }
        v
    }

    /// Calls `f` with the wall time of each repeat in order, until that says stop.
    fn each(&self, first: i64, real: &dyn Fn(i64) -> i64, mut f: impl FnMut(i64) -> bool) {
        let (day, time) = (date(first.div_euclid(DAY)), first.rem_euclid(DAY));
        let mut n = 0;
        for k in 0..REPEATS as i64 {
            for d in self.period(day, k) {
                let t = d * DAY + time;
                if t < first {
                    continue;
                }
                if self.until.is_some_and(|(u, z)| if z { real(t) > u } else { t > u }) || self.count.is_some_and(|c| n >= c) {
                    return;
                }
                n += 1;
                if !f(t) {
                    return;
                }
            }
        }
    }
}

/// One of the two halves of a year in a time zone.
#[derive(Clone, Debug, Default)]
struct Half {
    from: i64,
    to: i64,
    start: i64,
    rule: Option<Rule>,
    dates: Vec<i64>,
}

impl Half {
    /// When it last began, at this wall time.
    fn began(&self, wall: i64) -> Option<i64> {
        let mut best = (self.start <= wall).then_some(self.start);
        let year = date(wall.div_euclid(DAY)).year;
        if let Some(r) = self.rule.as_ref().filter(|_| best.is_some()) {
            let first = date(self.start.div_euclid(DAY));
            for y in [year - 1, year] {
                for d in if y >= first.year { r.period(first, (y - first.year) as i64) } else { vec![] } {
                    let t = d * DAY + self.start.rem_euclid(DAY);
                    if t <= wall && t >= self.start && r.until.is_none_or(|u| t <= u.0) {
                        best = best.max(Some(t));
                    }
                }
            }
        }
        self.dates.iter().copied().filter(|d| *d <= wall).max().max(best)
    }
}

/// Real time of a wall time in this zone.
fn real(zone: &[Half], wall: i64) -> i64 {
    let now = zone.iter().filter_map(|h| Some((h.began(wall)?, h.to))).max();
    wall - now.map_or_else(|| zone.iter().min_by_key(|h| h.start).map_or(0, |h| h.from), |n| n.1)
}

#[derive(Default)]
struct Raw {
    uid: String,
    title: String,
    place: String,
    notes: String,
    links: Vec<String>,
    /// Wall time, its zone, and whether it is a whole day.
    start: Option<(i64, Zone, bool)>,
    end: Option<(i64, Zone, bool)>,
    long: Option<i64>,
    rule: Option<Rule>,
    more: Vec<(i64, Zone)>,
    not: Vec<(i64, Zone, bool)>,
    instead: Option<(i64, Zone, bool)>,
    cancelled: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Zone {
    Utc,
    /// By name, as in the file.
    Named(String),
    Here,
}

/// Reads a calendar: what there is between `from` and `to`. `here` turns a time on this PC's clock
/// into the real one.
pub fn read(text: &str, from: i64, to: i64, here: &dyn Fn(i64) -> i64) -> Option<Vec<Event>> {
    let text = text.trim_start_matches('\u{feff}');
    if !text.trim_start().get(..15).is_some_and(|s| s.eq_ignore_ascii_case("BEGIN:VCALENDAR")) {
        return None;
    }
    let mut zones: HashMap<String, Vec<Half>> = HashMap::new();
    let mut raws: Vec<Raw> = vec![];
    // What the lines belong to, innermost last.
    let mut inside: Vec<String> = vec![];
    let (mut zone, mut half, mut raw) = ((String::new(), vec![]), Half::default(), Raw::default());
    for l in lines(text).iter().filter_map(|l| Line::read(l)) {
        match l.name.as_str() {
            "BEGIN" => {
                inside.push(l.value.trim().to_ascii_uppercase());
                match inside.last().map(String::as_str) {
                    Some("VTIMEZONE") => zone = Default::default(),
                    Some("STANDARD" | "DAYLIGHT") => half = Default::default(),
                    Some("VEVENT") => raw = Default::default(),
                    _ => {}
                }
                continue;
            }
            "END" => {
                match inside.pop().as_deref() {
                    Some("VTIMEZONE") => { zones.insert(std::mem::take(&mut zone.0), std::mem::take(&mut zone.1)); }
                    Some("STANDARD" | "DAYLIGHT") => zone.1.push(std::mem::take(&mut half)),
                    Some("VEVENT") => raws.push(std::mem::take(&mut raw)),
                    _ => {}
                }
                continue;
            }
            _ => {}
        }
        let v = l.value.as_str();
        let at = |s: &str| stamp(s).map(|(t, z, day)| (t, if z { Zone::Utc } else { l.with("TZID").map_or(Zone::Here, |n| Zone::Named(n.into())) }, day));
        match (inside.last().map(String::as_str), l.name.as_str()) {
            (Some("VTIMEZONE"), "TZID") => zone.0 = v.trim().into(),
            (Some("STANDARD" | "DAYLIGHT"), n) => match n {
                "TZOFFSETFROM" => half.from = offset(v).unwrap_or(0),
                "TZOFFSETTO" => half.to = offset(v).unwrap_or(0),
                "DTSTART" => half.start = stamp(v).map_or(0, |s| s.0),
                "RRULE" => half.rule = Rule::read(v),
                "RDATE" => half.dates.extend(v.split(',').filter_map(stamp).map(|s| s.0)),
                _ => {}
            },
            (Some("VEVENT"), n) => match n {
                "UID" => raw.uid = v.into(),
                "SUMMARY" => raw.title = words(v),
                "LOCATION" => raw.place = words(v),
                "DESCRIPTION" => raw.notes = words(v),
                "URL" | "X-GOOGLE-CONFERENCE" | "X-MICROSOFT-SKYPETEAMSMEETINGURL" | "CONFERENCE" => raw.links.push(words(v)),
                "DTSTART" => raw.start = at(v),
                "DTEND" => raw.end = at(v),
                "DURATION" => raw.long = span(v),
                "RRULE" => raw.rule = Rule::read(v),
                "RDATE" => raw.more.extend(v.split(',').filter_map(|s| at(s.split('/').next()?)).map(|a| (a.0, a.1))),
                "EXDATE" => raw.not.extend(v.split(',').filter_map(at)),
                "RECURRENCE-ID" => raw.instead = at(v),
                "STATUS" => raw.cancelled = v.trim().eq_ignore_ascii_case("CANCELLED"),
                _ => {}
            },
            _ => {}
        }
    }
    let real = |wall: i64, z: &Zone| match z {
        Zone::Utc => wall,
        Zone::Named(n) => match zones.get(n).filter(|h| !h.is_empty()) {
            Some(h) => real(h, wall),
            None if matches!(n.as_str(), "UTC" | "Etc/UTC" | "GMT") => wall,
            None => here(wall),
        },
        Zone::Here => here(wall),
    };
    // Single ones of a series that were moved or called off stand on their own.
    let moved: HashSet<(&str, i64)> = raws.iter().filter_map(|r| r.instead.as_ref().map(|i| (r.uid.as_str(), real(i.0, &i.1)))).collect();
    let mut out = vec![];
    for r in &raws {
        let Some((first, zone, all_day)) = r.start.clone() else { continue };
        if r.cancelled {
            continue;
        }
        let begin = real(first, &zone);
        // A day stays a day when the clocks change.
        let wall = r.end.as_ref().filter(|e| e.1 == zone).map(|e| e.0 - first);
        let long = r.long.or(wall).or_else(|| r.end.as_ref().map(|e| real(e.0, &e.1) - begin)).unwrap_or(if all_day { DAY } else { 0 }).max(0);
        let link = r.links.iter().chain([&r.place, &r.notes]).find_map(|s| meeting(s));
        let not: HashSet<i64> = r.not.iter().map(|n| real(n.0, &n.1)).collect();
        let mut add = |wall: i64, zone: &Zone| {
            let start = real(wall, zone);
            let skip = not.contains(&start) || r.instead.is_none() && moved.contains(&(r.uid.as_str(), start));
            let end = if all_day { real(wall + long, zone) } else { start + long };
            if !skip && start < to && (end > from || start >= from) {
                out.push(Event { title: if r.title.is_empty() { "Appointment".into() } else { r.title.clone() }, start, end: end.max(start), place: r.place.clone(), link: link.clone(), all_day });
            }
            start < to
        };
        match r.rule.as_ref().filter(|_| r.instead.is_none()) {
            // Without an end it may go on for ever, so only as far as is asked for.
            Some(rule) => rule.each(first, &|w| real(w, &zone), |w| add(w, &zone)),
            None => { add(first, &zone); }
        }
        for (w, z) in &r.more {
            add(*w, z);
        }
        if out.len() > 5 * MOST {
            break;
        }
    }
    Some(out)
}

/// What the calendar calls itself.
pub fn name(text: &str) -> Option<String> {
    let all = lines(&text[..text.char_indices().nth(8000).map_or(text.len(), |i| i.0)]);
    let found = all.iter().filter_map(|l| Line::read(l)).find(|l| matches!(l.name.as_str(), "X-WR-CALNAME" | "NAME"))?;
    Some(words(&found.value).chars().take(60).collect()).filter(|s: &String| !s.is_empty())
}

/// Services whose links are for joining, and what their address has to have in it.
const SERVICES: [(&str, &[&str]); 22] = [
    ("teams.microsoft.com", &["/meet", "meetup-join"]), ("teams.live.com", &["/meet"]), ("teams.cloud.microsoft", &["/meet", "meetup-join"]), ("zoom.us", &["/j/", "/my/", "/w/", "/wc/", "/s/"]), ("zoom.com", &["/j/", "/my/", "/w/", "/wc/"]), ("zoomgov.com", &["/j/", "/my/", "/w/"]),
    ("meet.google.com", &["/"]), ("webex.com", &["/meet/", "/join/", "/j.php", "/m/", "MTID", "/wbxmjs/"]), ("whereby.com", &["/"]), ("meet.goto.com", &["/"]), ("gotomeeting.com", &["/join/"]), ("gotomeet.me", &["/"]), ("meet.jit.si", &["/"]), ("chime.aws", &["/"]),
    ("app.slack.com", &["/huddle/"]), ("discord.gg", &["/"]), ("discord.com", &["/channels/", "/invite/", "/events/"]),
    ("meeting.tencent.com", &["/dm/", "/p/", "/l/", "/s/"]), ("voovmeeting.com", &["/dm/", "/p/", "/l/", "/s/"]), ("vc.feishu.cn", &["/j/"]), ("vc.larksuite.com", &["/j/"]), ("meeting.dingtalk.com", &["/j/"]),
];

/// The first address in a text that joins a meeting. Only services that are known: anyone can send
/// an invitation, and a button should never lead just anywhere.
pub fn meeting(text: &str) -> Option<String> {
    text.match_indices("https://").find_map(|(i, _)| {
        let s = &text[i..];
        let end = s.find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '\\' | '|' | '^' | '`' | '{' | '}')).unwrap_or(s.len());
        let url = s[..end].trim_end_matches([')', ']', '.', ',', ';', '*', '_', '!']);
        joins(url).then(|| url.to_string())
    })
}

/// Whether an address belongs to a known service and joins something.
pub fn joins(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let at = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = (rest[..at].to_ascii_lowercase(), &rest[at..]);
    // No names and ports before or after the host, which make one address look like another.
    url.len() < 2000 && url.is_ascii() && path.len() > 1 && host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        && SERVICES.iter().any(|(s, parts)| (host == *s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.'))) && parts.iter().any(|p| path.contains(p)))
}

/// What a link to a calendar has to look like, as it can be used.
pub fn address(s: &str) -> Option<String> {
    let s = s.trim().trim_matches('"');
    let low = s.to_ascii_lowercase();
    if let Some(rest) = low.starts_with("webcal://").then(|| &s[9..]) {
        return Some(format!("https://{rest}"));
    }
    let file = s.get(1..3) == Some(":\\") && low.ends_with(".ics");
    (low.starts_with("https://") && s.len() > 12 && !s.contains(char::is_whitespace) || file).then(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> i64 {
        stamp(s).unwrap().0
    }
    /// Perth, where clocks never change.
    fn perth(wall: i64) -> i64 {
        wall - 8 * 3600
    }
    fn cal(events: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{ZONE}{events}END:VCALENDAR\r\n")
    }
    const ZONE: &str = "BEGIN:VTIMEZONE\r\nTZID:Berlin\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nDTSTART:19700329T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nDTSTART:19701025T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
    fn starts(events: &str, from: &str, to: &str) -> Vec<i64> {
        let mut v: Vec<i64> = read(&cal(events), at(from), at(to), &perth).unwrap().into_iter().map(|e| e.start).collect();
        v.sort();
        v
    }
    fn z(list: &[&str]) -> Vec<i64> {
        list.iter().map(|s| at(s)).collect()
    }

    #[test]
    fn days_and_dates_agree() {
        for d in [-800_000, -1, 0, 59, 60, 20_819, 47_540] {
            assert_eq!(days(date(d)), d);
        }
        assert_eq!(at("20270101T000000"), 1_798_761_600);
        assert_eq!((span("P1DT2H30M"), span("-PT15M"), span("PT"), span("1H")), (Some(95_400), Some(-900), Some(0), None));
        assert_eq!((offset("+0530"), offset("-0800"), offset("08")), (Some(19_800), Some(-28_800), None));
    }

    #[test]
    fn reads_one_with_its_zone_and_link() {
        let text = cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Plan\\, and more\r\nDTSTART;TZID=\"Berlin\":20270705T100000\r\nDTEND;TZID=Berlin:20270705T103000\r\nDESCRIPTION:Join <https://us02web.zo\r\n om.us/j/123?pwd=a.b>\\nBye\r\nBEGIN:VALARM\r\nDESCRIPTION:no\r\nEND:VALARM\r\nEND:VEVENT\r\n");
        let v = read(&text, at("20270701"), at("20270801"), &perth).unwrap();
        assert_eq!(v, vec![Event { title: "Plan, and more".into(), start: at("20270705T080000Z"), end: at("20270705T083000Z"), place: "".into(), link: Some("https://us02web.zoom.us/j/123?pwd=a.b".into()), all_day: false }]);
        assert_eq!((name("BEGIN:VCALENDAR\r\nX-WR-CALNAME:Work\\, me\r\n"), name(&text)), (Some("Work, me".into()), None));
        assert_eq!(read("<html>", 0, 1, &perth), None);
        assert_eq!(read("", 0, 1, &perth), None);
    }

    #[test]
    fn repeats_across_the_change_of_clocks() {
        let e = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=Berlin:20260105T090000\r\nDURATION:PT1H\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\nEXDATE;TZID=Berlin:20270331T090000\r\nEND:VEVENT\r\n";
        assert_eq!(starts(e, "20270322", "20270401"), z(&["20270322T080000Z", "20270324T080000Z", "20270329T070000Z"]));
    }

    #[test]
    fn repeats_of_every_kind() {
        let one = |rule: &str, from: &str, to: &str| starts(&format!("BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20270129T100000Z\r\nDTEND:20270129T110000Z\r\nRRULE:{rule}\r\nEND:VEVENT\r\n"), from, to);
        assert_eq!(one("FREQ=MONTHLY;BYDAY=-1FR", "20270101", "20270401"), z(&["20270129T100000Z", "20270226T100000Z", "20270326T100000Z"]));
        assert_eq!(one("FREQ=MONTHLY", "20270101", "20270401"), z(&["20270129T100000Z", "20270329T100000Z"]));
        assert_eq!(one("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", "20270101", "20270301"), z(&["20270129T100000Z", "20270226T100000Z"]));
        assert_eq!(one("FREQ=DAILY;COUNT=3", "20270130", "20270401"), z(&["20270130T100000Z", "20270131T100000Z"]));
        assert_eq!(one("FREQ=DAILY;INTERVAL=2;UNTIL=20270202T100000Z", "20270101", "20270401"), z(&["20270129T100000Z", "20270131T100000Z", "20270202T100000Z"]));
        assert_eq!(one("FREQ=YEARLY", "20350101", "20360101"), z(&["20350129T100000Z"]));
        assert_eq!(one("FREQ=WEEKLY;INTERVAL=2;BYDAY=SU,FR;WKST=SU", "20270101", "20270220"), z(&["20270129T100000Z", "20270207T100000Z", "20270212T100000Z"]));
        // One we don't know happens once.
        assert_eq!(one("FREQ=HOURLY", "20270101", "20270220"), z(&["20270129T100000Z"]));
    }

    #[test]
    fn moved_and_cancelled_ones() {
        let e = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20270104T100000Z\r\nDTEND:20270104T110000Z\r\nRRULE:FREQ=DAILY;COUNT=4\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20270105T100000Z\r\nDTSTART:20270105T150000Z\r\nDTEND:20270105T160000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20270106T100000Z\r\nDTSTART:20270106T100000Z\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\n";
        assert_eq!(starts(e, "20270101", "20270201"), z(&["20270104T100000Z", "20270105T150000Z", "20270107T100000Z"]));
    }

    #[test]
    fn whole_days_begin_at_midnight_here() {
        let v = read(&cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20270126\r\nDTEND;VALUE=DATE:20270127\r\nEND:VEVENT\r\n"), at("20270101"), at("20270201"), &perth).unwrap();
        assert_eq!((v[0].start, v[0].end, v[0].all_day), (perth(at("20270126")), perth(at("20270127")), true));
    }

    #[test]
    fn only_known_services_can_be_joined() {
        for s in ["https://teams.microsoft.com/l/meetup-join/19%3a", "https://meet.google.com/abc-defg-hij", "https://acme.zoom.us/my/room", "https://acme.webex.com/acme/j.php?MTID=m1"] {
            assert_eq!(meeting(&format!("Hi ({s}).")).as_deref(), Some(s));
        }
        for s in ["http://meet.google.com/abc", "https://meet.google.com@evil.example/abc", "https://meet.google.com.evil.example/a", "https://evilzoom.us/j/1", "https://zoom.us/support", "https://meet.google.com/", "https://meet.google.com:81/abc", "https://evil.example/meet.google.com/j/1"] {
            assert_eq!(meeting(s), None, "{s}");
        }
        assert_eq!(meeting("https://support.zoom.us/hc https://zoom.us/j/5").as_deref(), Some("https://zoom.us/j/5"));
        assert_eq!(address(" webcal://a.example/b.ics ").as_deref(), Some("https://a.example/b.ics"));
        assert_eq!(address("C:\\a b\\c.ICS").as_deref(), Some("C:\\a b\\c.ICS"));
        assert_eq!((address("http://a.example/b.ics"), address("hello"), address("\\\\pc\\a.ics")), (None, None, None));
    }

    #[test]
    fn tells_once_before_and_once_when_it_begins() {
        let e = |start, title: &str| Event { title: title.into(), start, end: start + 1800, place: "".into(), link: None, all_day: false };
        let mut a = Agenda::default();
        a.set(vec![e(10_000, "B"), e(4000, "A"), e(4000, "A"), Event { all_day: true, ..e(4000, "Day") }]);
        assert_eq!(a.list.len(), 3);
        assert_eq!(a.due(3000, 10), None);
        assert_eq!(a.due(3400, 10).map(|d| (d.0.title, d.1)), Some(("A".into(), Stage::Soon)));
        assert_eq!(a.due(3401, 10), None);
        let again = a.list.clone();
        a.set(again); // Fetched once more.
        assert_eq!(a.due(3500, 10), None);
        assert_eq!(a.due(4000, 10).map(|d| d.1), Some(Stage::Now));
        assert_eq!(a.due(4001, 10), None);
        assert_eq!(a.due(10_200, 10), None); // Begun long ago.
        assert_eq!((a.next(4100).unwrap().title.as_str(), a.next(4700).unwrap().title.as_str(), a.meeting(4700).map(|m| (m.left, m.close))), ("A", "B", Some(("1 h 29 min".into(), false))));
        assert_eq!([until(4000, 3290), until(4000, 3999), until(4000, 4000), until(4000, 4300), until(4000, 300), until(4000, 400)], ["in 12 min", "in 1 min", "now", "for 5 min", "in 1 h 2 min", "in 1 h"]);
    }
}
