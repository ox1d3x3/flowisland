//! Writes files on a thread of its own. A disk that is asleep, or a virus scanner, must not hold up the picture.
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{channel, sync_channel, Sender, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;

enum Job {
    Write(PathBuf, String),
    /// For the detailed log.
    Line(String),
    Tell(SyncSender<()>),
}

fn send(j: Job) {
    static TO: OnceLock<Sender<Job>> = OnceLock::new();
    let _ = TO.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            while let Ok(j) = rx.recv() {
                let mut j = Some(j);
                // Many lines come at once; the file is opened once for all of them.
                let mut lines = String::new();
                while let Some(Job::Line(s)) = &j {
                    lines += s;
                    lines.push('\n');
                    j = rx.recv_timeout(Duration::from_millis(200)).ok();
                    if lines.len() > 64 << 10 {
                        append(&std::mem::take(&mut lines));
                    }
                }
                if !lines.is_empty() {
                    append(&lines);
                }
                let Some(j) = j else { continue };
                match j {
                    Job::Line(_) => {}
                    Job::Write(p, s) => if let Err(e) = crate::core::files::write(&p, &s) {
                        super::log(&format!("could not save {}: {e}", p.file_name().unwrap_or_default().to_string_lossy()));
                    },
                    Job::Tell(t) => drop(t.send(())),
                }
            }
        });
        tx
    }).send(j);
}

pub fn trace_files() -> [PathBuf; 2] {
    ["trace.old.txt", "trace.txt"].map(|n| super::shell::data_dir().join(n))
}

/// The two files together never take more than about 4 MB.
fn append(s: &str) {
    let [old, new] = trace_files();
    let _ = std::fs::create_dir_all(super::shell::data_dir());
    if std::fs::metadata(&new).is_ok_and(|m| m.len() > 2 << 20) {
        let _ = std::fs::rename(&new, old);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(new) {
        let _ = f.write_all(s.as_bytes());
    }
}

pub fn line(s: String) {
    send(Job::Line(s));
}

pub fn write(path: PathBuf, text: String) {
    send(Job::Write(path, text));
}

/// Waits until everything is written, but not for ever.
pub fn finish() {
    let (tx, rx) = sync_channel(1);
    send(Job::Tell(tx));
    let _ = rx.recv_timeout(Duration::from_secs(5));
}
