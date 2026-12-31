//! Files that a browser is still downloading, told by what is in the Downloads folder.

/// What browsers add to the name until a file is complete: Chrome and its relatives, Firefox, Opera, others.
const UNFINISHED: [&str; 4] = [".crdownload", ".part", ".opdownload", ".download"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Download {
    /// The unfinished file.
    pub file: String,
    /// The name it will have, or empty while the browser doesn't tell.
    pub name: String,
    pub got: u64,
    /// Bytes a second, evened out.
    pub speed: f32,
    /// When `got` last grew.
    grew: f64,
    at: f64,
}

impl Download {
    pub fn title(&self) -> &str {
        if self.name.is_empty() { "Download" } else { &self.name }
    }

    /// Nothing came for a while: paused, or left behind.
    pub fn still(&self, now: f64) -> bool {
        now - self.grew > 6.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub name: String,
    pub size: u64,
}

pub fn unfinished(file: &str) -> bool {
    let f = file.to_lowercase();
    UNFINISHED.iter().any(|e| f.ends_with(e))
}

#[derive(Default)]
pub struct Downloads {
    pub list: Vec<Download>,
    synced: bool,
}

impl Downloads {
    /// Takes every file in the folder with its size. Returns what is complete now.
    pub fn sync(&mut self, all: &[(String, u64)], now: f64) -> Vec<Done> {
        let first = !std::mem::replace(&mut self.synced, true);
        let mut list = Vec::new();
        for (file, size) in all.iter().filter(|f| unfinished(&f.0)) {
            let mut d = match self.list.iter().find(|d| d.file == *file) {
                Some(d) => d.clone(),
                // One that lay there already has to grow before it counts.
                None => Download { file: file.clone(), got: *size, at: now, grew: if first { f64::MIN } else { now }, ..Default::default() },
            };
            let name = final_name(file, all);
            if !name.is_empty() {
                d.name = name;
            }
            if *size != d.got || now - d.at >= 1.5 {
                let s = (size.saturating_sub(d.got)) as f32 / (now - d.at).max(0.2) as f32;
                d.speed = if d.speed == 0.0 { s } else { d.speed + (s - d.speed) * 0.35 };
                if *size > d.got {
                    d.grew = now;
                }
                (d.got, d.at) = (*size, now);
            }
            list.push(d);
        }
        // Complete once the file has its real name. Otherwise it was cancelled, or renamed under way.
        let done = self.list.iter().filter(|o| !list.iter().any(|d| d.file == o.file) && !o.name.is_empty() && !list.iter().any(|d| d.name == o.name)).filter_map(|o| {
            let f = all.iter().find(|f| f.0 == o.name && f.1 > 0 && f.1 >= o.got)?;
            Some(Done { name: f.0.clone(), size: f.1 })
        }).collect();
        self.list = list;
        done
    }

    /// Those that are really under way, the fastest first.
    pub fn active(&self, now: f64) -> Vec<&Download> {
        let mut v: Vec<&Download> = self.list.iter().filter(|d| !d.still(now)).collect();
        v.sort_by(|a, b| b.speed.total_cmp(&a.speed));
        v
    }
}

/// The name a file will have once it is complete.
fn final_name(file: &str, all: &[(String, u64)]) -> String {
    let Some((base, end)) = file.rsplit_once('.') else { return String::new() };
    if end.eq_ignore_ascii_case("part") {
        // Firefox: an empty "setup.exe" beside "setup.a1B2c3D4.part".
        let stem = base.rsplit_once('.').map_or(base, |b| b.0);
        let held = all.iter().find(|f| f.1 == 0 && (f.0 == base || f.0.rsplit_once('.').map_or(f.0.as_str(), |n| n.0) == stem));
        return held.map_or(if base.contains('.') { base.into() } else { String::new() }, |f| f.0.clone());
    }
    // Chrome calls it "Unconfirmed 123456" until it was checked.
    let unnamed = base.rsplit(' ').next().is_some_and(|n| n.len() > 3 && n.bytes().all(|b| b.is_ascii_digit())) && !base.contains('.');
    if unnamed { String::new() } else { base.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(v: &[(&str, u64)]) -> Vec<(String, u64)> {
        v.iter().map(|f| (f.0.to_string(), f.1)).collect()
    }

    #[test]
    fn chrome() {
        let mut d = Downloads::default();
        assert!(d.sync(&f(&[("old.zip", 5)]), 0.0).is_empty());
        d.sync(&f(&[("Unconfirmed 48213.crdownload", 1000)]), 1.0);
        assert_eq!(d.active(1.0)[0].title(), "Download");
        d.sync(&f(&[("setup.exe.crdownload", 1_000_000)]), 2.0);
        assert!(d.sync(&f(&[("setup.exe.crdownload", 3_000_000)]), 3.0).is_empty());
        let a = d.active(3.0)[0];
        assert_eq!((a.title(), a.got, a.speed), ("setup.exe", 3_000_000, 2_000_000.0));
        assert_eq!(d.sync(&f(&[("setup.exe", 4_000_000)]), 4.0), [Done { name: "setup.exe".into(), size: 4_000_000 }]);
        assert!(d.active(4.0).is_empty() && d.sync(&f(&[("setup.exe", 4_000_000)]), 5.0).is_empty());
    }

    #[test]
    fn firefox() {
        let mut d = Downloads::default();
        d.sync(&[], 0.0);
        d.sync(&f(&[("a b.pdf", 0), ("a b.x1Y2z3.part", 500)]), 1.0);
        assert_eq!(d.active(1.0)[0].title(), "a b.pdf");
        assert_eq!(d.sync(&f(&[("a b.pdf", 900)]), 2.0).len(), 1);
    }

    #[test]
    fn cancelled_paused_and_left_behind() {
        let mut d = Downloads::default();
        d.sync(&f(&[("left.iso.crdownload", 70)]), 0.0);
        assert!(d.active(0.0).is_empty());
        d.sync(&f(&[("left.iso.crdownload", 70), ("b.zip.crdownload", 10)]), 1.0);
        assert_eq!(d.active(1.0).len(), 1);
        d.sync(&f(&[("left.iso.crdownload", 90), ("b.zip.crdownload", 10)]), 9.0);
        assert_eq!(d.active(9.0)[0].title(), "left.iso");
        assert!(d.sync(&f(&[("left.iso.crdownload", 90)]), 10.0).is_empty());
    }
}
