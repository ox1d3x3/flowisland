//! Talking to HID devices, with every wait bounded.
use super::pnp::{self, text};
use crate::core::battery::Port;
use std::time::{Duration, Instant};
use windows::core::{GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPKEY_Device_InstanceId};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::CreateEventW;
use windows::Win32::System::IO::*;

/// One collection of a device, as listed by Windows. Nothing is sent to find this out.
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub page: u16,
    pub usage: u16,
    pub interface: Option<u8>,
    pub bluetooth: bool,
    pub container: Option<GUID>,
    /// What the device calls itself.
    pub product: String,
    input: usize,
    output: usize,
    feature: usize,
}

impl Entry {
    /// Bytes it says, takes, and keeps to be asked for.
    pub fn sizes(&self) -> (usize, usize, usize) {
        (self.input, self.output, self.feature)
    }
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { let _ = CloseHandle(self.0); }
    }
}

fn open(path: &str, access: u32, flags: FILE_FLAGS_AND_ATTRIBUTES) -> Option<Owned> {
    unsafe { CreateFileW(&HSTRING::from(path), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, flags, None).ok().map(Owned) }
}

/// Collections that are plugged in now.
pub fn list() -> Vec<Entry> {
    let mut out = Vec::new();
    unsafe {
        let class = HidD_GetHidGuid();
        let mut n = 0u32;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &class, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return out;
        }
        let mut buf = vec![0u16; n as usize + 64];
        if CM_Get_Device_Interface_ListW(&class, PCWSTR::null(), &mut buf, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return out;
        }
        for path in pnp::strings(&buf) {
            let low = path.to_lowercase();
            if let Some(e) = describe(path, &low) {
                out.push(e);
            }
        }
    }
    out
}

unsafe fn describe(path: String, low: &str) -> Option<Entry> {
    // No access rights are needed to ask what a device is.
    let h = open(&path, 0, FILE_FLAGS_AND_ATTRIBUTES(0))?;
    let mut a = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    if HidD_GetAttributes(h.0, &mut a) == 0 {
        return None;
    }
    let mut data = PHIDP_PREPARSED_DATA::default();
    if HidD_GetPreparsedData(h.0, &mut data) == 0 {
        return None;
    }
    let mut c = HIDP_CAPS::default();
    let ok = HidP_GetCaps(data, &mut c) == HIDP_STATUS_SUCCESS;
    HidD_FreePreparsedData(data);
    if !ok {
        return None;
    }
    let container = pnp::interface_property(&path, &DEVPKEY_Device_InstanceId)
        .and_then(|id| pnp::node(&text(&id)))
        .and_then(|n| pnp::guid(n, &DEVPKEY_Device_ContainerId));
    let mut name = [0u16; 127];
    let named = HidD_GetProductString(h.0, name.as_mut_ptr() as _, std::mem::size_of_val(&name) as u32) != 0;
    Some(Entry {
        product: if named { String::from_utf16_lossy(&name).trim_matches(['\0', ' ']).to_string() } else { String::new() },
        vid: a.VendorID,
        pid: a.ProductID,
        page: c.UsagePage,
        usage: c.Usage,
        interface: low.split_once("&mi_").and_then(|(_, r)| u8::from_str_radix(r.get(..2)?, 16).ok()),
        bluetooth: low.contains("{00001124-") || low.contains("{00001812-"),
        container,
        input: c.InputReportByteLength as usize,
        output: c.OutputReportByteLength as usize,
        feature: c.FeatureReportByteLength as usize,
        path,
    })
}

pub struct Open {
    h: Owned,
    event: Owned,
    e: Entry,
    dead: bool,
}

/// Opens a collection for a conversation. `quiet` never asks for write access.
pub fn connect(e: &Entry, quiet: bool) -> Option<Open> {
    let access = if quiet { GENERIC_READ.0 } else { GENERIC_READ.0 | GENERIC_WRITE.0 };
    // Windows keeps mice and keyboards to itself, but still passes feature reports without access rights.
    let h = open(&e.path, access, FILE_FLAG_OVERLAPPED).or_else(|| open(&e.path, 0, FILE_FLAG_OVERLAPPED))?;
    let event = Owned(unsafe { CreateEventW(None, true, false, PCWSTR::null()).ok()? });
    Some(Open { h, event, e: e.clone(), dead: false })
}

impl Open {
    /// Finishes an overlapped call within `ms`. Always leaves nothing pending, because
    /// Windows would otherwise write into memory we have already given back.
    unsafe fn finish(&mut self, started: windows::core::Result<()>, o: &OVERLAPPED, ms: u32) -> Option<usize> {
        if let Err(e) = started {
            if e.code() != ERROR_IO_PENDING.to_hresult() {
                self.dead = true;
                return None;
            }
        }
        let mut n = 0u32;
        match GetOverlappedResultEx(self.h.0, o, &mut n, ms, false) {
            Ok(()) => Some(n as usize),
            Err(e) => {
                let late = e.code() == HRESULT::from_components(1, 7, WAIT_TIMEOUT.0) || e.code() == ERROR_IO_INCOMPLETE.to_hresult();
                if !late {
                    self.dead = true;
                    return None;
                }
                let _ = CancelIoEx(self.h.0, Some(o));
                // It may have completed just before the cancel.
                GetOverlappedResult(self.h.0, o, &mut n, true).ok().map(|_| n as usize)
            }
        }
    }
}

impl Port for Open {
    fn listens(&self) -> bool {
        self.e.input != 0
    }

    fn send(&mut self, frame: &[u8]) -> bool {
        if self.dead || self.e.output == 0 {
            return false;
        }
        let mut f = frame.to_vec();
        f.resize(self.e.output, 0); // Windows takes exactly this length.
        let sent = unsafe {
            let mut o = OVERLAPPED { hEvent: self.event.0, ..Default::default() };
            let r = WriteFile(self.h.0, Some(&f), None, Some(&mut o));
            self.finish(r, &o, 1000).is_some()
        };
        self.dead = false; // A refused report may only have the wrong number.
        sent
    }

    fn read(&mut self, ms: u32) -> Option<Vec<u8>> {
        if self.dead || self.e.input == 0 {
            return None;
        }
        let mut f = vec![0u8; self.e.input];
        let n = unsafe {
            let mut o = OVERLAPPED { hEvent: self.event.0, ..Default::default() };
            let r = ReadFile(self.h.0, Some(&mut f), None, Some(&mut o));
            self.finish(r, &o, ms)?
        };
        f.truncate(n);
        if f.first() == Some(&0) {
            f.remove(0); // Unnumbered reports: the leading zero is not part of the message.
        }
        (!f.is_empty()).then_some(f)
    }

    fn set_feature(&mut self, frame: &[u8]) -> bool {
        if self.e.feature == 0 {
            return false;
        }
        let mut f = frame.to_vec();
        f.resize(self.e.feature.max(frame.len()), 0);
        unsafe { HidD_SetFeature(self.h.0, f.as_ptr() as _, f.len() as u32) != 0 }
    }

    fn get_feature(&mut self, number: u8, len: usize) -> Option<Vec<u8>> {
        let mut f = vec![0u8; self.e.feature.max(len)];
        f[0] = number;
        unsafe { HidD_GetFeature(self.h.0, f.as_mut_ptr() as _, f.len() as u32) != 0 }.then_some(f)
    }

    fn set_output(&mut self, frame: &[u8]) -> bool {
        if self.e.output == 0 {
            return false;
        }
        let mut f = frame.to_vec();
        f.resize(self.e.output.max(frame.len()), 0);
        unsafe { HidD_SetOutputReport(self.h.0, f.as_ptr() as _, f.len() as u32) != 0 }
    }

    fn get_input(&mut self, number: u8, len: usize) -> Option<Vec<u8>> {
        let mut f = vec![0u8; self.e.input.max(len)];
        f[0] = number;
        unsafe { HidD_GetInputReport(self.h.0, f.as_mut_ptr() as _, f.len() as u32) != 0 }.then_some(f)
    }

    fn pause(&mut self, ms: u32) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ms as u64) {
            std::thread::sleep(Duration::from_millis(ms as u64).saturating_sub(t.elapsed()));
        }
    }
}
