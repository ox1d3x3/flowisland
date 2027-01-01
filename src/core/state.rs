//! What the island knows and what it should be showing. No drawing, no Windows calls.
use super::agenda::{Agenda, Event, Known, Meeting, Stage};
use super::audio::Audio;
use super::calendar::Calendar;
use super::clips::Clips;
use super::search::Search;
use super::lyrics::Words;
use super::device::{Device, Devices};
use super::display::Displays;
use super::downloads::Downloads;
use super::greet::Brief;
use super::headset::Status;
use super::history::History;
use super::items::When;
use super::config::Config;
use super::rank::{classify, find_code, score, Habits, Kind};
use super::rules::Rule;
use super::sensors::{Sensors, Use};
use super::shelf::Item;
use super::stats::Stats;
use super::progress::Progress;
use super::update::UpdateNews;
use super::weather::Weather;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

#[derive(Debug, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA, no row padding.
    pub bgra: Vec<u8>,
}

/// A notification as reported by Windows.
#[derive(Clone, Debug, Default)]
pub struct Raw {
    pub id: u32,
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    /// Unix seconds.
    pub time: i64,
    pub icon: Option<Arc<Image>>,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub raw: Raw,
    pub kind: Kind,
    pub code: Option<String>,
}

impl Notice {
    fn new(raw: Raw) -> Self {
        Self {
            kind: classify(&raw.app_id, &raw.app, &raw.title, &raw.body),
            code: find_code(&raw.title, &raw.body),
            raw,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_prev: bool,
    pub can_next: bool,
    pub can_seek: bool,
    /// Seconds. `position` was true at `at` (monotonic seconds).
    pub position: f64,
    pub duration: f64,
    pub rate: f64,
    pub at: f64,
    pub art: Option<Arc<Image>>,
}

impl Media {
    pub fn now_at(&self, now: f64) -> f64 {
        let p = if self.playing { self.position + (now - self.at).max(0.0) * self.rate } else { self.position };
        p.clamp(0.0, self.duration.max(0.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceNews {
    Connected,
    Disconnected,
    Low,
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hud {
    Volume { level: f32, muted: bool },
    Power { percent: u8, charging: bool },
    Device(DeviceNews, Device),
    /// Sound now plays here.
    Output(String),
    Update(UpdateNews),
    TimerDone,
    Copied,
    /// The same for something from the list of what was copied, or whether that failed.
    Clipped(bool),
    /// The microphone was muted, or not.
    Mic(bool),
    Quiet(bool),
    /// How bright a display is now, or all of them.
    Light(f32),
    NightLight(bool),
    /// An app began to use the microphone or the camera.
    Sensor(Use),
    /// A meeting comes up or begins.
    Meeting(Event, Stage),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Idle,
    Activity,
    Hud,
    Peek(u32),
    /// Volume and output, while the pointer is on the island.
    Volume,
    /// A greeting or a bit of news, while nothing else goes on.
    Brief,
    /// Small and quiet, over a game.
    Gaming,
    /// The island comes in, right after the start.
    Opening,
    Welcome,
    Expanded,
}

/// What the open panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Sound,
    /// Controls of the headset in `Island::headset`.
    Headset,
    Calendar,
    Weather,
    /// Every device with a battery.
    Devices,
    /// How the battery of the device in `Island::battery` went.
    Battery,
    /// How busy this PC is.
    Pc,
    /// Files kept at hand.
    Shelf,
    /// What was copied lately.
    Clips,
    /// The words of what plays.
    Lyrics,
    /// Something to type: an app, a sum, a timer.
    Search,
    /// Every display, with the night light.
    Screens,
    /// Everything the display in `Displays::open` can be told.
    Screen,
}

pub struct Group {
    pub app_id: String,
    /// Best first.
    pub ids: Vec<u32>,
    pub open: bool,
}

const MAX_NOTICES: usize = 100;
/// The volume card closes this long after the pointer leaves.
/// How long the island takes to come in.
pub const OPENING: f64 = 1.5;
const VOLUME_LINGER: f64 = 0.8;
const MAX_QUEUE: usize = 6;
/// A paused player stops counting as a live activity after this many seconds.
const PAUSED_LINGER: f64 = 30.0;

#[derive(Default)]
pub struct Island {
    pub notices: Vec<Notice>,
    pub media: Option<Media>,
    /// When music shows on the closed island.
    pub music: When,
    pub timer_end: Option<f64>,
    pub timer_len: f64,
    pub expanded: bool,
    pub welcome: bool,
    pub access_denied: bool,
    pub open_group: Option<String>,
    pub page: Page,
    pub devices: Devices,
    pub audio: Audio,
    /// Whose controls were opened last, by device id.
    pub headset: Option<(String, Status)>,
    /// The PC's own battery, shown beside the others.
    pub pc: Option<Device>,
    pub sensors: Sensors,
    pub stats: Stats,
    pub downloads: Downloads,
    pub progress: Progress,
    pub shelf: Vec<Item>,
    pub clips: Clips,
    pub screens: Displays,
    pub words: Words,
    pub search: Search,
    /// A game covers the display.
    pub gaming: bool,
    /// Files are being held over the island.
    pub dragged: bool,
    pub history: History,
    /// Whose battery page was opened last, by device id, and the days it shows.
    pub battery: Option<String>,
    pub days: i64,
    pub calendar: Calendar,
    pub agenda: Agenda,
    /// The calendars it comes from.
    pub calendars: Vec<Known>,
    pub meeting: Option<Meeting>,
    pub weather: Option<Weather>,
    /// Why there is no weather, for its page.
    pub no_weather: Option<&'static str>,
    pub brief: Option<Brief>,
    /// Since when it comes in. Later than now while the desktop isn't there yet.
    pub opening: Option<f64>,
    volume_until: Option<f64>,
    peek: Option<(u32, f64)>,
    queue: VecDeque<u32>,
    hud: Option<(Hud, f64)>,
    paused_at: Option<f64>,
    removed: HashSet<u32>,
    synced: bool,
    /// Only what is let through may pop up.
    pub quiet: bool,
    /// Notifications of blocked apps, in case the rule changes.
    held: Vec<Raw>,
}

impl Island {
    /// The device whose battery page is open.
    pub fn battery_device(&self) -> Option<&Device> {
        let id = self.battery.as_ref()?;
        self.pc.iter().chain(&self.devices.list).find(|d| d.id == *id)
    }

    pub fn notice(&self, id: u32) -> Option<&Notice> {
        self.notices.iter().find(|n| n.raw.id == id)
    }

    /// Takes the full current list from Windows. Returns new ones that may pop up.
    pub fn sync(&mut self, list: Vec<Raw>, cfg: &Config, now: f64) -> Vec<u32> {
        let habits = &cfg.habits;
        let present: HashSet<u32> = list.iter().map(|r| r.id).collect();
        // Once Windows confirms a removal the id may be used again.
        self.removed.retain(|id| present.contains(id));
        let mut old: HashMap<u32, Notice> = self.notices.drain(..).map(|n| (n.raw.id, n)).collect();
        let held: HashSet<u32> = self.held.drain(..).map(|r| r.id).collect();
        let mut fresh = Vec::new();
        for raw in list {
            if self.removed.contains(&raw.id) {
                continue;
            }
            if cfg.apps.rule(&raw.app_id) == Rule::Block {
                self.held.push(raw);
                continue;
            }
            match old.remove(&raw.id) {
                Some(o) if o.raw.app_id == raw.app_id && o.raw.title == raw.title && o.raw.body == raw.body => {
                    self.notices.push(o)
                }
                Some(_) => self.notices.push(Notice::new(raw)),
                None => {
                    // One whose app was blocked until now is not news.
                    if !held.contains(&raw.id) {
                        fresh.push(raw.id);
                    }
                    self.notices.push(Notice::new(raw));
                }
            }
        }
        self.notices.sort_by_key(|n| std::cmp::Reverse(n.raw.time));
        self.notices.truncate(MAX_NOTICES);
        fresh.retain(|id| self.notice(*id).is_some_and(|n| self.may_pop(n, cfg)));
        let first = !std::mem::replace(&mut self.synced, true);
        if first {
            fresh.clear(); // Already there before we started.
        }
        if !self.expanded {
            self.queue.extend(fresh.iter().copied());
        }
        let mut q: Vec<u32> = std::mem::take(&mut self.queue).into_iter().filter(|id| self.notice(*id).is_some()).collect();
        q.sort_by(|a, b| self.weight(*b, habits).total_cmp(&self.weight(*a, habits)));
        q.truncate(MAX_QUEUE); // The rest wait in the list.
        self.queue = q.into();
        // Something clearly more urgent takes over from what is on screen.
        if let (Some((cur, _)), Some(&next)) = (self.peek, self.queue.front()) {
            if self.notice(cur).is_some() && self.weight(next, habits) > self.weight(cur, habits) + 15.0 {
                self.peek = None;
            }
        }
        self.tick(now, false);
        fresh
    }

    fn may_pop(&self, n: &Notice, cfg: &Config) -> bool {
        match cfg.apps.rule(&n.raw.app_id) {
            Rule::Always => true,
            Rule::Smart => !self.quiet || cfg.quiet.lets(&n.raw.app_id, n.kind, &n.raw.title),
            Rule::Silent | Rule::Block => false,
        }
    }

    /// Applies changed rules to what is already here.
    pub fn sort_again(&mut self, cfg: &Config, now: f64) {
        let list = self.notices.iter().map(|n| n.raw.clone()).chain(self.held.iter().cloned()).collect();
        let gone = std::mem::take(&mut self.removed);
        self.sync(list, cfg, now);
        self.removed = gone;
        let out: HashSet<u32> = self.notices.iter().filter(|n| !self.may_pop(n, cfg)).map(|n| n.raw.id).collect();
        self.queue.retain(|id| !out.contains(id));
        if self.peek.is_some_and(|p| out.contains(&p.0)) {
            self.peek = None;
        }
        self.tick(now, false);
    }

    /// The pop-up on show.
    pub fn peeked(&self) -> Option<&Notice> {
        self.peek.and_then(|p| self.notice(p.0))
    }

    fn weight(&self, id: u32, habits: &Habits) -> f32 {
        self.notice(id).map_or(0.0, |n| score(n.kind, habits.affinity(&n.raw.app_id), 0.0))
    }

    /// Advances timeouts. `hold` keeps the current pop-up open (pointer over it).
    pub fn tick(&mut self, now: f64, hold: bool) {
        if let Some((id, until)) = self.peek {
            if self.notice(id).is_none() || self.expanded {
                self.peek = None;
            } else if hold {
                self.peek = Some((id, until.max(now + 1.5)));
            } else if now >= until {
                self.peek = None;
            }
        }
        if let Some(until) = self.volume_until {
            if hold {
                self.volume_until = Some(until.max(now + VOLUME_LINGER));
            } else if now >= until {
                self.volume_until = None;
            }
        }
        if self.opening.is_some_and(|t| now >= t + OPENING) || self.expanded {
            self.opening = None;
        }
        // Anything else that wants the island ends it, and it doesn't come back.
        if self.brief.as_mut().is_some_and(|b| !b.step(now)) || self.mode(now) != Mode::Brief {
            self.brief = None;
        }
        if let Some((Hud::Meeting(..), until)) = self.hud.as_mut().filter(|_| hold) {
            *until = until.max(now + 1.5); // It has a button to reach.
        }
        if self.hud.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.hud = None;
        }
        if self.timer_end.is_some_and(|t| now >= t) {
            self.timer_end = None;
            self.hud = Some((Hud::TimerDone, now + 6.0));
        }
        if self.expanded {
            self.queue.clear();
        }
        while self.peek.is_none() && !self.expanded && !self.welcome && self.opening.is_none() {
            let Some(id) = self.queue.pop_front() else { break };
            if let Some(n) = self.notice(id) {
                let mut t = n.kind.show_for();
                if self.queue.len() > 1 {
                    t = t.min(4.0);
                }
                self.peek = Some((id, now + t));
            }
        }
    }

    /// When `tick` next needs to run, if ever.
    pub fn next_deadline(&self, now: f64) -> Option<f64> {
        let pause = self.paused_at.map(|p| p + PAUSED_LINGER).filter(|t| *t > now);
        [self.peek.map(|p| p.1), self.volume_until, self.hud.as_ref().map(|h| h.1), self.brief.as_ref().map(|b| b.until()), self.opening.map(|t| t + OPENING).filter(|t| t.is_finite()), self.timer_end, pause, self.progress.deadline(now)]
            .into_iter()
            .flatten()
            .min_by(f64::total_cmp)
    }

    pub fn mode(&self, now: f64) -> Mode {
        if self.expanded {
            Mode::Expanded
        } else if self.opening.is_some() {
            Mode::Opening
        } else if self.welcome {
            Mode::Welcome
        } else if self.volume_until.is_some() {
            Mode::Volume
        } else if let Some((id, _)) = self.peek {
            Mode::Peek(id)
        } else if self.hud.is_some() {
            Mode::Hud
        } else if self.gaming {
            Mode::Gaming
        } else if self.live_media(now) || self.timer_end.is_some() {
            Mode::Activity
        } else if self.brief.is_some() {
            Mode::Brief
        } else {
            Mode::Idle
        }
    }

    pub fn live_media(&self, now: f64) -> bool {
        let on = self.music != When::Off;
        self.media.as_ref().is_some_and(|m| on && (self.music == When::Always || m.playing || self.paused_at.is_some_and(|p| now < p + PAUSED_LINGER)))
    }

    /// The headset whose page is open, while it is connected.
    pub fn headset_device(&self) -> Option<&Device> {
        let id = &self.headset.as_ref()?.0;
        self.devices.present().find(|d| d.id == *id)
    }

    pub fn hud(&self) -> Option<&Hud> {
        self.hud.as_ref().map(|h| &h.0)
    }

    /// Opens the volume card, which holds more than the small volume message.
    pub fn show_volume(&mut self, now: f64) {
        if self.audio.out.is_some() && !self.expanded && !self.welcome {
            self.volume_until = Some(now + 1.6);
            self.hud = None;
        }
    }

    pub fn close_volume(&mut self) {
        self.volume_until = None;
    }

    pub fn close_hud(&mut self) {
        self.hud = None;
    }

    pub fn show_hud(&mut self, hud: Hud, now: f64) {
        // Small news must not take a meeting away.
        if matches!(self.hud(), Some(Hud::Meeting(..))) && matches!(hud, Hud::Volume { .. } | Hud::Output(_) | Hud::Power { .. } | Hud::Device(DeviceNews::Connected | DeviceNews::Disconnected, _) | Hud::Sensor(_)) {
            return;
        }
        // The card already shows both.
        if self.volume_until.is_some() && matches!(hud, Hud::Volume { .. } | Hud::Output(_)) {
            return;
        }
        // A headset connecting also moves the sound to it. One message says both.
        if matches!(hud, Hud::Output(_)) && matches!(self.hud(), Some(Hud::Device(..))) {
            return;
        }
        let secs = match hud {
            Hud::Device(DeviceNews::Low, _) => 6.0,
            Hud::Device(DeviceNews::Empty, _) => 12.0,
            Hud::Device(..) => 4.0,
            Hud::Power { .. } => 3.0,
            Hud::Update(_) | Hud::Sensor(_) => 4.0,
            Hud::Output(_) => 2.2,
            Hud::Meeting(_, Stage::Soon) => 12.0,
            Hud::Meeting(_, Stage::Now) => 20.0,
            _ => 1.6,
        };
        self.hud = Some((hud, now + secs));
    }

    pub fn set_media(&mut self, m: Option<Media>, now: f64) {
        self.paused_at = match &m {
            Some(m) if !m.playing => self.paused_at.or(self.media.as_ref().filter(|o| o.playing).map(|_| now)),
            _ => None,
        };
        self.media = m;
    }

    pub fn end_peek(&mut self) {
        self.peek = None;
    }

    /// Removes locally right away; the caller also tells Windows.
    pub fn dismiss(&mut self, ids: &[u32]) {
        self.removed.extend(ids);
        self.notices.retain(|n| !ids.contains(&n.raw.id));
        self.queue.retain(|i| !ids.contains(i));
        if self.peek.is_some_and(|p| ids.contains(&p.0)) {
            self.peek = None;
        }
    }

    /// Notifications grouped by app, the most relevant group first.
    pub fn groups(&self, habits: &Habits, unix_now: i64) -> Vec<Group> {
        let s = |n: &Notice| score(n.kind, habits.affinity(&n.raw.app_id), (unix_now - n.raw.time) as f32);
        let mut all: Vec<(f32, &Notice)> = self.notices.iter().map(|n| (s(n), n)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.raw.time.cmp(&a.1.raw.time)));
        let mut out: Vec<Group> = Vec::new();
        let mut at: HashMap<&str, usize> = HashMap::new();
        for (_, n) in all {
            let i = *at.entry(&n.raw.app_id).or_insert_with(|| {
                out.push(Group {
                    app_id: n.raw.app_id.clone(),
                    ids: vec![],
                    open: self.open_group.as_deref() == Some(&n.raw.app_id),
                });
                out.len() - 1
            });
            out[i].ids.push(n.raw.id);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: u32, app: &str, title: &str) -> Raw {
        Raw { id, app_id: app.into(), app: app.into(), title: title.into(), time: 1000 + id as i64, ..Default::default() }
    }
    fn started() -> (Island, Config) {
        let (mut i, h) = (Island::default(), Config::default());
        i.sync(vec![], &h, 0.0);
        (i, h)
    }

    #[test]
    fn existing_notifications_do_not_pop_up() {
        let mut i = Island::default();
        assert!(i.sync(vec![raw(1, "a", "x")], &Config::default(), 0.0).is_empty());
        assert_eq!(i.mode(0.0), Mode::Idle);
        assert_eq!(i.notices.len(), 1);
    }

    #[test]
    fn urgent_first_then_the_rest() {
        let (mut i, h) = started();
        i.sync(vec![raw(1, "shop", "Flash sale"), raw(2, "bank", "Your code is 123456"), raw(3, "WhatsApp", "Sam")], &h, 0.0);
        assert_eq!(i.mode(0.0), Mode::Peek(2));
        i.tick(12.1, false);
        assert_eq!(i.mode(12.1), Mode::Peek(3));
        i.tick(30.0, false);
        assert_eq!(i.mode(30.0), Mode::Peek(1));
        i.tick(60.0, false);
        assert_eq!(i.mode(60.0), Mode::Idle);
        assert_eq!(i.notices.len(), 3);
    }

    #[test]
    fn urgent_interrupts_and_hover_holds() {
        let (mut i, h) = started();
        i.sync(vec![raw(1, "x", "Done")], &h, 0.0);
        i.tick(100.0, true);
        assert_eq!(i.mode(100.0), Mode::Peek(1));
        i.sync(vec![raw(1, "x", "Done"), raw(2, "Teams", "Sam is calling you")], &h, 100.0);
        assert_eq!(i.mode(100.0), Mode::Peek(2));
    }

    #[test]
    fn empty_text_is_still_shown() {
        let (mut i, h) = started();
        i.sync(vec![raw(1, "", "")], &h, 0.0);
        assert_eq!(i.mode(0.0), Mode::Peek(1));
    }

    #[test]
    fn flood_is_bounded() {
        let (mut i, h) = started();
        i.sync((0..500).map(|n| raw(n, &format!("a{}", n % 7), "t")).collect(), &h, 0.0);
        assert_eq!(i.notices.len(), 100);
        assert!(i.queue.len() <= MAX_QUEUE);
        assert_eq!(i.groups(&h.habits, 2000).len(), 7);
        let mut t = 0.0;
        while i.mode(t) != Mode::Idle {
            t += 1.0;
            i.tick(t, false);
            assert!(t < 40.0);
        }
    }

    #[test]
    fn dismissed_does_not_come_back_from_a_stale_list() {
        let (mut i, h) = started();
        i.sync(vec![raw(1, "a", "x")], &h, 0.0);
        i.dismiss(&[1]);
        assert_eq!(i.mode(0.0), Mode::Idle);
        assert!(i.sync(vec![raw(1, "a", "x")], &h, 1.0).is_empty());
        assert!(i.notices.is_empty());
        i.sync(vec![], &h, 2.0);
        assert_eq!(i.sync(vec![raw(1, "a", "new")], &h, 3.0), vec![1]);
    }

    #[test]
    fn removed_elsewhere_closes_the_popup() {
        let (mut i, h) = started();
        i.sync(vec![raw(1, "a", "x")], &h, 0.0);
        i.sync(vec![], &h, 1.0);
        assert_eq!(i.mode(1.0), Mode::Idle);
    }

    #[test]
    fn groups_follow_urgency_and_habits() {
        let (mut i, mut h) = started();
        i.sync(vec![raw(1, "x", "a"), raw(2, "y", "b"), raw(3, "x", "c")], &h, 0.0);
        for _ in 0..8 {
            h.habits.record("y", true);
        }
        let g = i.groups(&h.habits, 1003);
        assert_eq!((g[0].app_id.as_str(), g[1].ids.clone()), ("y", vec![3, 1]));
    }

    #[test]
    fn volume_card_opens_holds_and_closes() {
        let (mut i, h) = started();
        i.show_volume(0.0);
        assert_eq!(i.mode(0.0), Mode::Idle); // No sound device.
        i.audio.out = Some(Default::default());
        i.show_volume(0.0);
        i.show_hud(Hud::Volume { level: 0.5, muted: false }, 0.0);
        i.tick(50.0, true);
        assert!(i.mode(50.0) == Mode::Volume && i.hud().is_none() && i.next_deadline(50.0).is_some());
        i.sync(vec![raw(1, "a", "x")], &h, 50.0);
        i.tick(80.0, true);
        assert_eq!(i.mode(80.0), Mode::Volume); // Never pulled from under the pointer.
        i.tick(81.0, false);
        assert_eq!(i.mode(81.0), Mode::Peek(1)); // The notification waited its turn.
        i.tick(90.0, false);
        assert_eq!(i.mode(90.0), Mode::Idle);
    }

    #[test]
    fn device_news_is_not_replaced_by_the_new_output() {
        let (mut i, _) = started();
        i.show_hud(Hud::Device(DeviceNews::Connected, Device::default()), 0.0);
        i.show_hud(Hud::Output("x".into()), 0.5);
        assert!(matches!(i.hud(), Some(Hud::Device(..))));
        i.tick(5.0, false);
        i.show_hud(Hud::Output("x".into()), 5.0);
        assert_eq!(i.mode(5.0), Mode::Hud);
    }

    #[test]
    fn media_timer_and_deadlines() {
        let (mut i, _) = started();
        i.set_media(Some(Media { playing: true, duration: 100.0, rate: 1.0, ..Default::default() }), 0.0);
        assert_eq!(i.mode(0.0), Mode::Activity);
        assert_eq!(i.media.as_ref().unwrap().now_at(500.0), 100.0);
        i.set_media(Some(Media::default()), 10.0);
        assert_eq!(i.mode(20.0), Mode::Activity);
        assert_eq!(i.next_deadline(20.0), Some(40.0));
        assert_eq!(i.mode(41.0), Mode::Idle);
        i.timer_end = Some(50.0);
        i.tick(50.0, false);
        assert_eq!(i.hud(), Some(&Hud::TimerDone));
        i.tick(60.0, false);
        assert_eq!(i.next_deadline(60.0), None);
    }

    #[test]
    fn rules_and_quiet_hours() {
        let (mut i, mut c) = started();
        c.apps.set("news", "", Rule::Silent);
        c.apps.set("shop", "", Rule::Block);
        c.apps.set("work", "", Rule::Always);
        let all = |n: u32| -> Vec<Raw> { ["news", "shop", "work", "chat"].iter().enumerate().map(|(k, a)| raw(n + k as u32, a, "Sam")).collect() };
        assert_eq!(i.sync(all(10), &c, 0.0), vec![12, 13]);
        assert_eq!(i.notices.len(), 3);
        // Unblocked: it is there, without a pop-up.
        c.apps.set("shop", "", Rule::Smart);
        i.sort_again(&c, 0.0);
        assert!(i.notices.len() == 4 && matches!(i.mode(0.0), Mode::Peek(12 | 13)));
        // Blocked while on show or waiting.
        c.apps.set("work", "", Rule::Block);
        c.apps.set("chat", "", Rule::Silent);
        i.sort_again(&c, 0.0);
        assert!(i.mode(0.0) == Mode::Idle && i.notices.len() == 3);
        // Quiet: only the ones let through.
        c.apps.set("work", "", Rule::Always);
        c.apps.set("chat", "", Rule::Smart);
        i.quiet = true;
        i.sync(vec![], &c, 1.0);
        assert_eq!(i.sync(all(20), &c, 2.0), vec![22]);
        c.quiet.people.push("sam".into());
        i.sync(vec![], &c, 3.0);
        assert_eq!(i.sync(all(30), &c, 4.0), vec![31, 32, 33]);
        // Dismissed ones stay away when rules change.
        i.dismiss(&[32]);
        i.sort_again(&c, 5.0);
        assert!(i.sync(all(30), &c, 6.0).is_empty() && i.notice(32).is_none());
    }
}
