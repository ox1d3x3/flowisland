//! Writes files on a thread of its own. A disk that is asleep, or a virus scanner, must not hold up the picture.
use std::path::PathBuf;
use std::sync::mpsc::{channel, sync_channel, Sender, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;

enum Job {
    Write(PathBuf, String),
    Tell(SyncSender<()>),
}

fn send(j: Job) {
    static TO: OnceLock<Sender<Job>> = OnceLock::new();
    let _ = TO.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            for j in rx {
                match j {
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

pub fn write(path: PathBuf, text: String) {
    send(Job::Write(path, text));
}

/// Waits until everything is written, but not for ever.
pub fn finish() {
    let (tx, rx) = sync_channel(1);
    send(Job::Tell(tx));
    let _ = rx.recv_timeout(Duration::from_secs(5));
}
