//! Files that must survive a crash or a power cut.
use serde::de::DeserializeOwned;
use std::io::Write;
use std::path::Path;
use std::{fs, io};

/// Replaces the file at once, and only when the new text is safely on the disk.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    write_bytes(path, text.as_bytes())
}

pub fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)
}

/// What is in the file. One that can't be understood is kept beside it, since the next save replaces it.
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T, Option<String>> {
    let s = fs::read_to_string(path).map_err(|_| None)?;
    serde_json::from_str(&s).map_err(|_| {
        let _ = fs::copy(path, path.with_extension("bad.json"));
        Some(s)
    })
}
