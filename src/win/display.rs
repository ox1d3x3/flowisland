//! Talks to the displays: brightness and more over the cable (DDC/CI) or, for a built-in panel,
//! through WMI; the refresh rate, HDR and the night light through Windows. All of it on one
//! thread of its own, as a monitor takes its time to answer.
//!
//! The list of what a monitor can do is never asked for. Reading it runs through code in Windows
//! that some monitors crash, and the whole PC with it. Single values are read safely.
use super::{app, Msg, Ui};
use crate::core::display::{night, rates, same, Dial, Display, Level, Night};
use std::collections::BTreeMap;
use std::mem::size_of;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, Result, BSTR, HSTRING, PCWSTR};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{GetLastError, HANDLE, LUID};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::*;

#[derive(Debug, PartialEq)]
pub enum Cmd {
    /// Finds the displays and their brightness.
    Look(Why),
    /// Everything this display can be told.
    More(String),
    Set(String, Dial, u32),
    Hdr(String, bool),
    /// For the display Windows calls this, and whether it stays after a restart.
    Rate(String, u32, bool),
    NightLook,
    Night(bool),
    /// The strength, and whether the slider is still being held.
    Warmth(f32, bool),
}

/// Asking a monitor can make the graphics driver miss a picture, so it waits until nothing moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// The island is coming in.
    Started,
    /// The island is opening.
    Opened,
    /// Windows changed something about them, which comes in several steps.
    Changed,
}

impl Why {
    fn wait(self) -> Duration {
        Duration::from_millis(match self { Why::Started => 5000, Why::Opened => 700, Why::Changed => 1500 })
    }
}

pub enum News {
    Found(Vec<Display>),
    More(Display),
    Night(Option<Night>),
    /// The monitor stayed at the last value instead of taking the other.
    Refused(String, Dial, u32, u32),
    /// Whether the refresh rate was changed.
    Rate(bool),
}

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut w = Worker::default();
        // When to look at them. What the user does goes first.
        let mut due: Option<Instant> = None;
        loop {
            let got = match due {
                Some(d) => rx.recv_timeout(d.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let mut all = vec![];
            let now = got == Err(RecvTimeoutError::Timeout);
            match got {
                Ok(c) => {
                    if c == Cmd::Look(Why::Changed) {
                        std::thread::sleep(Why::Changed.wait()); // What was known before is no longer true.
                    }
                    all.push(c);
                    all.extend(rx.try_iter());
                }
                Err(RecvTimeoutError::Timeout) => all.push(Cmd::Look(Why::Opened)),
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let _work = super::watch::work("displays");
            for c in newest(all) {
                match c {
                    Cmd::Look(why) if why != Why::Changed && !now => {
                        let at = Instant::now() + why.wait();
                        due = Some(due.map_or(at, |d| d.min(at)));
                        continue;
                    }
                    Cmd::Look(_) => due = None,
                    _ => {}
                }
                if let Some(n) = w.run(c) {
                    if !ui.send(Msg::Display(n)) {
                        return;
                    }
                }
            }
        }
    });
    tx
}

/// Leaves out what a later request makes pointless. A slider asks far more often than a monitor can follow.
fn newest(all: Vec<Cmd>) -> Vec<Cmd> {
    let same = |a: &Cmd, b: &Cmd| match (a, b) {
        (Cmd::Set(a, x, _), Cmd::Set(b, y, _)) => (a, x) == (b, y),
        (Cmd::Warmth(..), Cmd::Warmth(..)) | (Cmd::NightLook, Cmd::NightLook) | (Cmd::Night(_), Cmd::Night(_)) => true,
        // A change counts even if the island opens right after it.
        (Cmd::Look(a), Cmd::Look(b)) => a == b,
        _ => false,
    };
    let mut v: Vec<Cmd> = vec![];
    for c in all {
        v.retain(|o| !same(o, &c));
        v.push(c);
    }
    v
}

/// How a display's brightness is reached.
enum Way {
    Cable(HANDLE),
    /// By its name in WMI.
    Panel(String),
    Nothing,
}

struct Known {
    d: Display,
    way: Way,
    /// Where DisplayConfig finds it.
    target: Option<(LUID, u32)>,
}

#[derive(Default)]
struct Worker {
    all: Vec<Known>,
    /// What belongs to the handles above.
    physical: Vec<PHYSICAL_MONITOR>,
    wmi: Option<IWbemServices>,
    warmed: Option<Instant>,
    /// Nothing is built in, so there is no need to ask again until something changes.
    no_panel: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl Worker {
    fn let_go(&mut self) {
        for p in self.physical.drain(..) {
            unsafe { let _ = DestroyPhysicalMonitor(p.hPhysicalMonitor); }
        }
    }

    fn run(&mut self, c: Cmd) -> Option<News> {
        match c {
            Cmd::Look(why) => {
                self.no_panel &= why != Why::Changed;
                self.look();
                Some(News::Found(self.all.iter().map(|k| k.d.clone()).collect()))
            }
            Cmd::More(id) => {
                let k = self.all.iter_mut().find(|k| k.d.id == id)?;
                if let Way::Cable(h) = k.way {
                    for d in [Dial::Brightness].into_iter().chain(Dial::MORE) {
                        match read(h, d, 2) {
                            Some(l) => { k.d.levels.insert(d, l); }
                            None if d != Dial::Brightness => { k.d.levels.remove(&d); }
                            None => {}
                        }
                    }
                }
                k.d.asked = true;
                Some(News::More(k.d.clone()))
            }
            Cmd::Set(id, what, v) => self.set(&id, what, v),
            Cmd::Hdr(id, on) => {
                let (a, t) = self.all.iter().find(|k| k.d.id == id)?.target?;
                if let Err(e) = set_hdr(a, t, on) {
                    super::log(&format!("HDR could not be switched: {e}"));
                }
                None // Windows tells when it is done, and then all is looked at again.
            }
            Cmd::Rate(gdi, hz, keep) => Some(News::Rate(rate(&gdi, hz, keep))),
            Cmd::NightLook => Some(News::Night(night_now())),
            Cmd::Night(on) => {
                let b = night::switched(&value(STATE).unwrap_or_else(night::blank_state), on, super::unix() as u64);
                if !b.is_some_and(|b| put(STATE, &b)) {
                    super::log("the night light could not be switched");
                }
                Some(News::Night(night_now()))
            }
            Cmd::Warmth(w, held) => {
                // Windows needs a moment for each.
                if let Some(t) = self.warmed.filter(|_| held) {
                    std::thread::sleep(Duration::from_millis(120).saturating_sub(t.elapsed()));
                }
                let on = value(STATE).and_then(|b| night::is_on(&b)) == Some(true);
                let b = night::warmed(&value(SETTINGS).unwrap_or_else(night::blank_settings), w, on && held, super::unix() as u64);
                if !b.is_some_and(|b| put(SETTINGS, &b)) {
                    super::log("the strength of the night light could not be changed");
                }
                self.warmed = Some(Instant::now());
                None
            }
        }
    }

    fn set(&mut self, id: &str, what: Dial, v: u32) -> Option<News> {
        let k = self.all.iter_mut().find(|k| k.d.id == id)?;
        let before = k.d.levels.get(&what).copied();
        let done = match (&k.way, what) {
            (_, Dial::White) => set_white(k.target?, v),
            (Way::Panel(name), Dial::Brightness) => {
                let name = name.clone();
                let r = self.wmi().and_then(|s| set_panel(s, &name, v));
                if let Err(e) = &r {
                    super::log(&format!("the panel's brightness: {e}"));
                    self.wmi = None;
                }
                r.is_ok()
            }
            (Way::Cable(h), _) => write(*h, what, v),
            _ => false,
        };
        let k = self.all.iter_mut().find(|k| k.d.id == id)?;
        if let Some(l) = k.d.levels.get_mut(&what).filter(|_| done) {
            l.now = v;
        }
        let Way::Cable(h) = k.way else { return None };
        match what {
            Dial::Factory | Dial::Preset | Dial::Picture => {
                // Monitors take a moment, and change other values with these.
                let mut now = None;
                for wait in [350, 800] {
                    std::thread::sleep(Duration::from_millis(wait));
                    now = read(h, what, 1);
                    if what == Dial::Factory || now.is_some_and(|l| l.now == v) {
                        break;
                    }
                }
                if let (Some(now), Some(b), true) = (now, before, what != Dial::Factory) {
                    if now.now != v && now.now == b.now {
                        k.d.levels.insert(what, now);
                        return Some(News::Refused(id.into(), what, v, now.now));
                    }
                }
                self.run(Cmd::More(id.into()))
            }
            _ => None,
        }
    }

    fn wmi(&mut self) -> Result<&IWbemServices> {
        if self.wmi.is_none() {
            self.wmi = Some(connect()?);
        }
        Ok(self.wmi.as_ref().unwrap())
    }

    fn look(&mut self) {
        let old: BTreeMap<String, Display> = self.all.drain(..).map(|k| (k.d.id.clone(), k.d)).collect();
        self.let_go();
        let paths = paths();
        let panels = if self.no_panel { vec![] } else { self.wmi().and_then(panels).unwrap_or_default() };
        if panels.is_empty() {
            // One that is built in may only not be ready yet.
            (self.wmi, self.no_panel) = (None, !paths.iter().any(|p| p.inside));
        }
        for s in app::displays() {
            let mine = unsafe { physical(s.monitor) };
            let found: Vec<&Path> = paths.iter().filter(|p| p.gdi == s.name).collect();
            let (hz, all) = modes(&s.name);
            for i in 0..found.len().max(1) {
                let p = found.get(i);
                let number = s.name.trim_start_matches(r"\\.\DISPLAY");
                let mut d = Display {
                    id: p.map_or_else(|| s.name.clone(), |p| p.id.clone()),
                    gdi: s.name.clone(),
                    name: match p {
                        Some(p) if !p.name.is_empty() => p.name.clone(),
                        Some(p) if p.inside => "Built-in display".into(),
                        _ => format!("Display {number}"),
                    },
                    size: s.size,
                    main: s.main,
                    hz,
                    rates: rates(all.clone(), hz),
                    ..Default::default()
                };
                let panel = panels.iter().find(|x| same(&d.id, &x.0));
                let mut way = Way::Nothing;
                if let Some((name, now)) = panel {
                    d.levels.insert(Dial::Brightness, Level { now: *now, most: 100 });
                    way = Way::Panel(name.clone());
                } else if let Some(m) = mine.get(i).filter(|_| !p.is_some_and(|p| p.inside)) {
                    let h = m.hPhysicalMonitor;
                    way = Way::Cable(h);
                    match read(h, Dial::Brightness, 3) {
                        Some(l) => { d.levels.insert(Dial::Brightness, l); }
                        // One that answered before is only busy now.
                        None => if let Some(l) = old.get(&d.id).and_then(|o| o.levels.get(&Dial::Brightness)) {
                            d.levels.insert(Dial::Brightness, *l);
                        }
                    }
                }
                if let Some(p) = p {
                    d.hdr = hdr(p.target.0, p.target.1);
                    if d.hdr == Some(true) {
                        if let Some(w) = white_now(p.target) {
                            d.levels.insert(Dial::White, Level { now: w, most: crate::core::display::WHITE.1 });
                        }
                    }
                }
                self.all.push(Known { d, way, target: p.map(|p| p.target) });
            }
            self.physical.extend(mine);
        }
    }
}

// Over the cable.

unsafe fn physical(m: HMONITOR) -> Vec<PHYSICAL_MONITOR> {
    let mut n = 0;
    if GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).is_err() || n == 0 || n > 16 {
        return vec![];
    }
    let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
    if GetPhysicalMonitorsFromHMONITOR(m, &mut v).is_ok() { v } else { vec![] }
}

/// The monitor's own word that it doesn't know this value.
const UNKNOWN: u32 = 0xC0262584;

fn read(h: HANDLE, what: Dial, tries: usize) -> Option<Level> {
    let code = what.code()?;
    for i in 0..tries {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(60));
        }
        let (mut now, mut most) = (0, 0);
        if unsafe { GetVCPFeatureAndVCPFeatureReply(h, code, None, &mut now, Some(&mut most)) } != 0 {
            let l = Level { now: what.clean(now), most: what.clean(most) };
            // Some answer with nothing to what they don't have.
            return if what.slides() { (l.most > 0).then_some(l) } else { (l.now > 0 || l.most > 0).then_some(l) };
        }
        if unsafe { GetLastError() }.0 == UNKNOWN {
            return None;
        }
    }
    None
}

fn write(h: HANDLE, what: Dial, v: u32) -> bool {
    let Some(code) = what.code() else { return false };
    for i in 0..2 {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(60));
        }
        if unsafe { SetVCPFeature(h, code, v) } != 0 {
            return true;
        }
    }
    super::trace::note(|| format!("a monitor does not take {what:?}: {:?}", unsafe { GetLastError() }));
    false
}

// Built-in panels.

fn connect() -> Result<IWbemServices> {
    unsafe {
        let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let none = BSTR::new();
        let s = l.ConnectServer(&BSTR::from(r"ROOT\WMI"), &none, &none, &none, WBEM_FLAG_CONNECT_USE_MAX_WAIT.0, &none, None)?;
        // 10: as the user of this session.
        CoSetProxyBlanket(&s, 10, 0, PCWSTR::null(), RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
        Ok(s)
    }
}

fn ask(s: &IWbemServices, q: &str) -> Result<Vec<IWbemClassObject>> {
    unsafe {
        let e = s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(q), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
        let mut v = vec![];
        loop {
            let (mut o, mut n) = ([None], 0);
            e.Next(3000, &mut o, &mut n).ok()?;
            match o[0].take() {
                Some(x) if n == 1 && v.len() < 16 => v.push(x),
                _ => return Ok(v),
            }
        }
    }
}

fn text(o: &IWbemClassObject, name: PCWSTR) -> Option<String> {
    unsafe {
        let mut v = VARIANT::default();
        o.Get(name, 0, &mut v, None, None).ok()?;
        BSTR::try_from(&v).ok().map(|b| String::from_utf16_lossy(&b))
    }
}

/// Names and brightness, in percent.
fn panels(s: &IWbemServices) -> Result<Vec<(String, u32)>> {
    Ok(ask(s, "SELECT InstanceName, CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE")?.iter().filter_map(|o| unsafe {
        let mut v = VARIANT::default();
        o.Get(w!("CurrentBrightness"), 0, &mut v, None, None).ok()?;
        Some((text(o, w!("InstanceName"))?, u32::try_from(&v).ok()?.min(100)))
    }).collect())
}

fn set_panel(s: &IWbemServices, name: &str, v: u32) -> Result<()> {
    unsafe {
        let class = BSTR::from("WmiMonitorBrightnessMethods");
        let all = ask(s, "SELECT * FROM WmiMonitorBrightnessMethods")?;
        let path = all.iter().find(|o| text(o, w!("InstanceName")).as_deref() == Some(name)).and_then(|o| text(o, w!("__RELPATH"))).ok_or_else(windows::core::Error::empty)?;
        let (mut c, mut takes) = (None, None);
        s.GetObject(&class, WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut c), None)?;
        c.ok_or_else(windows::core::Error::empty)?.GetMethod(w!("WmiSetBrightness"), 0, &mut takes, std::ptr::null_mut())?;
        let i = takes.ok_or_else(windows::core::Error::empty)?.SpawnInstance(0)?;
        i.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
        i.Put(w!("Brightness"), 0, &VARIANT::from(v.min(100) as u8), 0)?;
        s.ExecMethod(&BSTR::from(path.as_str()), &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &i, None, None)
    }
}

// Through Windows.

struct Path {
    gdi: String,
    id: String,
    name: String,
    inside: bool,
    target: (LUID, u32),
}

fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

fn head<T>(kind: i32, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind), size: size_of::<T>() as u32, adapterId: adapter, id }
}

/// What is connected, with the names monitors have for themselves.
fn paths() -> Vec<Path> {
    unsafe {
        for _ in 0..3 {
            let (mut n, mut m) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m).is_err() {
                return vec![];
            }
            let (mut p, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
            if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, p.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None).is_err() {
                continue; // It changed in between.
            }
            p.truncate(n as usize);
            return p.iter().filter_map(|p| {
                let (s, t) = (p.sourceInfo, p.targetInfo);
                let mut from = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header: head::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(1, s.adapterId, s.id), ..Default::default() };
                let mut to = DISPLAYCONFIG_TARGET_DEVICE_NAME { header: head::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(2, t.adapterId, t.id), ..Default::default() };
                if DisplayConfigGetDeviceInfo(&mut from.header) != 0 || DisplayConfigGetDeviceInfo(&mut to.header) != 0 {
                    return None;
                }
                let id = wide(&to.monitorDevicePath);
                let gdi = wide(&from.viewGdiDeviceName);
                // LVDS, embedded DisplayPort and UDI, and what Windows calls internal.
                let inside = matches!(to.outputTechnology.0, 6 | 11 | 13 | i32::MIN);
                Some(Path { id: if id.is_empty() { gdi.clone() } else { id }, gdi, name: wide(&to.monitorFriendlyDeviceName).trim().into(), inside, target: (t.adapterId, t.id) })
            }).collect();
        }
        vec![]
    }
}

/// From Windows 11 24H2 on, where "advanced colour" is more than HDR.
#[repr(C)]
struct Colour2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    bits: u32,
    encoding: i32,
    depth: u32,
    mode: i32,
}

#[repr(C)]
struct Switch {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    on: u32,
}

/// Not in Windows' documents, but what its own slider for this uses.
#[repr(C)]
struct White {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    level: u32,
    last: u8,
}

/// Whether HDR is on. None where there is none.
fn hdr(a: LUID, t: u32) -> Option<bool> {
    unsafe {
        let mut c = Colour2 { header: head::<Colour2>(15, a, t), bits: 0, encoding: 0, depth: 0, mode: 0 };
        if DisplayConfigGetDeviceInfo(&mut c.header) == 0 {
            return (c.bits >> 4 & 1 == 1).then_some(c.bits >> 5 & 1 == 1);
        }
        let mut c = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO { header: head::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(9, a, t), ..Default::default() };
        if DisplayConfigGetDeviceInfo(&mut c.header) != 0 {
            return None;
        }
        // Supported, on, and for wide colour only, which isn't HDR.
        let b = c.Anonymous.value;
        (b & 1 == 1 && b >> 2 & 1 == 0).then_some(b >> 1 & 1 == 1)
    }
}

fn set_hdr(a: LUID, t: u32, on: bool) -> std::result::Result<(), i32> {
    unsafe {
        let s = |kind| Switch { header: head::<Switch>(kind, a, t), on: on as u32 };
        if DisplayConfigSetDeviceInfo(&s(16).header) == 0 {
            return Ok(());
        }
        match DisplayConfigSetDeviceInfo(&s(10).header) {
            0 => Ok(()),
            e => Err(e),
        }
    }
}

fn white_now((a, t): (LUID, u32)) -> Option<u32> {
    let mut l = DISPLAYCONFIG_SDR_WHITE_LEVEL { header: head::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(11, a, t), SDRWhiteLevel: 0 };
    (unsafe { DisplayConfigGetDeviceInfo(&mut l.header) } == 0).then_some(l.SDRWhiteLevel)
}

fn set_white((a, t): (LUID, u32), v: u32) -> bool {
    let w = White { header: head::<White>(0xFFFF_FFEEu32 as i32, a, t), level: v, last: 1 };
    unsafe { DisplayConfigSetDeviceInfo(&w.header) == 0 }
}

fn mode(gdi: &HSTRING, n: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(gdi, n, &mut d) }.as_bool().then_some(d)
}

/// How often it shows a picture now, and how often it could at this size.
fn modes(gdi: &str) -> (u32, Vec<u32>) {
    let gdi = HSTRING::from(gdi);
    let Some(now) = mode(&gdi, ENUM_CURRENT_SETTINGS) else { return (0, vec![]) };
    let of = |d: &DEVMODEW| (d.dmPelsWidth, d.dmPelsHeight, d.dmBitsPerPel);
    let interlaced = |d: &DEVMODEW| unsafe { d.Anonymous2.dmDisplayFlags } & 2 != 0;
    let all = (0..5000).map_while(|i| mode(&gdi, ENUM_DISPLAY_SETTINGS_MODE(i))).filter(|d| of(d) == of(&now) && !interlaced(d)).map(|d| d.dmDisplayFrequency).collect();
    (now.dmDisplayFrequency, all)
}

/// Changes how often a display shows a picture. Without `keep` it is as before after a restart.
pub fn rate(gdi: &str, hz: u32, keep: bool) -> bool {
    let name = HSTRING::from(gdi);
    let Some(mut d) = mode(&name, ENUM_CURRENT_SETTINGS) else { return false };
    d.dmDisplayFrequency = hz;
    d.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
    let go = |how| unsafe { ChangeDisplaySettingsExW(&name, Some(&d), None, how, None) };
    let mut r = go(CDS_TEST);
    if r == DISP_CHANGE_SUCCESSFUL {
        r = go(if keep { CDS_UPDATEREGISTRY } else { CDS_TYPE(0) });
    }
    super::log(&format!("refresh rate {hz} Hz{}: {}", if keep { ", to stay" } else { "" }, if r == DISP_CHANGE_SUCCESSFUL { "done".into() } else { format!("refused ({})", r.0) }));
    r == DISP_CHANGE_SUCCESSFUL
}

// The night light.

const STATE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate");
const SETTINGS: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.settings\windows.data.bluelightreduction.settings");

fn value(key: PCWSTR) -> Option<Vec<u8>> {
    let mut b = vec![0u8; 1024];
    let mut n = b.len() as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("Data"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    b.truncate(n as usize);
    Some(b)
}

fn put(key: PCWSTR, b: &[u8]) -> bool {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("Data"), REG_BINARY.0, Some(b.as_ptr() as _), b.len() as u32).is_ok() }
}

/// None if Windows keeps it in a way not known here. Then it is better left alone.
fn night_now() -> Option<Night> {
    let on = night::is_on(&value(STATE).unwrap_or_else(night::blank_state))?;
    Some(Night { on, warmth: night::warmth(&value(SETTINGS).unwrap_or_else(night::blank_settings))? })
}

/// For the report: what was found, without the numbers that tell one monitor from all others.
pub fn report() -> String {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut w = Worker::default();
    w.look();
    let ids: Vec<String> = w.all.iter().map(|k| k.d.id.clone()).collect();
    for id in ids {
        w.run(Cmd::More(id));
    }
    let mut s = String::from("Displays\n");
    for k in &w.all {
        let way = match k.way { Way::Cable(_) => "cable", Way::Panel(_) => "built in", Way::Nothing => "none" };
        s += &format!("  {}: {}, rates {:?}, control by {way}, {:?}\n", k.d.name, k.d.about(), k.d.rates, k.d.levels.iter().map(|(d, l)| format!("{d:?} {}/{}", l.now, l.most)).collect::<Vec<_>>());
    }
    let there = |k| if value(k).is_some() { "there" } else { "not there yet" };
    s + &format!("  night light {:?}, state {}, settings {}\n", night_now(), there(STATE), there(SETTINGS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_word() {
        let set = |v| Cmd::Set("a".into(), Dial::Brightness, v);
        assert_eq!(newest(vec![set(1), Cmd::NightLook, set(2), set(3)]), [Cmd::NightLook, set(3)]);
        let (c, o) = (Cmd::Look(Why::Changed), Cmd::Look(Why::Opened));
        assert_eq!(newest(vec![Cmd::Look(Why::Changed), Cmd::Look(Why::Opened), Cmd::Look(Why::Opened)]), [c, o]);
    }
}
