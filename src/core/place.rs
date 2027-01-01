//! Where FlowIsland may live. Folders that people tidy up are no home for a program.

/// A folder name as Windows compares it.
fn plain(p: &str) -> String {
    p.trim_start_matches(r"\\?\").replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Whether `dir` is one of these folders or lies somewhere in one.
pub fn within(dir: &str, those: &[String]) -> bool {
    let d = plain(dir);
    those.iter().map(|t| plain(t)).any(|t| !t.is_empty() && (d == t || d.strip_prefix(&t).is_some_and(|r| r.starts_with('\\'))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_no_home() {
        let those = [r"C:\Users\Me\OneDrive\Desktop".to_string(), r"\\?\C:\Users\Me\Downloads".into(), String::new()];
        assert!(within(r"\\?\C:\Users\Me\Downloads", &those));
        assert!(within(r"c:\users\me\downloads\", &those));
        assert!(within(r"C:\Users\Me\Downloads\FlowIsland-1.17.0", &those));
        assert!(within(r"C:\Users\Me\OneDrive\desktop\apps\x", &those));
        assert!(!within(r"C:\Users\Me\Downloads2", &those));
        assert!(!within(r"D:\Apps\FlowIsland", &those));
        assert!(!within(r"C:\Users\Me", &those));
    }
}
