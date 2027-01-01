//! Words of the song that plays, and when each line is sung. From LRCLIB, a free collection.
use serde::{Deserialize, Serialize};

pub const SOURCE: &str = "https://lrclib.net";
/// Seconds that one line takes to make way for the next, and how much before its time that begins.
pub const GLIDE: f64 = 0.38;
const EARLY: f64 = 0.16;

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub duration: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Found {
    /// Not looked for.
    #[default]
    Nothing,
    Looking,
    /// There are none for this song.
    None,
    /// The service can't be reached.
    Away,
    Instrumental,
    /// Without times.
    Plain(Vec<String>),
    Timed(Vec<(f64, String)>),
}

/// Where they show. Looking them up tells the collection what plays, so it starts switched off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Show {
    #[default]
    Off,
    /// Looked up once their page is opened.
    Page,
    /// The line that is sung in place of the title, too.
    Island,
}

/// The words of what plays.
#[derive(Default)]
pub struct Words {
    pub song: Option<Song>,
    pub found: Found,
    /// Where each line begins on the page, and after the last where it ends.
    pub tops: Vec<f32>,
    /// The width of the longest line on the closed island.
    pub wide: f32,
    /// Lines change at once, without a movement.
    pub still: bool,
}

impl Words {
    pub fn lines(&self) -> usize {
        match &self.found { Found::Timed(v) => v.len(), Found::Plain(v) => v.len(), _ => 0 }
    }

    pub fn line(&self, i: usize) -> &str {
        match &self.found { Found::Timed(v) => &v[i].1, Found::Plain(v) => &v[i], _ => "" }
    }

    /// Which line is sung, and how far it has come in, 0 to 1.
    pub fn sung(&self, at: f64) -> Option<(usize, f32)> {
        let Found::Timed(v) = &self.found else { return None };
        line(v, at).map(|(i, t)| (i, if self.still { 1.0 } else { t }))
    }

    /// Seconds until the next line begins to come in.
    pub fn next(&self, at: f64) -> Option<f64> {
        let Found::Timed(v) = &self.found else { return None };
        next(v, at)
    }

    /// The middle of the line that is sung, from the top of the first.
    pub fn middle(&self, at: f64) -> f32 {
        self.sung(at).and_then(|(i, _)| Some((self.tops.get(i)? + self.tops.get(i + 1)?) / 2.0)).unwrap_or(0.0)
    }

    pub fn full(&self) -> f32 {
        self.tops.last().copied().unwrap_or(0.0)
    }
}

impl Song {
    /// Players correct the length of a song a little once it plays.
    pub fn same(&self, o: &Self) -> bool {
        self.title == o.title && self.artist == o.artist && (self.duration - o.duration).abs() < 3.0
    }

    /// As the collection would have it. None for what is no song, such as a long video.
    pub fn new(title: &str, artist: &str, duration: f64) -> Option<Self> {
        let (mut title, mut artist) = (bare(title), artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string());
        // Videos have the artist in the title, and a channel in place of the artist.
        for dash in [" - ", " – ", " — "] {
            if let Some((a, t)) = title.clone().split_once(dash) {
                if !a.trim().is_empty() && !t.trim().is_empty() && !after(t) {
                    (artist, title) = (a.trim().into(), t.trim().trim_matches(['"', '“', '”']).into());
                } else if after(t) {
                    title = a.trim().into();
                }
                break;
            }
        }
        (!title.is_empty() && !artist.is_empty() && (30.0..1200.0).contains(&duration)).then_some(Self { title, artist, duration })
    }

    /// Asks for exactly this one.
    pub fn exact(&self, base: &str) -> String {
        format!("{base}/api/get?track_name={}&artist_name={}&duration={:.0}", safe(&self.title), safe(&self.artist), self.duration)
    }

    pub fn search(&self, base: &str) -> String {
        format!("{base}/api/search?track_name={}&artist_name={}", safe(&self.title), safe(&self.artist))
    }
}

/// What follows a dash and is no title: "Remastered 2011", "Live at ...".
fn after(s: &str) -> bool {
    let s = s.to_lowercase();
    ["remaster", "live", "radio edit", "single version", "mono", "stereo", "bonus track", "from ", "acoustic"].iter().any(|w| s.trim().starts_with(w)) || s.contains("remaster")
}

/// Without "(Official Video)", "[4K]", "(feat. Somebody)" and the like.
fn bare(s: &str) -> String {
    const NOISE: [&str; 15] = ["official", "video", "audio", "lyric", "visuali", "feat", "ft.", "with ", "remaster", "4k", " hd", "hd ", "hq", "explicit", "mv"];
    let mut out = s.to_string();
    for (open, close) in [('(', ')'), ('[', ']'), ('【', '】')] {
        let mut from = 0;
        while let Some(a) = out[from..].find(open).map(|a| a + from) {
            let Some(b) = out[a..].find(close).map(|b| b + a + close.len_utf8()) else { break };
            let inside = format!("{} ", out[a + open.len_utf8()..b - close.len_utf8()].to_lowercase());
            if NOISE.iter().any(|n| inside.contains(n)) || inside.trim() == "hd" {
                out.replace_range(a..b, " ");
            } else {
                from = b;
            }
        }
    }
    let low = out.to_lowercase();
    let end = [" feat. ", " ft. ", " featuring "].iter().filter_map(|w| low.find(w)).min().filter(|i| out.is_char_boundary(*i)).unwrap_or(out.len());
    out[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

fn safe(s: &str) -> String {
    s.bytes().take(200).map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: Option<bool>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

impl Answer {
    fn found(&self) -> Found {
        if let Some(v) = self.synced_lyrics.as_ref().map(|s| timed(s)).filter(|v| !v.is_empty()) {
            return Found::Timed(v);
        }
        match &self.plain_lyrics {
            Some(s) if !s.trim().is_empty() => Found::Plain(s.trim().lines().take(600).map(|l| l.trim().chars().take(200).collect()).collect()),
            _ if self.instrumental == Some(true) => Found::Instrumental,
            _ => Found::None,
        }
    }
}

pub fn read(json: &[u8]) -> Result<Found, String> {
    serde_json::from_slice::<Answer>(json).map(|a| a.found()).map_err(|e| e.to_string())
}

/// The best of several: with times, and as long as what plays.
pub fn choose(json: &[u8], duration: f64) -> Result<Found, String> {
    let all: Vec<Answer> = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let far = |a: &Answer| a.duration.map_or(99.0, |d| (d - duration).abs());
    let near = all.iter().filter(|a| far(a) <= 4.0).min_by(|a, b| {
        let rank = |a: &Answer| (a.synced_lyrics.is_none(), a.plain_lyrics.is_none());
        rank(a).cmp(&rank(b)).then(far(a).total_cmp(&far(b)))
    });
    // The words are the same in another version, only not their times.
    Ok(near.map(Answer::found).unwrap_or_else(|| match all.iter().find_map(|a| a.plain_lyrics.as_ref()) {
        Some(s) => Answer { duration: None, instrumental: None, plain_lyrics: Some(s.clone()), synced_lyrics: None }.found(),
        None => Found::None,
    }))
}

/// "[01:02.34]Words", where one line can have several times.
fn timed(s: &str) -> Vec<(f64, String)> {
    let (mut v, mut shift) = (vec![], 0.0);
    for l in s.lines() {
        let (mut rest, mut at) = (l.trim(), vec![]);
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(tag) {
                at.push(t);
            } else if let Some(o) = tag.strip_prefix("offset:").and_then(|o| o.trim().parse::<f64>().ok()) {
                shift = o / 1000.0;
            } else {
                break;
            }
            rest = after.trim_start();
        }
        let words = plain(rest);
        v.extend(at.into_iter().map(|t| (t, words.clone())));
    }
    v.iter_mut().for_each(|l: &mut (f64, String)| l.0 = (l.0 - shift).max(0.0));
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.truncate(1000);
    v
}

fn time(s: &str) -> Option<f64> {
    let (m, s) = s.split_once(':')?;
    let (m, s) = (m.parse::<u32>().ok()?, s.replace(':', ".").parse::<f64>().ok()?);
    (0.0..60.0).contains(&s).then_some(m as f64 * 60.0 + s)
}

/// Without the times of single words.
fn plain(s: &str) -> String {
    let mut out = s.to_string();
    while let Some((a, b)) = out.find('<').and_then(|a| Some((a, out[a..].find('>')? + a))) {
        if time(&out[a + 1..b]).is_none() {
            break;
        }
        out.replace_range(a..=b, "");
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

/// Which line is sung, and how far it has come in, 0 to 1.
pub fn line(v: &[(f64, String)], at: f64) -> Option<(usize, f32)> {
    let at = at + EARLY;
    let i = v.partition_point(|l| l.0 <= at).checked_sub(1)?;
    let t = ((at - v[i].0) / GLIDE).clamp(0.0, 1.0) as f32;
    Some((i, 1.0 - (1.0 - t).powi(3)))
}

/// Seconds until the next line begins to come in.
pub fn next(v: &[(f64, String)], at: f64) -> Option<f64> {
    let at = at + EARLY;
    v.get(v.partition_point(|l| l.0 <= at)).map(|l| l.0 - at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_song_in_a_title() {
        for (title, artist, t, a) in [
            ("Night Drive", "Sample Artist", "Night Drive", "Sample Artist"),
            ("Sam Artist - Night Drive (Official Music Video) [4K]", "SamArtistVEVO", "Night Drive", "Sam Artist"),
            ("Night Drive (feat. Ana)", "Sam - Topic", "Night Drive", "Sam"),
            ("Night Drive ft. Ana", "Sam", "Night Drive", "Sam"),
            ("Night Drive - Remastered 2011", "Sam", "Night Drive", "Sam"),
            ("Night Drive - 2011 Remaster", "Sam", "Night Drive", "Sam"),
            ("Night (Part Two)", "Sam", "Night (Part Two)", "Sam"),
            ("夜 【MV】", "山", "夜", "山"),
        ] {
            assert_eq!(Song::new(title, artist, 200.0), Some(Song { title: t.into(), artist: a.into(), duration: 200.0 }), "{title}");
        }
        assert_eq!((Song::new("A talk", "Somebody", 5000.0), Song::new("A", "", 200.0), Song::new("(Official Video)", "b", 200.0)), (None, None, None));
        assert_eq!(Song::new("A & é", "B", 99.6).unwrap().exact("x"), "x/api/get?track_name=A%20%26%20%C3%A9&artist_name=B&duration=100");
    }

    #[test]
    fn reads_times() {
        let v = timed("[ar:Sam]\n[offset:+500]\n[00:10.50]One\n[00:01.00][01:02.250] Two <00:01.20> and\n[00:20.00]\nnothing\n[00:70.00]bad");
        assert_eq!(v, [(0.5, "Two and".into()), (10.0, "One".into()), (19.5, "".into()), (61.75, "Two and".into())]);
        assert_eq!((line(&v, 0.0), line(&v, 30.0), line(&v, 10.0 - EARLY)), (None, Some((2, 1.0)), Some((1, 0.0))));
        assert_eq!((next(&v, 0.0).map(|n| n < 0.5), next(&v, 99.0)), (Some(true), None));
    }

    #[test]
    fn follows_the_song() {
        let mut w = Words { found: Found::Timed(vec![(1.0, "a".into()), (5.0, "b".into())]), tops: vec![0.0, 30.0, 78.0], ..Default::default() };
        assert_eq!((w.middle(0.0), w.middle(2.0), w.middle(9.0), w.full(), w.lines(), w.line(1)), (0.0, 15.0, 54.0, 78.0, 2, "b"));
        assert!(w.sung(5.0).is_some_and(|(i, t)| i == 1 && t > 0.0 && t < 1.0));
        w.still = true;
        assert_eq!(w.sung(5.0), Some((1, 1.0)));
        let s = |d| Song::new("a", "b", d).unwrap();
        assert_eq!((s(200.0).same(&s(201.0)), s(200.0).same(&s(210.0))), (true, false));
    }

    #[test]
    fn chooses_the_one_that_fits() {
        let one = |d: f64, s: Option<&str>, p: Option<&str>| serde_json::json!({"id": 1, "duration": d, "instrumental": false, "syncedLyrics": s, "plainLyrics": p});
        let pick = |v: Vec<serde_json::Value>| choose(serde_json::to_string(&v).unwrap().as_bytes(), 200.0).unwrap();
        let t = |s: &str| Found::Timed(vec![(1.0, s.into())]);
        assert_eq!(pick(vec![one(200.0, None, Some("p")), one(230.0, Some("[00:01.00]far"), None), one(203.0, Some("[00:01.00]near"), None), one(201.0, Some("[00:01.00]best"), None)]), t("best"));
        assert_eq!(pick(vec![one(230.0, Some("[00:01.00]far"), Some("words\n\nmore"))]), Found::Plain(vec!["words".into(), "".into(), "more".into()]));
        assert_eq!(pick(vec![]), Found::None);
        assert_eq!(read(br#"{"instrumental":true,"plainLyrics":null}"#), Ok(Found::Instrumental));
        assert!(read(b"<html>").is_err());
    }
}
