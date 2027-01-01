//! Sound devices, volumes and per-app levels.
use super::listen::Listener;
use super::{Msg, Ui};
use crate::core::bands::COUNT;
use crate::core::device::Class;
use crate::core::audio::{short_name, AppSound, Audio, Channel, Endpoint, Level};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{implement, interface, w, IUnknown, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::{VT_LPWSTR, VT_UI4};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Follow {
    #[default]
    Nothing,
    Loudness,
    Bars,
}

pub enum Cmd {
    /// Devices or volumes changed outside the app.
    Changed,
    /// The Sound page opened or closed. App levels are only read while it is open.
    Watch(bool),
    /// Follow how loud the sound is right now, or each of its ranges.
    Meter(Follow),
    Set(Channel, f32),
    Mute(Channel, bool),
    /// Relative change of the output, from the wheel.
    Nudge(f32),
    /// Makes an input or output the default, by id.
    Use(String),
}

/// Windows has no documented way to choose the default device. This is the interface its own
/// Sound settings use, and volume mixers have relied on it since Windows 7. Only the last
/// method is called; the others hold their places.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn m1(&self) -> HRESULT;
    unsafe fn m2(&self) -> HRESULT;
    unsafe fn m3(&self) -> HRESULT;
    unsafe fn m4(&self) -> HRESULT;
    unsafe fn m5(&self) -> HRESULT;
    unsafe fn m6(&self) -> HRESULT;
    unsafe fn m7(&self) -> HRESULT;
    unsafe fn m8(&self) -> HRESULT;
    unsafe fn m9(&self) -> HRESULT;
    unsafe fn m10(&self) -> HRESULT;
    unsafe fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback)]
struct OnVolume(Ui, bool);

impl IAudioEndpointVolumeCallback_Impl for OnVolume_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } {
            let level = Level { at: d.fMasterVolume, muted: d.bMuted.as_bool() };
            self.0.send(if self.1 { Msg::Volume(level) } else { Msg::Mic(level) });
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct OnDevice(Sender<Cmd>);

impl OnDevice {
    fn tell(&self) -> Result<()> {
        let _ = self.0.send(Cmd::Changed);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for OnDevice_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { self.tell() }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { self.tell() }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { self.tell() }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> { self.tell() }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

/// The default device of one direction, with its volume.
struct Current {
    id: String,
    dev: IMMDevice,
    vol: IAudioEndpointVolume,
    meter: Option<IAudioMeterInformation>,
    ears: Option<Listener>,
    /// It couldn't be listened to. When to try again.
    deaf: Option<Instant>,
    cb: IAudioEndpointVolumeCallback,
}

impl Current {
    fn loud(&self) -> Option<f32> {
        unsafe { self.meter.as_ref()?.GetPeakValue().ok() }
    }

    /// The bars, or None if they can't be told and loudness has to do.
    unsafe fn bars(&mut self) -> Option<[f32; COUNT]> {
        if self.ears.is_none() && self.deaf.is_none_or(|t| Instant::now() >= t) {
            match Listener::open(&self.dev) {
                Ok(l) => self.ears = Some(l),
                Err(e) => {
                    if self.deaf.is_none() {
                        super::log(&format!("music bars follow the loudness only: {e}"));
                    }
                    self.deaf = Some(Instant::now() + Duration::from_secs(15));
                }
            }
        }
        match self.ears.as_mut()?.bars() {
            // An app that has the device to itself is loud, and yet nothing is heard.
            Ok(_) if self.ears.as_ref()?.silence() > 0.5 && self.loud().is_some_and(|l| l > 0.02) => None,
            Ok(b) => Some(b),
            Err(_) => {
                // The device went away, or its format was changed.
                (self.ears, self.deaf) = (None, Some(Instant::now() + Duration::from_secs(1)));
                None
            }
        }
    }
}

impl Drop for Current {
    fn drop(&mut self) {
        unsafe { let _ = self.vol.UnregisterControlChangeNotify(&self.cb); }
    }
}

unsafe fn take(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}

unsafe fn words(p: &PROPVARIANT) -> String {
    let v = &p.Anonymous.Anonymous;
    if v.vt == VT_LPWSTR && !v.Anonymous.pwszVal.is_null() { v.Anonymous.pwszVal.to_string().unwrap_or_default() } else { String::new() }
}

unsafe fn number(p: &PROPVARIANT) -> Option<u32> {
    let v = &p.Anonymous.Anonymous;
    (v.vt == VT_UI4).then(|| v.Anonymous.ulVal)
}

/// How loud the sound is, 0 to 1, NaN while that is unknown. Beside it the four bars, a byte each.
#[derive(Clone)]
pub struct Peak(Arc<AtomicU32>, Arc<AtomicU32>);
/// The bars are unknown. They never fill all four bytes completely.
const NO_BARS: u32 = u32::MAX;
impl Peak {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed);
    }
    /// The same number means the same picture.
    pub fn code(&self) -> u32 {
        self.1.load(Relaxed)
    }
    pub fn bars(&self) -> Option<[f32; COUNT]> {
        let c = self.code();
        (c != NO_BARS).then(|| c.to_le_bytes().map(|b| b as f32 / 254.0))
    }
    fn set_bars(&self, v: Option<[f32; COUNT]>) {
        self.1.store(v.map_or(NO_BARS, |v| u32::from_le_bytes(v.map(|b| (b * 254.0) as u8))), Relaxed);
    }
}
impl Default for Peak {
    fn default() -> Self {
        Self(Arc::new(AtomicU32::new(f32::NAN.to_bits())), Arc::new(AtomicU32::new(NO_BARS)))
    }
}

struct Mixer {
    en: IMMDeviceEnumerator,
    ui: Ui,
    out: Option<Current>,
    mic: Option<Current>,
    state: Audio,
    sessions: Vec<(u32, ISimpleAudioVolume)>,
    names: std::collections::HashMap<u32, String>,
}

pub fn start(ui: Ui) -> (Sender<Cmd>, Peak) {
    let (tx, rx) = channel();
    let peak = Peak::default();
    let level = peak.clone();
    let me = tx.clone();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut told = false;
        let mut pause = 1;
        let en: IMMDeviceEnumerator = loop {
            match CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                Ok(e) => break e,
                Err(e) => {
                    if !std::mem::replace(&mut told, true) {
                        super::log(&format!("sound controls unavailable: {e}"));
                    }
                    std::thread::sleep(Duration::from_secs(pause));
                    pause = (pause * 2).min(10);
                }
            }
        };
        let watch: IMMNotificationClient = OnDevice(me).into();
        let _ = en.RegisterEndpointNotificationCallback(&watch);
        let mut m = Mixer { en, ui, out: None, mic: None, state: Audio::default(), sessions: vec![], names: Default::default() };
        let mut page = false;
        let mut meter = Follow::Nothing;
        let mut devices = true;
        loop {
            if std::mem::take(&mut devices) {
                m.devices();
            }
            m.levels(page);
            if !m.ui.send(Msg::Audio(m.state.clone())) {
                break;
            }
            // Apps come and go without telling, so look again while the page is open.
            let due = Instant::now() + Duration::from_secs(1);
            let first = loop {
                let r = if meter != Follow::Nothing {
                    rx.recv_timeout(Duration::from_millis(if meter == Follow::Bars { 16 } else { 33 }))
                } else if page {
                    rx.recv_timeout(due.saturating_duration_since(Instant::now()))
                } else {
                    rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                if meter != Follow::Nothing {
                    let bars = m.out.as_mut().filter(|_| meter == Follow::Bars).and_then(|c| c.bars());
                    level.set_bars(bars);
                    // Asked for only where it is shown.
                    if bars.is_none() {
                        level.set(m.out.as_ref().and_then(|c| c.loud()).unwrap_or(f32::NAN));
                    }
                }
                if !matches!(r, Err(RecvTimeoutError::Timeout)) || (page && Instant::now() >= due) {
                    break r;
                }
            };
            let mut next = match first {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let limit = Instant::now() + Duration::from_millis(400);
            while let Some(c) = next {
                let mut wait = 0;
                match c {
                    Cmd::Changed => (devices, wait) = (true, 120),
                    Cmd::Watch(on) => page = on,
                    Cmd::Meter(to) => {
                        meter = to;
                        if let Some(c) = m.out.as_mut().filter(|_| to != Follow::Bars) {
                            (c.ears, c.deaf) = (None, None);
                            level.set_bars(None);
                        }
                    }
                    Cmd::Set(c, v) => m.set(c, v),
                    Cmd::Mute(c, v) => m.mute(c, v),
                    Cmd::Nudge(by) => {
                        if let Some(l) = m.out.as_ref().and_then(|c| c.vol.GetMasterVolumeLevelScalar().ok()) {
                            m.set(Channel::Out, l + by);
                        }
                    }
                    Cmd::Use(id) => {
                        if let Err(e) = choose(&id) {
                            super::shell::log(&format!("could not change the sound device: {e}"));
                        }
                        devices = true;
                    }
                }
                next = if Instant::now() < limit { rx.recv_timeout(Duration::from_millis(wait)).ok() } else { None };
            }
        }
        let _ = m.en.UnregisterEndpointNotificationCallback(&watch);
    });
    (tx, peak)
}

/// Switches games, media and calls together, as the Windows volume flyout does.
unsafe fn choose(id: &str) -> Result<()> {
    let p: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
    let id = HSTRING::from(id);
    for role in [eConsole, eMultimedia, eCommunications] {
        p.set_default_endpoint(PCWSTR(id.as_ptr()), role).ok()?;
    }
    Ok(())
}

impl Mixer {
    unsafe fn devices(&mut self) {
        for flow in [eRender, eCapture] {
            let id = self.en.GetDefaultAudioEndpoint(flow, eMultimedia).and_then(|d| d.GetId()).map(|p| take(p)).unwrap_or_default();
            let list = self.list(flow, &id).unwrap_or_default();
            let cur = if flow == eRender { &mut self.out } else { &mut self.mic };
            if cur.as_ref().is_none_or(|c| c.id != id) {
                *cur = None;
                *cur = open(&self.en, &id, &self.ui, flow == eRender).ok();
            }
            if flow == eRender { self.state.outputs = list } else { self.state.inputs = list }
        }
    }

    unsafe fn list(&self, flow: EDataFlow, default: &str) -> Result<Vec<Endpoint>> {
        let all = self.en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut v = Vec::new();
        for i in 0..all.GetCount()? {
            let Ok(d) = all.Item(i) else { continue };
            let Ok(id) = d.GetId().map(|p| take(p)) else { continue };
            let store = d.OpenPropertyStore(STGM_READ);
            let get = |k: &PROPERTYKEY| store.as_ref().ok().and_then(|s| s.GetValue(k).ok());
            let name = get(&PKEY_Device_FriendlyName).map(|p| words(&p)).unwrap_or_default();
            let form = get(&PKEY_AudioEndpoint_FormFactor).and_then(|p| number(&p)).map(|n| EndpointFormFactor(n as i32));
            let kind = match form {
                Some(f) if f == Headphones || f == Headset => Class::Headset,
                Some(f) if f == DigitalAudioDisplayDevice => Class::Display,
                _ => Class::Speaker,
            };
            v.push(Endpoint { form: kind, kind, guess: kind, full: name.clone(), default: id == default, name: if name.is_empty() { "Sound device".into() } else { name }, id });
        }
        // Two devices may shorten to the same word; those keep their full names.
        let short: Vec<String> = v.iter().map(|e| short_name(&e.name).to_string()).collect();
        for (i, e) in v.iter_mut().enumerate() {
            if short.iter().filter(|s| **s == short[i]).count() == 1 {
                e.name = short[i].clone();
            }
        }
        Ok(v)
    }

    unsafe fn levels(&mut self, apps: bool) {
        let read = |c: &Option<Current>| {
            let v = &c.as_ref()?.vol;
            Some(Level { at: v.GetMasterVolumeLevelScalar().ok()?, muted: v.GetMute().ok()?.as_bool() })
        };
        (self.state.out, self.state.mic) = (read(&self.out), read(&self.mic));
        if apps {
            let _ = self.apps();
        } else {
            self.sessions.clear();
            self.state.apps.clear();
        }
    }

    unsafe fn apps(&mut self) -> Result<()> {
        self.sessions.clear();
        self.state.apps.clear();
        let Some(out) = &self.out else { return Ok(()) };
        let man: IAudioSessionManager2 = out.dev.Activate(CLSCTX_ALL, None)?;
        let all = man.GetSessionEnumerator()?;
        for i in 0..all.GetCount()? {
            let Ok(c) = all.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if c.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                continue;
            }
            // The system sounds session belongs to no app.
            let pid = if c.IsSystemSoundsSession() == S_OK { 0 } else { c.GetProcessId().unwrap_or(0) };
            let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
            // A browser may open several; they move together.
            if !self.state.apps.iter().any(|a| a.pid == pid) {
                let name = if pid == 0 { "System sounds".to_string() } else { self.names.entry(pid).or_insert_with(|| app_name(pid)).clone() };
                let level = Level { at: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()) };
                self.state.apps.push(AppSound { pid, name, level });
            }
            self.sessions.push((pid, v));
        }
        let live: Vec<u32> = self.state.apps.iter().map(|a| a.pid).collect();
        self.names.retain(|p, _| live.contains(p));
        self.state.apps.sort_by_key(|a| (a.pid == 0, a.name.to_lowercase(), a.pid));
        Ok(())
    }

    unsafe fn set(&mut self, c: Channel, v: f32) {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { return };
        match c {
            Channel::App(p) => for s in self.sessions.iter().filter(|s| s.0 == p) {
                let _ = s.1.SetMasterVolume(v, std::ptr::null());
            },
            _ => if let Some(d) = if c == Channel::Out { &self.out } else { &self.mic } {
                let _ = d.vol.SetMasterVolumeLevelScalar(v, std::ptr::null());
            },
        }
        // Turning something up means wanting to hear it.
        if v > 0.0 {
            self.mute(c, false);
        }
    }

    unsafe fn mute(&mut self, c: Channel, on: bool) {
        match c {
            Channel::App(p) => for s in self.sessions.iter().filter(|s| s.0 == p) {
                let _ = s.1.SetMute(on, std::ptr::null());
            },
            _ => if let Some(d) = if c == Channel::Out { &self.out } else { &self.mic } {
                let _ = d.vol.SetMute(on, std::ptr::null());
            },
        }
    }
}

unsafe fn open(en: &IMMDeviceEnumerator, id: &str, ui: &Ui, out: bool) -> Result<Current> {
    let dev = en.GetDevice(&HSTRING::from(id))?;
    let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
    let cb: IAudioEndpointVolumeCallback = OnVolume(ui.clone(), out).into();
    vol.RegisterControlChangeNotify(&cb)?;
    let meter = if out { dev.Activate(CLSCTX_ALL, None).ok() } else { None };
    Ok(Current { id: id.into(), dev, vol, meter, ears: None, deaf: None, cb })
}

/// The name an app gives itself, such as "Spotify", else its file name.
fn app_name(pid: u32) -> String {
    program_path(pid).and_then(|p| program_name(&p)).unwrap_or_else(|| format!("App {pid}"))
}

pub fn program_path(pid: u32) -> Option<String> {
    unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).and_then(|h| {
            let mut b = [0u16; 1024];
            let mut n = b.len() as u32;
            let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
            let _ = CloseHandle(h);
            r.map(|_| String::from_utf16_lossy(&b[..n as usize]))
        }).ok()
    }
}

/// What the program at this path calls itself.
pub fn program_name(path: &str) -> Option<String> {
    unsafe { description(path) }.or_else(|| Some(path.rsplit(['\\', '/']).next()?.trim_end_matches(".exe").to_string()).filter(|s| !s.is_empty()))
}

unsafe fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    let n = GetFileVersionInfoSizeW(&path, None);
    if n == 0 {
        return None;
    }
    let mut b = vec![0u8; n as usize];
    GetFileVersionInfoW(&path, None, n, b.as_mut_ptr() as _).ok()?;
    let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
    if !VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut p, &mut len).as_bool() || len < 4 {
        return None;
    }
    let (lang, page) = (*(p as *const u16), *(p as *const u16).add(1));
    let key = HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"));
    if !VerQueryValueW(b.as_ptr() as _, &key, &mut p, &mut len).as_bool() || len < 2 {
        return None;
    }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, len as usize)).trim_matches(['\0', ' ']).to_string();
    (!s.is_empty()).then_some(s)
}
