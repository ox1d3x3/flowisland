//! Leaves out of a report what is nobody else's business. The report ends up in public.
use super::config::Config;

/// The settings without towns, people, files and apps.
pub fn settings(c: &Config) -> String {
    let left_out = format!(
        "Left out: town set {}, people {}, files {}, sound profiles {}, apps {}, devices hidden {}",
        c.place.is_some(), c.quiet.people.len(), c.shelf.len(), c.profiles.len(), c.apps.count(), c.hidden_devices.len()
    );
    let mut c = c.clone();
    (c.place, c.apps, c.habits) = (None, Default::default(), Default::default());
    c.quiet.people.clear();
    c.name.clear();
    c.shelf.clear();
    c.profiles.clear();
    c.hidden_devices.clear();
    format!("{}\n{left_out}", c.text())
}

/// Words that must not appear, however they got there: names, towns, files.
pub fn secrets(c: &Config, more: &[String]) -> Vec<String> {
    let mut v: Vec<String> = more.to_vec();
    for f in &c.shelf {
        v.push(f.clone());
        v.extend(f.rsplit(['\\', '/']).next().map(String::from));
    }
    v.extend(c.place.iter().map(|p| p.name.clone()));
    v.extend(c.quiet.people.iter().cloned());
    v.push(c.name.clone());
    v.extend(c.profiles.iter().map(|p| p.name.clone()));
    // Very short ones would tear other words apart.
    v.retain(|s| s.trim().chars().count() > 2);
    v.sort_by_key(|s| std::cmp::Reverse(s.len()));
    v.dedup();
    v
}

/// The text without those words, and without the names in "Sam's AirPods".
pub fn clean(text: &str, secrets: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut l = line.to_string();
        for s in secrets {
            l = without(&l, s);
        }
        let words: Vec<String> = l.split(' ').map(|w| {
            let bare = w.trim_start_matches(['"', '(', '[']);
            let whose = bare.strip_suffix("'s").or_else(|| bare.strip_suffix("\u{2019}s"));
            match whose {
                Some(n) if n != "PC" && n.chars().next().is_some_and(char::is_uppercase) => format!("{}Someone's", &w[..w.len() - bare.len()]),
                _ => w.into(),
            }
        }).collect();
        out += &words.join(" ");
        out.push('\n');
    }
    out
}

/// Takes `s` out wherever it stands as a word of its own, in capitals or not.
fn without(text: &str, s: &str) -> String {
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let (t, s): (Vec<char>, Vec<char>) = (text.chars().collect(), s.chars().map(fold).collect());
    let (mut out, mut i) = (String::new(), 0);
    while i < t.len() {
        let end = i + s.len();
        let alone = |c: Option<&char>| c.is_none_or(|c| !c.is_alphanumeric());
        if end <= t.len() && t[i..end].iter().map(|c| fold(*c)).eq(s.iter().copied()) && alone(t.get(end)) && (i == 0 || alone(t.get(i - 1))) {
            out += "[left out]";
            i = end;
        } else {
            out.push(t[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::weather::Place;

    #[test]
    fn says_nothing_private() {
        let mut c = Config { place: Some(Place { name: "Smallville".into(), lat: 1.5, lon: 2.5 }), shelf: vec![r"C:\Users\samdoe\Tax 2026.pdf".into()], ..Default::default() };
        c.quiet.people.push("Aunt May".into());
        c.apps.met("bank.app", "My Bank", 1);
        let s = settings(&c);
        assert!(["Smallville", "Tax", "May", "Bank", "bank", "samdoe", "2.5"].iter().all(|w| !s.contains(w)), "{s}");
        assert!(s.contains("people 1, files 1") && s.contains("\"motion\""));
        let log = "could not open C:\\Users\\SamDoe\\x: tax 2026.pdf\n  Sam\u{2019}s AirPods (Earbuds)\nThis PC's battery\nnear smallville, Mayor [\"Sam's Ear\"]";
        assert_eq!(clean(log, &secrets(&c, &["samdoe".into()])), "could not open C:\\Users\\[left out]\\x: [left out]\n  Someone's AirPods (Earbuds)\nThis PC's battery\nnear [left out], Mayor [\"Someone's Ear\"]\n");
    }
}
