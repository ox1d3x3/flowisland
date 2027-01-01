//! What was copied lately, to copy it again. In memory only.
use super::state::Image;
use std::sync::Arc;

pub const MOST: usize = 30;
/// Bytes of all texts and pictures together.
const ROOM: usize = 48 << 20;
/// A longer text is a file rather than something to pick from a list.
pub const LONGEST: usize = 400_000;

#[derive(Clone, Debug)]
pub enum What {
    Text(Arc<str>),
    Picture {
        png: Arc<Vec<u8>>,
        size: (u32, u32),
        /// A small one, to look at.
        small: Arc<Image>,
    },
}

/// What a text is, for its sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Link,
    Mail,
    /// "#12AB34"
    Colour(u8, u8, u8),
    Picture,
}

impl What {
    fn bytes(&self) -> usize {
        match self {
            What::Text(s) => s.len(),
            What::Picture { png, small, .. } => png.len() + small.bgra.len(),
        }
    }
    fn same(&self, o: &What) -> bool {
        match (self, o) {
            (What::Text(a), What::Text(b)) => a == b,
            (What::Picture { png: a, .. }, What::Picture { png: b, .. }) => a == b,
            _ => false,
        }
    }
    pub fn kind(&self) -> Kind {
        let What::Text(s) = self else { return Kind::Picture };
        let s = s.trim();
        if s.len() > 2000 || s.contains(char::is_whitespace) || s.is_empty() {
            return Kind::Text;
        }
        if let Some(h) = s.strip_prefix('#').filter(|h| h.len() == 6) {
            if let Ok(n) = u32::from_str_radix(h, 16) {
                return Kind::Colour((n >> 16) as u8, (n >> 8) as u8, n as u8);
            }
        }
        if s.starts_with("https://") || s.starts_with("http://") {
            return Kind::Link;
        }
        match s.split_once('@') {
            Some((a, b)) if !a.is_empty() && b.contains('.') && !b.contains(['@', '/', ':']) && !b.starts_with('.') && !b.ends_with('.') => Kind::Mail,
            _ => Kind::Text,
        }
    }
    /// One line of it.
    pub fn line(&self) -> String {
        match self {
            What::Text(s) => s.chars().skip_while(|c| c.is_whitespace()).take(1000).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect(),
            What::Picture { .. } => "Picture".into(),
        }
    }
    pub fn about(&self) -> String {
        match self {
            What::Picture { size, .. } => format!("{} × {}", size.0, size.1),
            What::Text(s) => match self.kind() {
                Kind::Link => "Link".into(),
                Kind::Mail => "E-mail address".into(),
                Kind::Colour(..) => "Colour".into(),
                _ => match (s.trim().lines().count(), s.chars().count()) {
                    (0 | 1, 1) => "1 character".into(),
                    (0 | 1, n) => format!("{n} characters"),
                    (l, _) => format!("{l} lines"),
                },
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub id: u64,
    pub what: What,
    /// Unix seconds.
    pub at: i64,
}

/// The newest first.
#[derive(Clone, Debug, Default)]
pub struct Clips {
    pub list: Vec<Clip>,
    last: u64,
}

impl Clips {
    /// The same again only moves to the front.
    pub fn add(&mut self, what: What, at: i64) {
        if matches!(&what, What::Text(s) if s.trim().is_empty() || s.len() > LONGEST) {
            return;
        }
        self.list.retain(|c| !c.what.same(&what));
        self.last += 1;
        self.list.insert(0, Clip { id: self.last, what, at });
        self.list.truncate(MOST);
        let mut room = ROOM;
        let fits = self.list.iter().take_while(|c| {
            let b = c.what.bytes();
            let ok = b <= room;
            room = room.saturating_sub(b);
            ok
        }).count();
        self.list.truncate(fits);
    }
    pub fn get(&self, id: u64) -> Option<&Clip> {
        self.list.iter().find(|c| c.id == id)
    }
    /// It was copied again.
    pub fn first(&mut self, id: u64, at: i64) {
        if let Some(i) = self.list.iter().position(|c| c.id == id) {
            let c = self.list.remove(i);
            self.list.insert(0, Clip { at, ..c });
        }
    }
    pub fn drop(&mut self, id: u64) {
        self.list.retain(|c| c.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> What {
        What::Text(s.into())
    }
    fn picture(n: usize, first: u8) -> What {
        let mut png = vec![0; n];
        png[0] = first;
        What::Picture { png: png.into(), size: (1920, 1080), small: Arc::new(Image { w: 0, h: 0, bgra: vec![] }) }
    }

    #[test]
    fn newest_first_and_nothing_twice() {
        let mut c = Clips::default();
        for s in ["a", "b", " \n", "a", "c"] {
            c.add(text(s), 1);
        }
        let lines = |c: &Clips| c.list.iter().map(|c| c.what.line()).collect::<Vec<_>>();
        assert_eq!(lines(&c), ["c", "a", "b"]);
        let b = c.list[2].id;
        c.first(b, 9);
        assert_eq!((lines(&c), c.list[0].at), (vec!["b".to_string(), "c".into(), "a".into()], 9));
        c.drop(b);
        assert_eq!((c.list.len(), c.get(b).is_none()), (2, true));
        (0..50).for_each(|i| c.add(text(&i.to_string()), 1));
        assert_eq!(c.list.len(), MOST);
        c.add(text(&"x".repeat(LONGEST + 1)), 1);
        assert_eq!(c.list[0].what.line(), "49");
    }

    #[test]
    fn pictures_do_not_fill_the_memory() {
        let mut c = Clips::default();
        (0..4).for_each(|i| c.add(picture(20 << 20, i), 1));
        assert_eq!(c.list.len(), 2);
        c.add(picture(20 << 20, 3), 1); // The same once more.
        assert_eq!((c.list.len(), c.list[0].what.about()), (2, "1920 × 1080".into()));
        c.add(picture(ROOM + 1, 3), 1);
        assert!(c.list.is_empty());
    }

    #[test]
    fn knows_what_a_text_is() {
        for (s, k) in [("https://a.example/b c", Kind::Text), (" https://a.example/b\n", Kind::Link), ("sam@mail.example", Kind::Mail), ("@sam", Kind::Text), ("a@b", Kind::Text), ("#FF8000", Kind::Colour(255, 128, 0)), ("#FF80zz", Kind::Text), ("#é1234", Kind::Text)] {
            assert_eq!(text(s).kind(), k, "{s}");
        }
        assert_eq!((text("  one\n\ttwo  three\n").line(), text("one\ntwo").about(), text("one").about()), ("one two three".into(), "2 lines".into(), "3 characters".into()));
        assert_eq!(text(&"é".repeat(500)).line().chars().count(), 200);
        assert_eq!(text(&"word ".repeat(100_000)).line().chars().count(), 200);
    }
}
