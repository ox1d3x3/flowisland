//! A small window that asks for a line of text.
use std::cell::RefCell;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

const INPUT: i32 = 100;

thread_local! {
    static TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Builds the dialog in memory. Windows wants each part to start at a multiple of four bytes.
fn template(title: &str, question: &str) -> Vec<u32> {
    let mut t: Vec<u16> = Vec::new();
    let long = |t: &mut Vec<u16>, v: u32| t.extend([v as u16, (v >> 16) as u16]);
    let text = |t: &mut Vec<u16>, s: &str| t.extend(s.encode_utf16().chain([0]));
    long(&mut t, (DS_SETFONT | DS_MODALFRAME | DS_CENTER | DS_SETFOREGROUND) as u32 | (WS_POPUP | WS_CAPTION | WS_SYSMENU).0);
    long(&mut t, WS_EX_TOPMOST.0);
    t.extend([4, 0, 0, 220, 74, 0, 0]); // Four parts, place and size, no menu, plain class.
    text(&mut t, title);
    t.push(9);
    text(&mut t, "Segoe UI");
    let mut part = |style: u32, at: [u16; 4], id: i32, class: u16, s: &str| {
        if t.len() % 2 == 1 { t.push(0) }
        t.extend([style as u16, (style >> 16) as u16, 0, 0]);
        t.extend(at);
        t.extend([id as u16, 0xffff, class]);
        t.extend(s.encode_utf16().chain([0]));
        t.push(0);
    };
    let shown = (WS_CHILD | WS_VISIBLE).0;
    part(shown, [10, 9, 200, 10], -1, 0x82, question);
    part(shown | (WS_TABSTOP | WS_BORDER).0 | ES_AUTOHSCROLL as u32, [10, 22, 200, 14], INPUT, 0x81, "");
    part(shown | WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, [106, 50, 50, 15], IDOK.0, 0x80, "OK");
    part(shown | WS_TABSTOP.0, [160, 50, 50, 15], IDCANCEL.0, 0x80, "Cancel");
    t.chunks(2).map(|c| c[0] as u32 | (c.get(1).copied().unwrap_or(0) as u32) << 16).collect()
}

unsafe extern "system" fn answer(h: HWND, m: u32, wp: WPARAM, _: LPARAM) -> isize {
    match m {
        WM_INITDIALOG => {
            let old = TEXT.with(|t| HSTRING::from(t.borrow().as_str()));
            let _ = SetDlgItemTextW(h, INPUT, &old);
            if let Ok(e) = GetDlgItem(Some(h), INPUT) {
                SendMessageW(e, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                let _ = SetFocus(Some(e));
            }
            0 // The focus is already where it belongs.
        }
        WM_COMMAND if matches!(MESSAGEBOX_RESULT((wp.0 & 0xffff) as i32), IDOK | IDCANCEL) => {
            let ok = (wp.0 & 0xffff) as i32 == IDOK.0;
            if ok {
                let mut b = [0u16; 2048];
                let n = GetDlgItemTextW(h, INPUT, &mut b) as usize;
                TEXT.with(|t| *t.borrow_mut() = String::from_utf16_lossy(&b[..n]).trim().to_string());
            }
            let _ = EndDialog(h, ok as isize);
            1
        }
        _ => 0,
    }
}

/// None if it was cancelled or left empty.
pub fn line(title: &str, question: &str, now: &str) -> Option<String> {
    TEXT.with(|t| *t.borrow_mut() = now.into());
    let t = template(title, question);
    let ok = unsafe {
        let inst: HINSTANCE = GetModuleHandleW(PCWSTR::null()).ok()?.into();
        DialogBoxIndirectParamW(Some(inst), t.as_ptr() as *const DLGTEMPLATE, None, Some(answer), LPARAM(0))
    };
    let s = TEXT.with(|t| t.borrow().clone());
    (ok == 1 && !s.is_empty()).then_some(s)
}
