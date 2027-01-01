//! Files, open windows and their pictures for the search, on a thread of its own: Windows' index
//! can take its time, and a folder on another PC even longer.
use super::{Msg, Ui};
use crate::core::search::{path as is_path, pick, File, Window};
use crate::core::state::Image;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, Result, BSTR, BOOL, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Cmd {
    /// The search is open: which windows are there?
    Windows,
    Files(String),
    /// Pictures for what is in view. Takes the place of what was asked for before.
    Icons(Vec<String>),
}

pub enum News {
    Windows(Vec<Window>),
    /// For this text.
    Files(String, Vec<File>),
    Icon(String, Option<Image>),
}

/// What is no longer needed after this goes.
const KEEP: Duration = Duration::from_secs(60);
/// Files looked at where Windows keeps no index, and for how long.
const WALK: usize = 60_000;
const WALK_FOR: Duration = Duration::from_secs(5);
const ROWS: usize = 200;
/// For a folder to open.
const PATIENCE: Duration = Duration::from_secs(4);

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        run(ui, rx)
    });
    tx
}

enum Source {
    Unknown,
    Index(Index),
    /// Everything in the user's own folders, looked at by us.
    Own(Vec<File>),
}

fn run(ui: Ui, rx: Receiver<Cmd>) {
    let (mut windows, mut query, mut icons) = (false, None, VecDeque::new());
    let (mut source, mut names) = (Source::Unknown, HashMap::new());
    loop {
        let busy = windows || query.is_some() || !icons.is_empty();
        let next = match rx.try_recv() {
            Ok(c) => Some(c),
            Err(_) if busy => None,
            Err(_) => match rx.recv_timeout(KEEP) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => {
                    (source, names) = (Source::Unknown, HashMap::new());
                    match rx.recv() { Ok(c) => Some(c), Err(_) => return }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        // All that was asked is heard first, as the last word is the one that counts.
        if let Some(c) = next {
            match c {
                Cmd::Windows => windows = true,
                Cmd::Files(q) => query = Some(q),
                Cmd::Icons(v) => icons = v.into(),
            }
            continue;
        }
        let _work = super::watch::work("the search");
        let news = if std::mem::take(&mut windows) {
            News::Windows(all_windows(&mut names))
        } else if let Some(q) = query.take() {
            let from = Instant::now();
            let v = files(&mut source, &q);
            super::trace::note(|| format!("{} files in {} ms", v.len(), from.elapsed().as_millis()));
            News::Files(q, v)
        } else if let Some(p) = icons.pop_front() {
            let i = unsafe { super::shelf::small(&p) };
            News::Icon(p, i)
        } else {
            continue;
        };
        if !ui.send(Msg::Find(news)) { return }
    }
}

fn files(source: &mut Source, q: &str) -> Vec<File> {
    if is_path(q) {
        // A PC that is switched off must not hold up the rest.
        let (tx, rx) = channel();
        let q = q.to_string();
        std::thread::spawn(move || { let _ = tx.send(inside(&q)); });
        return rx.recv_timeout(PATIENCE).unwrap_or_default();
    }
    if matches!(source, Source::Unknown) {
        *source = match Index::open() {
            Ok(i) => Source::Index(i),
            Err(e) => {
                super::trace::note(|| format!("no index of files: {e}"));
                Source::Own(walk())
            }
        };
    }
    let found = match source {
        Source::Index(i) => i.find(q),
        Source::Own(all) => return pick(all, q, ROWS),
        Source::Unknown => return vec![],
    };
    found.unwrap_or_else(|e| {
        super::trace::note(|| format!("the index of files: {e}"));
        *source = Source::Unknown; // It may have been restarted.
        vec![]
    })
}

/// What is in the folder that was typed, and begins with the rest of it.
fn inside(q: &str) -> Vec<File> {
    let q = match q.strip_prefix("~\\") {
        Some(r) => format!("{}\\{r}", std::env::var("USERPROFILE").unwrap_or_default()),
        None if q.contains('%') => unsafe {
            let mut b = vec![0u16; 2048];
            let n = ExpandEnvironmentStringsW(&HSTRING::from(q), Some(&mut b)) as usize;
            if n == 0 || n > b.len() { return vec![] }
            String::from_utf16_lossy(&b[..n - 1])
        },
        None => q.into(),
    };
    // Another PC is only asked once its name and the share are complete.
    if q.starts_with("\\\\") && q[2..].matches('\\').count() < 2 {
        return vec![];
    }
    let Some((dir, begin)) = q.rsplit_once('\\') else { return vec![] };
    let (dir, begin) = (format!("{dir}\\"), begin.to_lowercase());
    let Ok(list) = std::fs::read_dir(&dir) else { return vec![] };
    let mut v: Vec<(bool, String)> = list.flatten().take(5000).filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        n.to_lowercase().starts_with(&begin).then(|| (!e.file_type().is_ok_and(|t| t.is_dir()), n))
    }).collect();
    v.sort_by_cached_key(|f| (f.0, f.1.to_lowercase()));
    v.truncate(ROWS);
    let here = begin.is_empty().then(|| File { path: dir.clone(), folder: true });
    here.into_iter().chain(v.into_iter().map(|(file, n)| File { path: format!("{dir}{n}"), folder: !file })).collect()
}

/// The names of everything in the user's own folders, the upper ones first.
fn walk() -> Vec<File> {
    let from = Instant::now();
    let mut next: VecDeque<String> = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos].iter().filter_map(folder).collect();
    let mut seen: HashSet<String> = next.iter().cloned().collect();
    let mut all = vec![];
    while let Some(d) = next.pop_front() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let Ok(t) = e.file_type() else { continue };
            if t.is_symlink() || n.starts_with(['.', '$', '~']) || matches!(n.as_str(), "desktop.ini" | "node_modules" | "Thumbs.db") {
                continue;
            }
            let path = format!("{}\\{n}", d.trim_end_matches('\\'));
            if t.is_dir() && seen.insert(path.clone()) {
                next.push_back(path.clone());
            }
            all.push(File { path, folder: t.is_dir() });
        }
        if all.len() > WALK || from.elapsed() > WALK_FOR {
            break;
        }
    }
    super::trace::note(|| format!("looked through {} files in {} ms", all.len(), from.elapsed().as_millis()));
    all
}

fn folder(id: &GUID) -> Option<String> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// Windows' own index, asked the way scripts ask it.
struct Index(IDispatch);

impl Index {
    fn open() -> Result<Self> {
        unsafe {
            let c: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_INPROC_SERVER)?;
            call(&c, w!("CommandTimeout"), DISPATCH_PROPERTYPUT, vec![3i32.into()])?;
            call(&c, w!("ConnectionTimeout"), DISPATCH_PROPERTYPUT, vec![3i32.into()])?;
            call(&c, w!("Open"), DISPATCH_METHOD, vec!["Provider=Search.CollatorDSO;Extended Properties='Application=Windows';".into()])?;
            let i = Index(c);
            // It may be there, and empty. The first row can well be one that is left out later.
            if i.ask("SELECT TOP 1 System.ItemUrl, System.ItemType FROM SystemIndex WHERE scope='file:'")?.is_empty() {
                return Err(E_FAIL.into());
            }
            Ok(i)
        }
    }

    fn find(&self, q: &str) -> Result<Vec<File>> {
        // Only letters and digits get into the question, so that nothing typed can change its meaning.
        let words: Vec<String> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}*\"")).collect();
        let like: String = q.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '.') { c } else { '_' }).collect();
        let mut rule = format!("System.FileName LIKE '{like}%'");
        if !words.is_empty() {
            rule = format!("(CONTAINS(System.FileName, '{}') OR {rule})", words.join(" AND "));
        }
        let all = self.ask(&format!("SELECT TOP {ROWS} System.ItemUrl, System.ItemType FROM SystemIndex WHERE scope='file:' AND {rule} ORDER BY System.DateModified DESC"))?;
        Ok(all.lines().filter_map(row).collect())
    }

    /// The rows, one a line.
    fn ask(&self, sql: &str) -> Result<String> {
        unsafe {
            let r = call(&self.0, w!("Execute"), DISPATCH_METHOD, vec![sql.into()])?;
            let set: Option<IDispatch> = (*r.Anonymous.Anonymous.Anonymous.pdispVal).clone();
            let set = set.ok_or(E_NOINTERFACE)?;
            let mut out = String::new();
            if !bool::try_from(&call(&set, w!("EOF"), DISPATCH_PROPERTYGET, vec![])?)? {
                // 2 is text. A name can hold neither of the two signs.
                let all = call(&set, w!("GetString"), DISPATCH_METHOD, vec![2i32.into(), (ROWS as i32).into(), "|".into(), "\n".into(), "".into()])?;
                out = BSTR::try_from(&all)?.display().to_string();
            }
            let _ = call(&set, w!("Close"), DISPATCH_METHOD, vec![]);
            Ok(out)
        }
    }
}

fn row(l: &str) -> Option<File> {
    let (url, kind) = l.split_once('|')?;
    let p = url.strip_prefix("file:")?.replace('/', "\\");
    let p = if p.starts_with("\\\\\\") { p[3..].to_string() } else { p };
    let low = p.to_lowercase();
    // Programs are found as apps, and nobody looks for what these hold.
    let dull = ["\\appdata\\", "\\start menu\\", "\\node_modules\\", "\\.git\\", "\\$recycle.bin\\", "\\programdata\\"].iter().any(|d| low.contains(d));
    (!dull).then(|| File { path: p, folder: kind == "Directory" })
}

/// Calls something by its name, or reads or sets it.
unsafe fn call(o: &IDispatch, name: PCWSTR, how: DISPATCH_FLAGS, mut args: Vec<VARIANT>) -> Result<VARIANT> {
    let mut id = 0;
    o.GetIDsOfNames(&GUID::zeroed(), &name, 1, 0x400, &mut id)?;
    args.reverse();
    let mut put = DISPID_PROPERTYPUT;
    let mut p = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
    if how == DISPATCH_PROPERTYPUT {
        (p.rgdispidNamedArgs, p.cNamedArgs) = (&mut put, 1);
    }
    let mut out = VARIANT::default();
    let mut why = EXCEPINFO::default();
    let r = o.Invoke(id, &GUID::zeroed(), 0x400, how, &p, Some(&mut out), Some(&mut why), None);
    // The reason it gives says more than the bare number.
    let s = std::mem::ManuallyDrop::take(&mut why.bstrDescription);
    std::mem::ManuallyDrop::drop(&mut why.bstrSource);
    std::mem::ManuallyDrop::drop(&mut why.bstrHelpFile);
    if r.is_err() && why.scode != 0 {
        return Err(windows::core::Error::new(windows::core::HRESULT(why.scode), s.display().to_string().trim()));
    }
    r.map(|_| out)
}

const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

/// Those that Alt and Tab go through, the last used first. `names` remembers programs by their path.
fn all_windows(names: &mut HashMap<String, String>) -> Vec<Window> {
    unsafe extern "system" fn add(h: HWND, p: LPARAM) -> BOOL {
        (*(p.0 as *mut Vec<HWND>)).push(h);
        BOOL(1)
    }
    unsafe {
        let mut all: Vec<HWND> = vec![];
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
        let me = std::process::id();
        all.into_iter().filter_map(|h| {
            let style = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let app = style & WS_EX_APPWINDOW.0 != 0;
            if !IsWindowVisible(h).as_bool() || !app && (style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 != 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
                return None;
            }
            let mut cloaked = 0u32;
            // 2 is the shell's doing: on another virtual desktop, or an app kept ready.
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4).is_ok() && cloaked != 0 {
                return None;
            }
            let mut b = [0u16; 256];
            let n = GetWindowTextW(h, &mut b).max(0) as usize;
            let title = String::from_utf16_lossy(&b[..n]);
            let n = GetClassNameW(h, &mut b).max(0) as usize;
            let class = String::from_utf16_lossy(&b[..n]);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if title.trim().is_empty() || class == "Progman" || pid == me && class != "FlowIslandSettings" {
                return None;
            }
            let mut icon = super::audio::program_path(pid).unwrap_or_default();
            if class == "ApplicationFrameWindow" {
                let id = SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|s| s.GetValue(&APP_ID)).map(|v: PROPVARIANT| v.to_string()).unwrap_or_default();
                icon = if id.is_empty() { String::new() } else { format!("shell:AppsFolder\\{id}") };
            }
            let app = names.entry(icon.clone()).or_insert_with(|| if icon.is_empty() {
                String::new()
            } else if icon.starts_with("shell:") {
                display(&icon).unwrap_or_default()
            } else {
                super::audio::program_name(&icon).unwrap_or_default()
            }).clone();
            Some(Window { id: h.0 as isize, title, app, icon })
        }).collect()
    }
}

unsafe fn display(item: &str) -> Option<String> {
    let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(item), None).ok()?;
    let p: PWSTR = i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s
}

/// Brings a window to the front.
pub fn switch(id: isize) {
    let h = HWND(id as _);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

/// Asks a window to close, which may ask the user in turn.
pub fn close(id: isize) {
    unsafe { let _ = PostMessageW(Some(HWND(id as _)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rows() {
        let f = |p: &str, folder| Some(File { path: p.into(), folder });
        assert_eq!(row("file:C:/Users/me/a b#1%20.txt|.txt"), f("C:\\Users\\me\\a b#1%20.txt", false));
        assert_eq!(row("file:///D:/x|Directory"), f("D:\\x", true));
        assert_eq!(row("file://nas/share/x|.x"), f("\\\\nas\\share\\x", false));
        assert_eq!(row("file:C:/Users/me/AppData/x|.x"), None);
        assert_eq!(row("mapi:x|y"), None);
    }
}
