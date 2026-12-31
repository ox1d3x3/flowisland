//! Files kept at hand on the island. Only where they are is remembered; they stay where they are.
use super::state::Image;
use std::sync::Arc;

pub const MOST: usize = 30;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub path: String,
    pub folder: bool,
    /// Known once it was looked at.
    pub size: Option<u64>,
    pub gone: bool,
    pub icon: Option<Arc<Image>>,
}

impl Item {
    pub fn name(&self) -> &str {
        self.path.trim_end_matches('\\').rsplit('\\').next().filter(|s| !s.is_empty()).unwrap_or(&self.path)
    }
}

/// Puts these first, without having any twice. Returns whether anything changed.
pub fn add(shelf: &mut Vec<String>, new: Vec<String>) -> bool {
    let was = shelf.clone();
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    for p in new.into_iter().rev().filter(|p| !p.is_empty()) {
        shelf.retain(|s| !same(s, &p));
        shelf.insert(0, p);
    }
    shelf.truncate(MOST);
    *shelf != was
}

/// What is on the shelf, with everything already known about it.
pub fn items(shelf: &[String], known: &[Item]) -> Vec<Item> {
    shelf.iter().map(|p| known.iter().find(|i| i.path == *p).cloned().unwrap_or(Item { path: p.clone(), ..Default::default() })).collect()
}

/// "3 files", "1 folder", "4 things".
pub fn count(v: &[Item]) -> String {
    let what = match (v.iter().all(|i| i.folder), v.iter().any(|i| i.folder)) {
        (true, true) => "folder",
        (_, false) => "file",
        _ => "item",
    };
    format!("{} {what}{}", v.len(), if v.len() == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_once_and_the_newest_first() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut s = vec![];
        assert!(add(&mut s, p(&["C:\\a.txt", "C:\\b.txt"])));
        assert!(add(&mut s, p(&["C:\\c", "c:\\A.TXT"])));
        assert_eq!(s, p(&["C:\\c", "c:\\A.TXT", "C:\\b.txt"]));
        assert!(!add(&mut s, p(&["C:\\c"])) && !add(&mut s, vec![]));
        add(&mut s, (0..40).map(|i| format!("D:\\{i}")).collect());
        assert_eq!((s.len(), s[0].as_str()), (MOST, "D:\\0"));
    }

    #[test]
    fn names() {
        let i = |p: &str, folder| Item { path: p.into(), folder, ..Default::default() };
        assert_eq!([i("C:\\x\\a b.txt", false).name(), i("C:\\x\\dir\\", true).name(), i("C:\\", true).name()], ["a b.txt", "dir", "C:"]);
        assert_eq!(count(&[i("a", false)]), "1 file");
        assert_eq!(count(&[i("a", true), i("b", true)]), "2 folders");
        assert_eq!(count(&[i("a", true), i("b", false)]), "2 items");
        let known = Item { size: Some(5), ..i("b", false) };
        assert_eq!(items(&["a".into(), "b".into()], &[known])[1].size, Some(5));
    }
}
