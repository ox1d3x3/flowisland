//! Everything in Windows' Start menu, and its icons, on a thread of its own.
use super::{Msg, Ui};
use crate::core::search::App;
use crate::core::state::Image;
use std::collections::HashSet;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, Result};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::*;

pub enum Cmd {
    /// What is there, unless that was just told.
    List,
    Icon(String),
}

pub enum News {
    All(Vec<App>),
    Icon(String, Option<Image>),
}

/// New programs are found again after this.
const OLD: Duration = Duration::from_secs(20);

pub fn start(ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut told: Option<Instant> = None;
        while let Ok(c) = rx.recv() {
            let _work = super::watch::work("apps");
            let news = match c {
                Cmd::List if told.is_some_and(|t| t.elapsed() < OLD) => continue,
                Cmd::List => {
                    let from = Instant::now();
                    match unsafe { all() } {
                        Ok(v) => {
                            super::trace::note(|| format!("{} apps in {} ms", v.len(), from.elapsed().as_millis()));
                            told = Some(Instant::now());
                            News::All(v)
                        }
                        Err(e) => {
                            super::log(&format!("the list of apps: {e}"));
                            continue;
                        }
                    }
                }
                Cmd::Icon(id) => {
                    let i = unsafe { super::shelf::picture(&format!("shell:AppsFolder\\{id}")) };
                    News::Icon(id, i)
                }
            };
            if !ui.send(Msg::Apps(news)) { return }
        }
    });
    tx
}

unsafe fn all() -> Result<Vec<App>> {
    let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
    let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
    let text = |i: &IShellItem, k: SIGDN| -> Option<String> {
        let p = i.GetDisplayName(k).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    };
    let (mut out, mut seen) = (vec![], HashSet::new());
    loop {
        let mut one = [None];
        let mut n = 0;
        if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
            break;
        }
        let Some(i) = one[0].take() else { break };
        let (Some(name), Some(id)) = (text(&i, SIGDN_NORMALDISPLAY), text(&i, SIGDN_PARENTRELATIVEPARSING)) else { continue };
        // The Start menu also has links to web pages, and ways to remove programs.
        let low = name.to_lowercase();
        if id.contains("://") || low.starts_with("uninstall") || low.ends_with(" uninstall") || name.trim().is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        out.push(App { name, id });
    }
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    Ok(out)
}
