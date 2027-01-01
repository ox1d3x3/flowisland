//! Windows' own pop-ups. "Do not disturb" stops them while every notification still arrives, so
//! this turns it on, and can put back what was there before. It belongs to the user's account and
//! needs no administrator.
use super::{Msg, Ui};
use std::ffi::c_void;
use std::sync::mpsc::{channel, Sender};
use windows::core::{interface, IUnknown, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED};

const SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);

/// What Windows' own Settings page uses. Not documented, so every failure is taken calmly and
/// the page stays one click away.
#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    unsafe fn chosen(&self, id: *mut PWSTR) -> HRESULT;
    unsafe fn choose(&self, id: PCWSTR) -> HRESULT;
}

pub const OFF: &str = "Microsoft.QuietHoursProfile.Unrestricted";
pub const ON: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

pub enum Cmd {
    Look,
    /// Chooses one of Windows' profiles.
    Use(String),
}

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut last = None;
        for c in rx {
            let _w = super::watch::work("Do not disturb");
            let asked = matches!(c, Cmd::Use(_));
            if let Cmd::Use(p) = c {
                super::log(&match choose(&p) {
                    Ok(()) => format!("Do not disturb: {p}"),
                    Err(e) => format!("Do not disturb can't be changed: {e}"),
                });
            }
            let now = profile().ok();
            if asked || last.as_ref() != Some(&now) {
                last = Some(now.clone());
                if !ui.send(Msg::Quiet(now, asked)) {
                    return;
                }
            }
        }
    });
    tx
}

fn open() -> Result<IQuietHoursSettings> {
    unsafe { CoCreateInstance(&SETTINGS, None, CLSCTX_LOCAL_SERVER) }
}

fn profile() -> Result<String> {
    unsafe {
        let mut p = PWSTR::null();
        open()?.chosen(&mut p).ok()?;
        let s = if p.is_null() { String::new() } else { p.to_string().unwrap_or_default() };
        CoTaskMemFree(Some(p.0 as *const c_void));
        Ok(s)
    }
}

fn choose(p: &str) -> Result<()> {
    let p = HSTRING::from(p);
    unsafe { open()?.choose(PCWSTR(p.as_ptr())).ok() }
}

/// For when FlowIsland is removed.
pub fn put_back(p: &str) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if let Err(e) = choose(p) {
        super::log(&format!("Do not disturb can't be put back: {e}"));
    }
}

/// For the report: what is chosen now.
pub fn probe() -> String {
    profile().unwrap_or_else(|e| format!("can't be read: {e}"))
}
