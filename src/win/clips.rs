//! Hears what is copied and puts it on the clipboard again, on a thread of its own: another program
//! may hold the clipboard for a while, and large pictures take time.
use super::{decode, shell, Msg, Ui};
use crate::core::clips::{What, LONGEST};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;
use windows::core::{w, Result, GUID, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, HBITMAP, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IStream, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Cmd {
    /// Whether to listen at all.
    On(bool),
    /// Puts this on the clipboard, and says so by its number.
    Copy(u64, What),
}

pub enum News {
    New(What),
    Copied(u64),
    /// Another program doesn't let go of the clipboard.
    Busy,
}

const TEXT: u32 = 13;
const BITMAP: u32 = 2;
const DIB: u32 = 8;
const LOOK: usize = 1;
/// Pictures with more pixels are left alone.
const PIXELS: u64 = 64_000_000;

#[derive(Clone)]
pub struct Clipboard {
    tx: Sender<Cmd>,
    hwnd: isize,
}

impl Clipboard {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
        unsafe { let _ = PostMessageW(Some(HWND(self.hwnd as _)), WM_APP, WPARAM(0), LPARAM(0)); }
    }
}

struct State {
    ui: Ui,
    rx: Receiver<Cmd>,
    on: bool,
    /// What the clipboard was when it was last looked at, or written to by us.
    seen: u32,
    /// Ways in which programs ask for something to be left alone.
    secret: [u32; 2],
    may: u32,
    png: u32,
    /// How often it was found in use by another program since it changed.
    tries: u32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        // Some programs write several times in a row. Once it is calm is soon enough.
        WM_CLIPBOARDUPDATE => { SetTimer(Some(h), LOOK, 120, None); }
        WM_TIMER => {
            let _ = KillTimer(Some(h), LOOK);
            STATE.with(|s| if let Ok(mut s) = s.try_borrow_mut() { if let Some(s) = s.as_mut() { s.look(h) } });
        }
        WM_APP => STATE.with(|s| if let Ok(mut s) = s.try_borrow_mut() {
            if let Some(s) = s.as_mut() {
                while let Ok(c) = s.rx.try_recv() {
                    s.does(h, c);
                }
            }
        }),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

/// `on` is whether to listen from the start.
pub fn start(ui: Ui, on: bool) -> Option<Clipboard> {
    let (tx, rx) = channel();
    let (ready, made) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let name = w!("FlowIslandClipboard");
        let inst: HINSTANCE = GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into();
        RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: name, ..Default::default() });
        let h = match CreateWindowExW(WINDOW_EX_STYLE(0), name, name, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None) {
            Ok(h) => h,
            Err(e) => return shell::log(&format!("clipboard: {e}")),
        };
        let mut s = State {
            ui, rx, on: false, seen: GetClipboardSequenceNumber(),
            secret: [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")].map(|n| RegisterClipboardFormatW(n)),
            may: RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")), png: RegisterClipboardFormatW(w!("PNG")), tries: 0,
        };
        s.does(h, Cmd::On(on));
        STATE.with(|t| *t.borrow_mut() = Some(s));
        let _ = ready.send(h.0 as isize);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
    Some(Clipboard { tx, hwnd: made.recv_timeout(Duration::from_secs(3)).ok()? })
}

/// Open for as long as this lives.
struct Open;
impl Open {
    fn new(h: HWND) -> Option<Self> {
        for _ in 0..12 {
            if unsafe { OpenClipboard(Some(h)) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe { let _ = CloseClipboard(); }
    }
}

/// What is there in this form, at most so many bytes of it.
unsafe fn bytes(format: u32, most: usize) -> Option<Vec<u8>> {
    let m = HGLOBAL(GetClipboardData(format).ok()?.0);
    let size = GlobalSize(m);
    if size == 0 || size > most {
        return None;
    }
    let p = GlobalLock(m) as *const u8;
    if p.is_null() {
        return None;
    }
    let v = std::slice::from_raw_parts(p, size).to_vec();
    let _ = GlobalUnlock(m);
    Some(v)
}

unsafe fn put(format: u32, b: &[u8]) -> bool {
    let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, b.len().max(1)) else { return false };
    let p = GlobalLock(m) as *mut u8;
    if p.is_null() {
        return false;
    }
    std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
    let _ = GlobalUnlock(m);
    if SetClipboardData(format, Some(HANDLE(m.0))).is_err() {
        let _ = GlobalFree(Some(m));
        return false;
    }
    true
}

enum Found {
    Text(String),
    Png(Vec<u8>),
    Bitmap(IWICBitmap),
}

impl State {
    fn does(&mut self, h: HWND, c: Cmd) {
        match c {
            Cmd::On(on) if on != self.on => {
                self.on = on;
                unsafe {
                    self.seen = GetClipboardSequenceNumber(); // What is there from before is not ours to keep.
                    let done = if on { AddClipboardFormatListener(h) } else { RemoveClipboardFormatListener(h) };
                    if let Err(e) = done {
                        shell::log(&format!("clipboard: {e}"));
                    }
                }
            }
            Cmd::On(_) => {}
            Cmd::Copy(id, what) => {
                let done = self.write(h, &what);
                self.ui.send(Msg::Clip(if done { News::Copied(id) } else { News::Busy }));
            }
        }
    }

    fn look(&mut self, h: HWND) {
        unsafe {
            let n = GetClipboardSequenceNumber();
            if !self.on || n == self.seen || GetClipboardOwner().is_ok_and(ours) {
                return;
            }
            let Some(open) = Open::new(h) else {
                self.tries += 1;
                if self.tries <= 10 {
                    SetTimer(Some(h), LOOK, 250 * self.tries, None);
                } else {
                    self.tries = 0;
                }
                return;
            };
            self.tries = 0;
            self.seen = GetClipboardSequenceNumber();
            let there = |f: u32| f != 0 && IsClipboardFormatAvailable(f).is_ok();
            if self.secret.iter().any(|f| there(*f)) || there(self.may) && bytes(self.may, 64).is_some_and(|b| b.iter().take(4).all(|b| *b == 0)) {
                return;
            }
            let found = if there(TEXT) {
                bytes(TEXT, LONGEST * 2 + 2).map(|b| {
                    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                    Found::Text(String::from_utf16_lossy(&u))
                })
            } else if there(self.png) {
                bytes(self.png, 40 << 20).map(Found::Png)
            } else if there(BITMAP) {
                GetClipboardData(BITMAP).and_then(|b| factory()?.CreateBitmapFromHBITMAP(HBITMAP(b.0), HPALETTE::default(), WICBitmapIgnoreAlpha)).ok().map(Found::Bitmap)
            } else {
                None
            };
            drop(open); // Others may need it while the picture is made small.
            let what = match found {
                Some(Found::Text(s)) => Some(What::Text(s.into())),
                Some(Found::Png(p)) => picture(p),
                Some(Found::Bitmap(b)) => encode(&b).ok().flatten().and_then(picture),
                None => None,
            };
            if let Some(w) = what {
                self.ui.send(Msg::Clip(News::New(w)));
            }
        }
    }

    fn write(&mut self, h: HWND, what: &What) -> bool {
        unsafe {
            let plain = match what {
                What::Picture { png, .. } => match pixels(png) {
                    Ok(p) => Some(p),
                    Err(_) => return false,
                },
                _ => None,
            };
            let Some(_open) = Open::new(h) else { return false };
            let _ = EmptyClipboard();
            let done = match what {
                What::Text(s) => put(TEXT, &s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>()),
                // Programs differ in which of the two they take.
                What::Picture { png, .. } => put(DIB, &plain.unwrap_or_default()) & put(self.png, png),
            };
            self.seen = GetClipboardSequenceNumber();
            done
        }
    }
}

/// What the island itself copies, such as a security code, is not to be remembered.
fn ours(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == std::process::id()
}

fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn picture(png: Vec<u8>) -> Option<What> {
    let size = |at: usize| png.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let (w, h) = (size(16)?, size(20)?); // Where every PNG has them.
    if w as u64 * h as u64 > PIXELS {
        return None;
    }
    let small = decode(&png, 128).ok()?;
    Some(What::Picture { png: Arc::new(png), size: (w, h), small })
}

fn encode(b: &IWICBitmap) -> Result<Option<Vec<u8>>> {
    unsafe {
        let (mut w, mut h) = (0, 0);
        b.GetSize(&mut w, &mut h)?;
        if w as u64 * h as u64 > PIXELS {
            return Ok(None);
        }
        let out: IStream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let e = factory()?.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null::<GUID>())?;
        e.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut f = None;
        e.CreateNewFrame(&mut f, std::ptr::null_mut())?;
        let f = f.ok_or(windows::core::Error::from(E_FAIL))?;
        f.Initialize(None)?;
        f.SetSize(w, h)?;
        let mut kind = GUID_WICPixelFormat24bppBGR;
        f.SetPixelFormat(&mut kind)?;
        f.WriteSource(b, std::ptr::null())?;
        f.Commit()?;
        e.Commit()?;
        let mut s = STATSTG::default();
        out.Stat(&mut s, STATFLAG_NONAME)?;
        let mut v = vec![0u8; s.cbSize as usize];
        out.Seek(0, STREAM_SEEK_SET, None)?;
        let mut n = 0;
        out.Read(v.as_mut_ptr() as _, v.len() as u32, Some(&mut n)).ok()?;
        v.truncate(n as usize);
        Ok(Some(v))
    }
}

/// As most programs want it: a header and the lines from the bottom up.
fn pixels(png: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let f = factory()?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(png)?;
        let frame = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        let (line, head) = (w as usize * 4, std::mem::size_of::<BITMAPINFOHEADER>());
        let mut top = vec![0u8; line * h as usize];
        c.CopyPixels(std::ptr::null(), line as u32, &mut top)?;
        let info = BITMAPINFOHEADER { biSize: head as u32, biWidth: w as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 32, biSizeImage: top.len() as u32, ..Default::default() };
        let mut v = std::slice::from_raw_parts(&info as *const _ as *const u8, head).to_vec();
        v.reserve(top.len());
        top.chunks_exact(line).rev().for_each(|l| v.extend_from_slice(l));
        Ok(v)
    }
}
