//! Files dragged onto the island and off it again, and their pictures.
use super::{Msg, Ui};
use crate::core::shelf::Item;
use crate::core::state::Image;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use windows::core::{implement, Ref, Result, HSTRING};
use windows::Win32::Foundation::{HWND, POINTL, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;

/// Files are leaving the shelf, so they need not come back to it.
static LEAVING: AtomicBool = AtomicBool::new(false);

const FILES: FORMATETC = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };

#[implement(IDropTarget)]
struct Target {
    ui: Ui,
    good: AtomicBool,
}

impl Target {
    /// The files stay where they are, but not every app offers a link.
    unsafe fn answer(&self, effect: *mut DROPEFFECT) {
        let can = *effect;
        *effect = if !self.good.load(Relaxed) { DROPEFFECT_NONE } else if can.contains(DROPEFFECT_LINK) { DROPEFFECT_LINK } else { can & DROPEFFECT_COPY };
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let good = !LEAVING.load(Relaxed) && data.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&FILES) }.is_ok());
        self.good.store(good, Relaxed);
        if good {
            self.ui.send(Msg::Dragged(true));
        }
        unsafe { self.answer(effect) };
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { self.answer(effect) };
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if self.good.swap(false, Relaxed) {
            self.ui.send(Msg::Dragged(false));
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { self.answer(effect) };
        if self.good.swap(false, Relaxed) {
            self.ui.send(Msg::Dropped(data.as_ref().map(|d| unsafe { files(d) }).unwrap_or_default()));
        }
        Ok(())
    }
}

unsafe fn files(d: &IDataObject) -> Vec<String> {
    let Ok(mut m) = d.GetData(&FILES) else { return vec![] };
    let h = HDROP(m.u.hGlobal.0);
    let v = (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
        let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
        let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
        String::from_utf16_lossy(&b[..n])
    }).collect();
    ReleaseStgMedium(&mut m);
    v
}

/// Lets files be dropped on the island, or not any more.
pub fn accept(hwnd: HWND, ui: Ui, on: bool) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
        if on {
            let t: IDropTarget = Target { ui, good: AtomicBool::new(false) }.into();
            if let Err(e) = RegisterDragDrop(hwnd, &t) {
                super::log(&format!("files can't be dropped on the island: {e}"));
            }
        }
    }
}

/// Drags these files away. Comes back once they were dropped somewhere.
pub fn drag(hwnd: HWND, paths: &[String]) {
    unsafe {
        let mut ids: Vec<*const ITEMIDLIST> = Vec::new();
        for p in paths {
            let mut id = std::ptr::null_mut();
            if SHParseDisplayName(&HSTRING::from(p.as_str()), None, &mut id, 0, None).is_ok() {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return;
        }
        LEAVING.store(true, Relaxed);
        // Copying is the usual, but holding Shift moves them, as from a folder.
        let r = SHCreateShellItemArrayFromIDLists(&ids)
            .and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
            .and_then(|d| SHDoDragDrop(Some(hwnd), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK));
        LEAVING.store(false, Relaxed);
        if let Err(e) = r {
            super::log(&format!("could not drag files: {e}"));
        }
        ids.into_iter().for_each(|i| ILFree(Some(i)));
    }
}

/// Looks at the files, which may take long on a network drive.
pub fn look(ui: Ui, items: Vec<Item>) {
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let v = items.into_iter().map(|mut i| {
            match std::fs::metadata(&i.path) {
                Ok(m) => (i.folder, i.size, i.gone) = (m.is_dir(), m.is_file().then(|| m.len()), false),
                Err(_) => i.gone = true,
            }
            if i.icon.is_none() && !i.gone {
                i.icon = unsafe { picture(&i.path) }.map(Arc::new);
            }
            i
        }).collect();
        ui.send(Msg::Shelf(v));
        unsafe { CoUninitialize() };
    });
}

/// A thumbnail, or the icon of its kind.
pub unsafe fn picture(path: &str) -> Option<Image> {
    drawn(path, SIIGBF_RESIZETOFIT)
}

/// Its thumbnail if Windows has one at hand, and otherwise only the sign of its kind: making one
/// takes long, and may even fetch the file from the cloud.
pub unsafe fn small(path: &str) -> Option<Image> {
    drawn(path, SIIGBF_RESIZETOFIT | SIIGBF_INCACHEONLY | SIIGBF_THUMBNAILONLY).or_else(|| drawn(path, SIIGBF_RESIZETOFIT | SIIGBF_ICONONLY))
}

unsafe fn drawn(path: &str, how: SIIGBF) -> Option<Image> {
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
    let b = f.GetImage(SIZE { cx: 64, cy: 64 }, how).ok()?;
    let mut info = BITMAP::default();
    GetObjectW(HGDIOBJ(b.0), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as _));
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    let mut out = None;
    if w > 0 && h > 0 && w <= 512 && h <= 512 {
        let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        if GetDIBits(dc, b, 0, h as u32, Some(bgra.as_mut_ptr() as _), &mut head, DIB_RGB_COLORS) != 0 {
            // Photos come without transparency, which reads as fully transparent.
            if bgra.chunks_exact(4).all(|p| p[3] == 0) {
                bgra.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            out = Some(Image { w: w as u32, h: h as u32, bgra });
        }
        ReleaseDC(None, dc);
    }
    let _ = DeleteObject(HGDIOBJ(b.0));
    out
}
