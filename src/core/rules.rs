//! Which notifications may interrupt: a rule for each app, and quiet hours.
use super::rank::Kind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    /// Pops up, except in quiet hours.
    #[default]
    Smart,
    /// Pops up in quiet hours, too.
    Always,
    /// Only joins the list.
    Silent,
    /// Never shows in the island.
    Block,
}

impl Rule {
    pub const ALL: [(&'static str, Rule); 4] = [("Smart", Rule::Smart), ("Always show", Rule::Always), ("Silent", Rule::Silent), ("Block", Rule::Block)];
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppRule {
    pub name: String,
    pub rule: Rule,
    /// Unix day it last sent something.
    pub day: i64,
}

/// Apps kept without a rule of their own. The ones not heard from for longest go first.
const MAX_APPS: usize = 60;

/// Every app that sent something, by Windows' id for it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Apps(BTreeMap<String, AppRule>);

impl Apps {
    pub fn count(&self) -> usize {
        self.0.len()
    }
    pub fn rule(&self, id: &str) -> Rule {
        self.0.get(id).map_or(Rule::Smart, |a| a.rule)
    }

    /// Remembers an app so that it can be given a rule. True when that is news worth saving.
    pub fn met(&mut self, id: &str, name: &str, day: i64) -> bool {
        let a = self.0.entry(id.into()).or_default();
        let news = a.name != name || a.day != day;
        (a.name, a.day) = (name.into(), day);
        while self.0.values().filter(|a| a.rule == Rule::Smart).count() > MAX_APPS {
            let old = self.0.iter().filter(|(k, a)| a.rule == Rule::Smart && *k != id).min_by_key(|(_, a)| a.day).map(|(k, _)| k.clone());
            self.0.remove(&old.unwrap_or_default());
        }
        news
    }

    pub fn set(&mut self, id: &str, name: &str, rule: Rule) {
        let a = self.0.entry(id.into()).or_default();
        a.rule = rule;
        if !name.is_empty() {
            a.name = name.into();
        }
    }

    /// Id and entry by name, those with a rule of their own first.
    pub fn list(&self) -> Vec<(&String, &AppRule)> {
        let mut v: Vec<_> = self.0.iter().collect();
        v.sort_by_key(|(_, a)| (a.rule == Rule::Smart, a.name.to_lowercase()));
        v
    }

    /// Leaves only the rules.
    pub fn forget(&mut self) {
        self.0.retain(|_, a| a.rule != Rule::Smart);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    /// Switched on by hand, until it is switched off.
    pub now: bool,
    pub schedule: bool,
    /// Switched off by hand until the schedule starts it again.
    pub skip: bool,
    /// Minutes since midnight. Until an earlier time means the next morning.
    pub from: u32,
    pub to: u32,
    /// Evenings it starts on, Monday first.
    pub days: [bool; 7],
    pub calls: bool,
    pub codes: bool,
    pub alarms: bool,
    /// Whoever's name is in a title gets through.
    pub people: Vec<String>,
}

pub const MAX_PEOPLE: usize = 20;

impl Default for Quiet {
    fn default() -> Self {
        Self { now: false, schedule: false, skip: false, from: 22 * 60, to: 7 * 60, days: [true; 7], calls: true, codes: true, alarms: true, people: vec![] }
    }
}

impl Quiet {
    /// Whether it is quiet at this minute. `day` counts from Monday, 0 to 6.
    pub fn at(&mut self, day: usize, minute: u32) -> bool {
        self.skip &= self.scheduled(day, minute);
        self.now || self.scheduled(day, minute) && !self.skip
    }

    /// Switches it on or off by hand.
    pub fn toggle(&mut self, day: usize, minute: u32) {
        let (quiet, planned) = (self.at(day, minute), self.scheduled(day, minute));
        self.now = !quiet && !planned;
        self.skip = quiet && planned;
    }

    pub fn scheduled(&self, day: usize, minute: u32) -> bool {
        let on = |d: usize| self.days[d % 7];
        self.schedule && match () {
            _ if self.from < self.to => on(day) && (self.from..self.to).contains(&minute),
            // The same time twice is a whole day.
            _ => on(day) && minute >= self.from || on(day + 6) && minute < self.to,
        }
    }

    /// Whether a notification gets through all the same.
    pub fn lets(&self, app_id: &str, kind: Kind, title: &str) -> bool {
        let clock = || {
            let a = app_id.to_lowercase();
            a.contains("windowsalarms") || a.contains("clock")
        };
        self.calls && kind == Kind::Call || self.codes && kind == Kind::Code || self.alarms && clock() || self.people.iter().any(|p| names(title, p))
    }
}

/// Whether these words stand in the title one after the other, whatever their case.
fn names(title: &str, who: &str) -> bool {
    let words = |s: &str| -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect() };
    let (t, w) = (words(title), words(who));
    !w.is_empty() && t.windows(w.len()).any(|x| x == w)
}

pub fn clock(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours() {
        let mut q = Quiet::default();
        assert!(!q.at(0, 23 * 60));
        q.schedule = true;
        assert!(q.at(0, 23 * 60) && q.at(0, 0) && q.at(0, 419) && !q.at(0, 420) && !q.at(0, 1319) && q.at(0, 1320));
        // Fridays only: from Friday evening to Saturday morning.
        q.days = [false; 7];
        q.days[4] = true;
        assert!(q.at(4, 1400) && q.at(5, 60) && !q.at(4, 60) && !q.at(5, 1400));
        // Sunday night ends on Monday.
        q.days = [false; 7];
        q.days[6] = true;
        assert!(q.at(6, 1400) && q.at(0, 60) && !q.at(1, 60));
        (q.from, q.to) = (540, 1020);
        assert!(q.at(6, 540) && !q.at(6, 1020) && !q.at(0, 600));
        q.to = 540;
        assert!(q.at(6, 540) && q.at(6, 1439) && q.at(0, 539) && !q.at(0, 540));
        (q.schedule, q.now) = (false, true);
        assert!(q.at(3, 700));
        // By hand: off for tonight, on again tomorrow.
        q = Quiet { schedule: true, ..Default::default() };
        q.toggle(0, 1400);
        assert!(!q.at(0, 1401) && !q.at(1, 60) && !q.at(1, 600) && q.at(1, 1400));
        q.toggle(1, 1400);
        q.toggle(1, 1401);
        assert!(q.at(1, 1402));
        q.toggle(2, 700);
        assert!(q.at(2, 701) && q.now);
        q.toggle(2, 702);
        assert!(!q.at(2, 703) && q.at(2, 1400));
    }

    #[test]
    fn who_gets_through() {
        let mut q = Quiet { people: vec!["Ana".into(), "Leo Park".into()], ..Default::default() };
        let l = |q: &Quiet, app: &str, k, t: &str| q.lets(app, k, t);
        assert!(l(&q, "x", Kind::Call, "") && l(&q, "x", Kind::Code, "") && l(&q, "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App", Kind::Reminder, ""));
        assert!(l(&q, "x", Kind::Message, "ANA (Teams)") && l(&q, "x", Kind::Message, "Leo Park sent a photo"));
        assert!(!l(&q, "x", Kind::Message, "Banana") && !l(&q, "x", Kind::Message, "Leo") && !l(&q, "x", Kind::Reminder, "Due today"));
        (q.calls, q.codes, q.alarms, q.people) = (false, false, false, vec![" ".into()]);
        assert!(!l(&q, "clock", Kind::Call, "Ana") && !l(&q, "x", Kind::Code, ""));
    }

    #[test]
    fn apps_are_remembered_and_bounded() {
        let mut a = Apps::default();
        assert!(a.met("t", "Teams", 5) && !a.met("t", "Teams", 5) && a.met("t", "Teams", 6));
        a.set("shop", "Shop", Rule::Block);
        for i in 0..200 {
            a.met(&format!("a{i}"), "x", 10 + i);
        }
        assert_eq!(a.0.len(), MAX_APPS + 1);
        assert!(a.rule("shop") == Rule::Block && a.rule("t") == Rule::Smart && !a.0.contains_key("t") && a.0.contains_key("a199"));
        assert_eq!(a.list()[0].0, "shop");
        a.forget();
        assert_eq!(a.list().len(), 1);
        assert_eq!(clock(1335), "22:15");
    }
}
