//! Looks up the words of what plays, on a thread of its own, and only when asked to.
use super::update::get;
use super::{Msg, Ui};
use crate::core::lyrics::{choose, read, Found, Song, SOURCE};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

/// Long enough that songs somebody skips are never asked for.
const SETTLE: Duration = Duration::from_millis(900);
const MOST: usize = 4 << 20;
const KEPT: usize = 40;

pub fn start(ui: Ui, from: Option<String>) -> Sender<Song> {
    let (tx, rx) = channel::<Song>();
    std::thread::spawn(move || {
        let base = from.unwrap_or_else(|| SOURCE.into());
        let mut kept: Vec<(Song, Found)> = vec![];
        let mut want: Option<Song> = None;
        let mut pauses = [30, 120, 600].into_iter();
        let mut pause = SETTLE;
        loop {
            let got = if want.is_some() { rx.recv_timeout(pause) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match got {
                Ok(s) => {
                    pauses = [30, 120, 600].into_iter();
                    pause = SETTLE;
                    if let Some((_, f)) = kept.iter().find(|k| k.0.same(&s)) {
                        if !ui.send(Msg::Lyrics(s, f.clone())) { return }
                        want = None;
                    } else {
                        want = Some(s);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    let Some(s) = want.take() else { continue };
                    let found = find(&base, &s).unwrap_or_else(|e| {
                        super::log(&format!("lyrics: {e}"));
                        Found::Away
                    });
                    if found == Found::Away {
                        if let Some(p) = pauses.next() {
                            (want, pause) = (Some(s.clone()), Duration::from_secs(p));
                        }
                    } else {
                        if kept.len() >= KEPT { kept.remove(0); }
                        kept.push((s.clone(), found.clone()));
                    }
                    if !ui.send(Msg::Lyrics(s, found)) { return }
                }
            }
        }
    });
    tx
}

/// Only the answer's own words end up in an error, never the song.
fn find(base: &str, s: &Song) -> Result<Found, String> {
    let exact = match get(&s.exact(base), MOST, &|_| ())? {
        Some(b) => read(&b)?,
        None => Found::None,
    };
    if matches!(exact, Found::Timed(_) | Found::Instrumental) {
        return Ok(exact);
    }
    let more = choose(&get(&s.search(base), MOST, &|_| ())?.unwrap_or_else(|| b"[]".to_vec()), s.duration)?;
    Ok(match (&more, &exact) {
        (Found::Timed(_), _) | (_, Found::None) => more,
        _ => exact,
    })
}

/// For the report: whether the collection can be reached. Asks for the same old song every time.
pub fn check() -> String {
    let s = Song { title: "Bohemian Rhapsody".into(), artist: "Queen".into(), duration: 354.0 };
    match find(SOURCE, &s) {
        Ok(Found::Timed(v)) => format!("reached: {} lines with times", v.len()),
        Ok(Found::Plain(v)) => format!("reached: {} lines without times", v.len()),
        Ok(_) => "reached, but it has no words for a well-known song".into(),
        Err(e) => format!("not reached: {e}"),
    }
}
