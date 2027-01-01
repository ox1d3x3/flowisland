//! Fetches the weather, on a thread of its own and only while it is wanted.
use super::update::get;
use super::{wait, Msg, Ui};
use crate::core::weather::{forecast_url, found, read, search_url, Place, Weather};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};

pub enum Cmd {
    /// Whether to fetch it at all, and for where. None is wherever Windows says this PC is.
    Want(bool, Option<Place>),
    /// A town the user typed.
    Find(String),
    /// The page was opened, or the PC woke up.
    Fresh,
}

pub enum News {
    Now(Weather),
    /// The town was found: remember it.
    Place(Place),
    NoSuchPlace(String),
    /// Windows doesn't share the location, so a town is needed.
    NoLocation,
    Failed,
}

const EVERY: Duration = Duration::from_secs(30 * 60);
const SOON: Duration = Duration::from_secs(5 * 60);

pub fn start(ui: Ui, on: bool, place: Option<Place>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let (mut on, mut place) = (on, place);
        let mut next = Instant::now() + Duration::from_millis(200);
        // Right after signing in there is often no network yet.
        let mut quick = [2, 3, 5, 10, 20, 40].map(Duration::from_secs).into_iter();
        let mut got: Option<Instant> = None;
        loop {
            let left = if on { next.saturating_duration_since(Instant::now()) } else { Duration::from_secs(86_400) };
            match rx.recv_timeout(left) {
                Ok(Cmd::Want(o, p)) => {
                    (on, place, got) = (o, p, None);
                    next = Instant::now();
                }
                Ok(Cmd::Fresh) => {
                    if got.is_none_or(|g| g.elapsed() > SOON) {
                        next = next.min(Instant::now() + Duration::from_secs(1));
                    }
                }
                Ok(Cmd::Find(name)) => {
                    let r = get(&search_url(&name), 1 << 20, &|_| ()).and_then(|b| found(&b.unwrap_or_default()));
                    let news = match r {
                        Ok(Some(p)) => {
                            (on, place) = (true, Some(p.clone()));
                            next = Instant::now();
                            News::Place(p)
                        }
                        Ok(None) => News::NoSuchPlace(name),
                        Err(e) => {
                            super::log(&format!("weather: {e}"));
                            News::Failed
                        }
                    };
                    if !ui.send(Msg::Weather(news)) { return }
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) if !on => {}
                Err(RecvTimeoutError::Timeout) => {
                    let news = fetch(place.as_ref());
                    let ok = matches!(news, News::Now(_));
                    if ok { got = Some(Instant::now()) }
                    // Windows' answer about the location rarely changes by itself.
                    let usual = if ok || matches!(news, News::NoLocation) { EVERY } else { SOON };
                    next = Instant::now() + if ok || got.is_some() { usual } else { quick.next().unwrap_or(usual) };
                    if !ui.send(Msg::Weather(news)) { return }
                }
            }
        }
    });
    tx
}

/// Whether the service answers and is understood, for the report. Asks about London, not about here.
pub fn check() -> String {
    let find = || get(&search_url("London"), 1 << 20, &|_| ()).and_then(|b| found(&b.unwrap_or_default()))?.ok_or("no London".into());
    let place: Result<Place, String> = find();
    match place.map(|p| fetch(Some(&p))) {
        Ok(News::Now(w)) => format!("reached: {} {}, {} hours and {} days ahead", w.place, crate::core::weather::degrees(w.temp, false), w.hours.len(), w.days.len()),
        Ok(_) => "did not answer as expected, see the log".into(),
        Err(e) => format!("not reached: {e}"),
    }
}

fn fetch(place: Option<&Place>) -> News {
    let here;
    let p = match place {
        Some(p) => p,
        None => match locate() {
            Some(p) => { here = p; &here }
            None => return News::NoLocation,
        },
    };
    match get(&forecast_url(p.lat, p.lon), 1 << 20, &|_| ()).and_then(|b| read(&b.ok_or("nothing there")?, &p.name)) {
        Ok(w) => News::Now(w),
        Err(e) => {
            super::log(&format!("weather: {e}"));
            News::Failed
        }
    }
}

/// Roughly where this PC is, if the user lets desktop apps know.
fn locate() -> Option<Place> {
    if wait(Geolocator::RequestAccessAsync()).ok()? != GeolocationAccessStatus::Allowed {
        return None;
    }
    let g = Geolocator::new().ok()?;
    let _ = g.SetDesiredAccuracyInMeters(None);
    let p = wait(g.GetGeopositionAsync()).ok()?.Coordinate().ok()?.Point().ok()?.Position().ok()?;
    Some(Place { name: "My location".into(), lat: p.Latitude, lon: p.Longitude })
}
