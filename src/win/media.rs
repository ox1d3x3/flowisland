//! Follows whatever Windows considers the current media player.
use super::{load_image, now, wait, Msg, Ui};
use crate::core::state::{Image, Media};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;
use windows::core::Result;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

pub enum Cmd {
    SessionChanged,
    Changed,
    PlayPause,
    Next,
    Prev,
    Seek(f64),
}

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let me = tx.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // Right after signing in Windows may not be ready yet.
        let mut told = false;
        let mut pause = 1;
        let manager = loop {
            match wait(Manager::RequestAsync()) {
                Ok(m) => break m,
                Err(e) => {
                    if !std::mem::replace(&mut told, true) {
                        super::log(&format!("media controls unavailable: {e}"));
                    }
                    std::thread::sleep(Duration::from_secs(pause));
                    pause = (pause * 2).min(10);
                }
            }
        };
        let t = me.clone();
        let _ = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t.send(Cmd::SessionChanged);
            Ok(())
        }));
        let mut session: Option<(Session, [i64; 3])> = None;
        let mut art: (String, Option<Arc<Image>>) = Default::default();
        let mut switch = true;
        loop {
            let work = super::watch::work("media");
            if std::mem::take(&mut switch) {
                if let Some((s, t)) = session.take() {
                    let _ = s.RemoveMediaPropertiesChanged(t[0]);
                    let _ = s.RemovePlaybackInfoChanged(t[1]);
                    let _ = s.RemoveTimelinePropertiesChanged(t[2]);
                }
                session = manager.GetCurrentSession().ok().and_then(|s| Some((s.clone(), follow(&s, &me).ok()?)));
                art = Default::default();
            }
            let media = session.as_ref().and_then(|(s, _)| read(s, &mut art).ok());
            // Album art often lands a moment after the title.
            let retry = media.as_ref().is_some_and(|m| m.art.is_none() && m.playing);
            if !ui.send(Msg::Media(media)) {
                return;
            }
            drop(work);
            let first = if retry { rx.recv_timeout(Duration::from_secs(3)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let mut next = match first {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // Players fire several events per change; handle them together.
            while let Some(c) = next {
                let s = session.as_ref().map(|s| &s.0);
                match (c, s) {
                    (Cmd::SessionChanged, _) => switch = true,
                    (Cmd::PlayPause, Some(s)) => drop(wait(s.TryTogglePlayPauseAsync())),
                    (Cmd::Next, Some(s)) => drop(wait(s.TrySkipNextAsync())),
                    (Cmd::Prev, Some(s)) => drop(wait(s.TrySkipPreviousAsync())),
                    (Cmd::Seek(p), Some(s)) => drop(wait(s.TryChangePlaybackPositionAsync((p * 1e7) as i64))),
                    _ => {}
                }
                next = rx.recv_timeout(Duration::from_millis(60)).ok();
            }
        }
    });
    tx
}

fn follow(s: &Session, tx: &Sender<Cmd>) -> Result<[i64; 3]> {
    let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
    Ok([
        s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Cmd::Changed); Ok(()) }))?,
        s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Cmd::Changed); Ok(()) }))?,
        s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = c.send(Cmd::Changed); Ok(()) }))?,
    ])
}

fn read(s: &Session, art: &mut (String, Option<Arc<Image>>)) -> Result<Media> {
    let p = wait(s.TryGetMediaPropertiesAsync())?;
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let mut m = Media {
        title: p.Title().map(|s| s.to_string_lossy()).unwrap_or_default(),
        artist: p.Artist().map(|s| s.to_string_lossy()).unwrap_or_default(),
        playing,
        rate: info.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.0),
        at: now(),
        ..Default::default()
    };
    if let Ok(c) = info.Controls() {
        m.can_next = c.IsNextEnabled().unwrap_or(false);
        m.can_prev = c.IsPreviousEnabled().unwrap_or(false);
        m.can_seek = c.IsPlaybackPositionEnabled().unwrap_or(false);
    }
    if let Ok(t) = s.GetTimelineProperties() {
        m.position = t.Position().map_or(0.0, |t| t.duration as f64 / 1e7);
        m.duration = t.EndTime().map_or(0.0, |t| t.duration as f64 / 1e7);
        // The position was true when the player last reported it, not now.
        // Both in units of 100 ns. Lyrics need more than whole seconds.
        let time = unsafe { GetSystemTimePreciseAsFileTime() };
        let now = ((time.dwHighDateTime as i64) << 32) | time.dwLowDateTime as i64;
        let late = (now - t.LastUpdatedTime().map_or(0, |t| t.universal_time)) as f64 / 1e7;
        if playing && (0.0..86_400.0).contains(&late) {
            m.at -= late;
        }
    }
    let key = format!("{}\n{}", m.title, m.artist);
    if art.0 != key || art.1.is_none() {
        *art = (key, p.Thumbnail().and_then(|t| load_image(&t, 400)).ok());
    }
    m.art = art.1.clone();
    Ok(m)
}
