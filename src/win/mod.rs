mod agenda;
mod airpods;
pub mod app;
mod apps;
mod ask;
mod audio;
mod bar;
mod clips;
mod clock;
mod devices;
mod display;
mod downloads;
mod find;
mod gfx;
mod gear;
mod guard;
mod headset;
mod hid;
mod install;
mod installs;
mod keep;
mod listen;
mod lyrics;
mod media;
mod menu;
mod orders;
mod notify;
mod pages;
mod pnp;
mod screen;
mod screens;
mod quiet;
mod sensors;
mod settings;
mod shelf;
mod shell;
mod stats;
mod store;
mod system;
mod tasks;
mod trace;
mod update;
mod view;
mod watch;
mod weather;

pub use guard::crashed;
pub use shell::log;

use crate::core::audio::{Audio, Level};
use crate::core::device::Device;
use crate::core::games::Cover;
use crate::core::headset::Status;
use crate::core::lyrics::{Found, Song};
use crate::core::progress::{End, Job, Source};
use crate::core::sensors::Use;
use crate::core::state::{Image, Media, Raw};
use crate::core::shelf::Item;
use crate::core::stats::Reading;
use crate::core::update::UpdateNews;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{Error, Result, RuntimeType};
use windows::Foundation::IAsyncOperation;
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::{E_ABORT, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_WAKE: u32 = WM_APP + 1;

/// Sent from worker threads to the window.
pub enum Msg {
    Notices(Vec<Raw>),
    Access(bool),
    Media(Option<Media>),
    Weather(weather::News),
    Agenda(agenda::News),
    Clip(clips::News),
    Apps(apps::News),
    Find(find::News),
    Display(display::News),
    /// The words of this song, or why there are none.
    Lyrics(Song, Found),
    /// The output changed, by us or anyone else.
    Volume(Level),
    Mic(Level),
    Audio(Audio),
    /// Files are over the island, or left it.
    Dragged(bool),
    Dropped(Vec<String>),
    /// The files on the shelf, looked at.
    Shelf(Vec<Item>),
    /// Everything in the Downloads folder, with sizes.
    Files(Vec<(String, u64)>),
    /// How busy the PC is.
    Stats(Reading),
    /// What this source is installing, and which ended otherwise than well.
    Installs(Source, Vec<Job>, Vec<(String, End)>),
    /// Whether an app covers the whole display.
    Full(Cover),
    /// Windows' Do not disturb, or None if it can't be read. True if that was just asked for.
    Quiet(Option<String>, bool),
    /// Who uses the microphone and the camera.
    Sensors(Vec<Use>),
    Devices(Vec<Device>),
    /// About the headset whose page is open, by device id.
    Headset(String, Status),
    /// What was typed in, or none.
    Typed(Ask, Option<String>),
    /// The graphics card answers again.
    Card,
    /// Installing ended, or what went wrong.
    Installed(std::result::Result<(), install::Trouble>),
    /// The report for sending is written.
    Reported,
    /// `asked` when the user chose to check.
    Update { news: UpdateNews, asked: bool },
}

impl Msg {
    /// What it is about, for the detailed log.
    fn name(&self) -> &'static str {
        match self {
            Msg::Notices(_) => "notifications",
            Msg::Access(_) => "notification access",
            Msg::Media(_) => "media",
            Msg::Weather(_) => "weather",
            Msg::Agenda(_) => "calendars",
            Msg::Clip(_) => "clipboard",
            Msg::Apps(_) => "apps",
            Msg::Find(_) => "find",
            Msg::Display(_) => "displays",
            Msg::Lyrics(..) => "lyrics",
            Msg::Volume(_) => "volume",
            Msg::Mic(_) => "microphone level",
            Msg::Audio(_) => "sound",
            Msg::Dragged(_) => "files over the island",
            Msg::Dropped(_) => "files dropped",
            Msg::Shelf(_) => "shelf",
            Msg::Files(_) => "downloads",
            Msg::Full(_) => "full screen or not",
            Msg::Stats(_) => "load",
            Msg::Quiet(..) => "Do not disturb",
            Msg::Installs(..) => "installing",
            Msg::Sensors(_) => "microphone or camera use",
            Msg::Devices(_) => "devices",
            Msg::Headset(..) => "headset",
            Msg::Typed(..) => "typed",
            Msg::Installed(_) => "installed",
            Msg::Card => "graphics card",
            Msg::Reported => "report written",
            Msg::Update { .. } => "update",
        }
    }
}

/// What a line of text was asked for.
#[derive(Clone, Copy, Debug)]
pub enum Ask {
    Place,
    Person,
    /// A link to a calendar, or its file.
    Calendar,
    /// What to call the user.
    Name,
    /// A new name for this sound profile.
    Profile(usize),
}

#[derive(Clone)]
pub struct Ui {
    tx: Sender<Msg>,
    hwnd: isize,
}

impl Ui {
    /// Returns false once the window has gone and the worker should stop.
    pub fn send(&self, m: Msg) -> bool {
        let ok = self.tx.send(m).is_ok();
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd as _)), WM_WAKE, WPARAM(0), LPARAM(0));
        }
        ok
    }
}

/// Set while the demo is recorded, where time passes by pictures. Zero otherwise.
static FILMED: AtomicU64 = AtomicU64::new(0);

/// Monotonic seconds since start.
pub fn now() -> f64 {
    let f = FILMED.load(Relaxed);
    if f != 0 {
        return f64::from_bits(f);
    }
    static T: OnceLock<Instant> = OnceLock::new();
    T.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Stops the real clock at `t`.
pub fn film(t: f64) {
    FILMED.store(t.to_bits(), Relaxed);
}

pub fn unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Carries a WinRT result between two multithreaded-apartment threads.
struct Parcel<T>(T);
// Safety: every caller of `wait` runs in the multithreaded apartment, where
// WinRT objects may be used from any thread.
unsafe impl<T> Send for Parcel<T> {}

/// Waits for a WinRT call, but never forever: another app may be hung.
pub fn wait<T: RuntimeType + 'static>(op: Result<IAsyncOperation<T>>) -> Result<T> {
    let op = op?;
    let (tx, rx) = sync_channel(1);
    op.when(move |r| {
        let _ = tx.send(Parcel(r));
    })?;
    rx.recv_timeout(Duration::from_secs(4)).map_or_else(|_| Err(Error::from(E_ABORT)), |p| p.0)
}

pub fn load_image(src: &IRandomAccessStreamReference, max: u32) -> Result<Arc<Image>> {
    let stream = wait(src.OpenReadAsync())?;
    let size = stream.Size()?.min(12 << 20) as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let op = reader.LoadAsync(size)?;
    let (tx, rx) = sync_channel(1);
    op.when(move |r| {
        let _ = tx.send(r);
    })?;
    let n = rx.recv_timeout(Duration::from_secs(4)).unwrap_or_else(|_| Err(Error::from(E_ABORT)))?;
    let mut bytes = vec![0u8; n as usize];
    reader.ReadBytes(&mut bytes)?;
    decode(&bytes, max)
}

/// Decodes and shrinks to at most `max` pixels on the long side.
pub fn decode(bytes: &[u8], max: u32) -> Result<Arc<Image>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = d.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 {
            return Err(Error::from(E_ABORT));
        }
        let k = (max as f32 / w.max(h) as f32).min(1.0);
        let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let sc = f.CreateBitmapScaler()?;
        sc.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut bgra)?;
        Ok(Arc::new(Image { w, h, bgra }))
    }
}
