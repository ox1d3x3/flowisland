//! What the closed island shows, when, and in which order.
use super::stats::{part, Load, Reading, Stats};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Thing {
    Time,
    Date,
    Weather,
    Batteries,
    Meeting,
    Processor,
    Graphics,
    Memory,
    Network,
    Disk,
    Volume,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum When {
    /// Also beside music and a timer, and while the island hides.
    Always,
    /// When it says something new. What that is depends on the thing.
    #[default]
    Needed,
    Off,
}

impl When {
    pub const ALL: [(&'static str, When); 3] = [("Always", When::Always), ("When needed", When::Needed), ("Off", When::Off)];
}

/// This much of a part of the PC in use is worth a look.
const BUSY: f32 = 0.8;
const FULL: f32 = 0.9;
/// Bytes a second, both ways together.
const FAST: f32 = 1_048_576.0;
/// Seconds to look back, so that nothing comes and goes with every reading.
const LATELY: f64 = 10.0;

impl Thing {
    /// Everything, in the order it has at first.
    pub const ALL: [Thing; 11] = [Thing::Time, Thing::Date, Thing::Weather, Thing::Batteries, Thing::Meeting, Thing::Processor, Thing::Graphics, Thing::Memory, Thing::Network, Thing::Disk, Thing::Volume];

    pub fn name(self) -> &'static str {
        match self {
            Thing::Time => "Time",
            Thing::Date => "Date",
            Thing::Weather => "Weather",
            Thing::Batteries => "Batteries",
            Thing::Processor => "Processor",
            Thing::Graphics => "Graphics",
            Thing::Memory => "Memory",
            Thing::Network => "Network",
            Thing::Disk => "Free disk space",
            Thing::Volume => "Volume",
            Thing::Meeting => "Next meeting",
        }
    }

    /// What "when needed" means here.
    pub fn need(self) -> &'static str {
        match self {
            Thing::Time | Thing::Date | Thing::Weather => "Needed while nothing else is going on",
            Thing::Batteries => "Needed when one is low or charging",
            Thing::Processor | Thing::Graphics | Thing::Memory => "Needed when over 80% is in use",
            Thing::Network => "Needed above 1 MB a second",
            Thing::Disk => "Needed when the disk is almost full",
            Thing::Volume => "Needed while the sound is off",
            Thing::Meeting => "Needed from half an hour before it begins",
        }
    }

    pub fn load(self) -> Option<Load> {
        Some(match self {
            Thing::Processor => Load::Cpu,
            Thing::Graphics => Load::Gpu,
            Thing::Memory => Load::Memory,
            Thing::Network => Load::Net,
            _ => return None,
        })
    }

    /// Whether it comes from the readings of this PC.
    pub fn read(self) -> bool {
        self.load().is_some() || self == Thing::Disk
    }

    /// Whether the readings say that it matters now.
    pub fn pressing(self, s: &Stats, now: f64) -> bool {
        let over = |f: fn(&Reading) -> f32, least: f32| s.held(now - LATELY, |r| f(r) >= least);
        match self {
            Thing::Processor => over(|r| r.cpu, BUSY),
            Thing::Graphics => over(|r| r.gpu.unwrap_or(0.0), BUSY),
            Thing::Memory => over(|r| r.memory_part(), BUSY),
            Thing::Network => over(|r| r.net.0 + r.net.1, FAST),
            Thing::Disk => s.now().is_some_and(|r| part(r.disk) >= FULL),
            _ => false,
        }
    }

    fn at_first(self) -> When {
        match self {
            Thing::Time | Thing::Date | Thing::Weather | Thing::Meeting => When::Needed,
            Thing::Batteries => When::Always,
            _ => When::Off,
        }
    }

    /// What it becomes when it is just switched on.
    pub fn on(self) -> When {
        if self.at_first() == When::Off { When::Always } else { self.at_first() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub what: Thing,
    pub when: When,
}

/// Sets of items to start from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Little,
    Usual,
    All,
}

/// Everything there is, once each.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Items(Vec<Item>);

impl Default for Items {
    fn default() -> Self {
        Self(Thing::ALL.map(|what| Item { what, when: what.at_first() }).into())
    }
}

impl Items {
    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.0.iter()
    }

    pub fn when(&self, t: Thing) -> When {
        self.0.iter().find(|i| i.what == t).map_or(When::Off, |i| i.when)
    }

    pub fn shows(&self, t: Thing) -> bool {
        self.when(t) != When::Off
    }

    pub fn set(&mut self, t: Thing, w: When) {
        self.0.iter_mut().filter(|i| i.what == t).for_each(|i| i.when = w);
    }

    /// Puts one in this place and lets the others move up.
    pub fn place(&mut self, t: Thing, to: usize) {
        if let Some(from) = self.0.iter().position(|i| i.what == t) {
            let i = self.0.remove(from);
            self.0.insert(to.min(self.0.len()), i);
        }
    }

    /// The order stays.
    pub fn choose(&mut self, s: Set) {
        for i in &mut self.0 {
            i.when = match s {
                Set::Little if i.what == Thing::Time => When::Needed,
                Set::Little if i.what == Thing::Batteries => When::Needed,
                Set::Little => When::Off,
                Set::Usual => i.what.at_first(),
                Set::All => When::Always,
            };
        }
    }

    /// From the switches that versions before 1.16 had.
    pub fn from_switches(v: &Value) -> Self {
        let mut all = Self::default();
        for (key, t) in [("time", Thing::Time), ("date", Thing::Date), ("weather", Thing::Weather), ("island_batteries", Thing::Batteries), ("load", Thing::Processor), ("load_gpu", Thing::Graphics), ("load_memory", Thing::Memory), ("load_net", Thing::Network)] {
            if let Some(on) = v[key].as_bool() {
                all.set(t, if on { t.on() } else { When::Off });
            }
        }
        all
    }

    /// Leaves out what this version doesn't know or has twice, and adds what is missing.
    fn mend(v: Value) -> Self {
        let mut all: Vec<Item> = vec![];
        for i in v.as_array().into_iter().flatten() {
            let Ok(what) = serde_json::from_value::<Thing>(i["what"].clone()) else { continue };
            if all.iter().all(|a| a.what != what) {
                all.push(Item { what, when: serde_json::from_value(i["when"].clone()).unwrap_or(what.at_first()) });
            }
        }
        for what in Thing::ALL {
            if all.iter().all(|a| a.what != what) {
                // Not at the end, where the first thing to go is when room is short.
                let beside = all.iter().position(|a| what == Thing::Meeting && a.what == Thing::Batteries);
                all.insert(beside.map_or(all.len(), |b| b + 1), Item { what, when: what.at_first() });
            }
        }
        Self(all)
    }
}

impl<'de> Deserialize<'de> for Items {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Value::deserialize(d).map(Self::mend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_order_and_survives_other_versions() {
        let mut a = Items::default();
        a.place(Thing::Volume, 0);
        a.place(Thing::Time, 99);
        a.set(Thing::Memory, When::Needed);
        let b: Items = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(a, b);
        assert_eq!((b.0[0].what, b.0[10].what, b.when(Thing::Memory)), (Thing::Volume, Thing::Time, When::Needed));
        let c: Items = serde_json::from_value(json!([{"what": "Date", "when": "Always"}, {"what": "Moon"}, {"what": "Date", "when": "Off"}, {"what": "Disk", "when": "Never"}, 4])).unwrap();
        assert_eq!((c.0.len(), c.0[0].what, c.0[1].what, c.when(Thing::Date), c.when(Thing::Disk)), (11, Thing::Date, Thing::Disk, When::Always, When::Off));
        assert_eq!(serde_json::from_value::<Items>(json!("broken")).unwrap(), Items::default());
    }

    #[test]
    fn takes_over_the_old_switches() {
        let a = Items::from_switches(&json!({"time": false, "weather": true, "island_batteries": false, "load": true, "load_gpu": false}));
        for (t, w) in [(Thing::Time, When::Off), (Thing::Date, When::Needed), (Thing::Weather, When::Needed), (Thing::Batteries, When::Off), (Thing::Processor, When::Always), (Thing::Graphics, When::Off)] {
            assert_eq!(a.when(t), w, "{t:?}");
        }
    }

    #[test]
    fn load_shows_when_it_lasts() {
        let mut s = Stats::default();
        let r = |cpu| Reading { cpu, disk: (95, 100), ..Default::default() };
        for (t, cpu) in [(0.0, 0.1), (2.0, 0.95), (4.0, 0.2)] {
            s.push(r(cpu), t);
        }
        assert!(!Thing::Processor.pressing(&s, 4.0)); // Only for a moment.
        assert!(Thing::Disk.pressing(&s, 4.0) && !Thing::Memory.pressing(&s, 4.0));
        s.push(r(0.9), 6.0);
        s.push(r(0.9), 8.0);
        assert!(Thing::Processor.pressing(&s, 8.0) && Thing::Processor.pressing(&s, 15.0) && !Thing::Processor.pressing(&s, 19.0));
    }
}
