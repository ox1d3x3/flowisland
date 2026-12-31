//! What an update is and when to take it. No network or files here.
use serde::Deserialize;

/// Where releases are published.
pub const RELEASES: &str = "https://github.com/ox1d3x3/flowisland/releases/";
/// The largest program accepted as an update.
pub const MAX_SIZE: usize = 64 << 20;

/// `update.json`, attached to every release.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Manifest {
    pub version: String,
    /// SHA-256 of `FlowIsland.exe`, in hexadecimal.
    pub sha256: String,
}

/// Something about updates worth a message on the island.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateNews {
    /// The version now running, just after an update.
    Updated(String),
    /// Downloaded and checked.
    Ready(String),
    /// Out, but this folder can't be written to.
    Out(String),
    UpToDate,
    Failed,
}

impl UpdateNews {
    pub fn text(&self) -> String {
        match self {
            Self::Updated(v) => format!("Updated to {v}"),
            Self::Ready(v) => format!("Version {v} is ready"),
            Self::Out(v) => format!("Version {v} is out"),
            Self::UpToDate => "Up to date".into(),
            Self::Failed => "Couldn't check for updates".into(),
        }
    }
}

/// Exactly three plain numbers. The text also goes into an address, so nothing else is allowed.
pub fn version(s: &str) -> Option<[u32; 3]> {
    if s.len() > 20 || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let v: Vec<u32> = s.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// The release to move to, if it is newer than this one and has not failed here before.
pub fn newer(json: &[u8], current: &str, failed: &str) -> Result<Option<Manifest>, String> {
    let m: Manifest = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let v = version(&m.version).ok_or("bad version")?;
    if m.sha256.len() != 64 || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bad checksum".into());
    }
    Ok((Some(v) > version(current) && m.version != failed).then_some(m))
}

/// Encrypted addresses only. This PC itself is allowed for tests.
pub fn safe(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:")
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(v: &str) -> Vec<u8> {
        format!(r#"{{"version":"{v}","sha256":"{}"}}"#, "aB".repeat(32)).into_bytes()
    }

    #[test]
    fn only_moves_forward() {
        let to = |v: &str| newer(&json(v), "1.9.0", "2.0.0").unwrap().map(|m| m.version);
        assert_eq!(to("1.10.0"), Some("1.10.0".into()));
        assert_eq!(to("1.9.1"), Some("1.9.1".into()));
        assert_eq!(to("1.9.0"), None);
        assert_eq!(to("1.8.99"), None);
        assert_eq!(to("2.0.0"), None); // Failed before.
    }

    #[test]
    fn odd_answers_are_refused() {
        for v in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "../../1.2.3", "1..3", "99999999999.0.0"] {
            assert!(newer(&json(v), "1.0.0", "").is_err(), "{v}");
        }
        assert!(newer(b"<html>", "1.0.0", "").is_err());
        assert!(newer(br#"{"version":"2.0.0","sha256":"12"}"#, "1.0.0", "").is_err());
    }

    #[test]
    fn addresses() {
        assert!(safe(RELEASES) && safe("http://127.0.0.1:8000/"));
        assert!(!safe("http://example.com/") && !safe("http://127.0.0.1.example.com/"));
        assert_eq!(hex(&[0, 0xaf]), "00af");
    }

    /// Release notes come from the changelog, so a version needs its section there.
    #[test]
    fn this_version_is_in_the_changelog() {
        let head = format!("## {}", env!("CARGO_PKG_VERSION"));
        assert!(include_str!("../../CHANGELOG.md").lines().any(|l| l.trim_end() == head), "add {head}");
        assert!(version(env!("CARGO_PKG_VERSION")).is_some());
    }
}
