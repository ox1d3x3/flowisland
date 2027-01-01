//! Reads how busy the PC is, on a thread of its own and only while someone looks.
use super::{Msg, Ui};
use crate::core::stats::{cpu_part, gpu_part, Reading};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

/// How often to read, or not at all, and whether the graphics card counts too, which takes more work.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Want {
    pub every: Option<Duration>,
    pub gpu: bool,
}

impl Want {
    pub const NOTHING: Want = Want { every: None, gpu: false };
    pub fn every(s: u64, gpu: bool) -> Self {
        Want { every: Some(Duration::from_secs(s)), gpu }
    }
}

/// Counts older than this say little about now.
const STALE: Duration = Duration::from_secs(5);

pub fn start(ui: Ui) -> Sender<Want> {
    let (tx, rx) = channel::<Want>();
    std::thread::spawn(move || {
        let mut want = Want::NOTHING;
        // Kept once it is open: Windows takes a while to set it up.
        let mut gpu: Option<Gpu> = None;
        let mut before: Option<((u64, u64, u64), (u64, u64), Instant)> = None;
        loop {
            let soon = match want.every {
                None => match rx.recv() {
                    Ok(w) => Some(w),
                    Err(_) => return,
                },
                Some(e) => match rx.recv_timeout(e.saturating_sub(before.map_or(e, |b| b.2.elapsed()))) {
                    Ok(w) => Some(w),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
            };
            if let Some(w) = soon {
                let new_gpu = w.gpu && !want.gpu;
                want = w;
                if want.every.is_none() {
                    continue;
                }
                let old = before.is_none_or(|b| b.2.elapsed() > STALE);
                if old {
                    before = Some((times(), traffic(), Instant::now()));
                }
                if new_gpu {
                    match &mut gpu {
                        Some(g) => { g.read(); }
                        None => gpu = Gpu::open(),
                    }
                }
                // The first reading only starts the count.
                if !old && !new_gpu {
                    continue;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            let _w = super::watch::work("load");
            let (t, n, at) = (times(), traffic(), Instant::now());
            let mut r = Reading { memory: memory(), disk: disk(), up: unsafe { GetTickCount64() } / 1000, ..Default::default() };
            if let Some((ot, on, oat)) = before {
                r.cpu = cpu_part(ot, t);
                let s = (at - oat).as_secs_f32().max(0.05);
                r.net = (n.0.saturating_sub(on.0) as f32 / s, n.1.saturating_sub(on.1) as f32 / s);
            }
            if want.gpu {
                r.gpu = gpu.as_mut().and_then(|g| g.read());
            }
            before = Some((t, n, at));
            if !ui.send(Msg::Stats(r)) {
                return;
            }
        }
    });
    tx
}

/// One full reading, for the report.
pub fn once() -> Reading {
    let (mut gpu, t, n) = (Gpu::open(), times(), traffic());
    std::thread::sleep(Duration::from_millis(500));
    let n2 = traffic();
    Reading {
        cpu: cpu_part(t, times()),
        gpu: gpu.as_mut().and_then(|g| g.read()),
        memory: memory(),
        disk: disk(),
        net: (n2.0.saturating_sub(n.0) as f32 * 2.0, n2.1.saturating_sub(n.1) as f32 * 2.0),
        up: unsafe { GetTickCount64() } / 1000,
    }
}

/// Idle, kernel and user time of all cores together.
fn times() -> (u64, u64, u64) {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let _ = unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) };
    let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    (n(i), n(k), n(u))
}

fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys),
        Err(_) => (0, 0),
    }
}

/// The drive Windows is on.
fn disk() -> (u64, u64) {
    let (mut free, mut all) = (0, 0);
    let root = std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\";
    let _ = unsafe { GetDiskFreeSpaceExW(&windows::core::HSTRING::from(root), None, Some(&mut all), Some(&mut free)) };
    (all.saturating_sub(free), all)
}

/// Bytes in and out since the start, over real network cards. Others repeat what went over those.
fn traffic() -> (u64, u64) {
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut t) != ERROR_SUCCESS || t.is_null() {
            return (0, 0);
        }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        let sum = rows.iter().fold((0, 0), |s, r| {
            let flags = *(&r.InterfaceAndOperStatusFlags as *const _ as *const u8);
            // A piece of hardware, and not a filter on top of one.
            if flags & 3 == 1 { (s.0 + r.InOctets, s.1 + r.OutOctets) } else { s }
        });
        FreeMibTable(t as _);
        sum
    }
}

struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    space: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
}

impl Gpu {
    fn open() -> Option<Self> {
        unsafe {
            let mut g = Gpu { query: Default::default(), counter: Default::default(), space: vec![] };
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut g.query) != 0 {
                return None;
            }
            // `g` closes the query if this fails.
            (PdhAddEnglishCounterW(g.query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut g.counter) == 0 && PdhCollectQueryData(g.query) == 0).then_some(g)
        }
    }

    fn read(&mut self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let one = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, None);
            // Programs come and go between the two calls.
            size += size / 4 + 4096;
            self.space.resize_with(size as usize / one + 1, Default::default);
            size = (self.space.len() * one) as u32;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, Some(self.space.as_mut_ptr())) != 0 {
                return None;
            }
            let v: Vec<(String, f64)> = self.space[..n as usize].iter().filter(|i| i.FmtValue.CStatus <= 1).filter_map(|i| Some((i.szName.to_string().ok()?, i.FmtValue.Anonymous.doubleValue))).collect();
            Some(gpu_part(v.iter().map(|i| (i.0.as_str(), i.1))))
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
