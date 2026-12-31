//! Reading what Windows knows about devices.
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::DEVPROPKEY;

/// Splits a list of zero-terminated strings.
pub fn strings(b: &[u16]) -> Vec<String> {
    b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

pub fn text(b: &[u8]) -> String {
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&u).trim_end_matches('\0').to_string()
}

/// Ids of the present devices in a setup class such as Bluetooth.
pub fn ids(class: &str) -> Vec<String> {
    list(&HSTRING::from(class), CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT)
}

/// Ids of every present device.
pub fn all_ids() -> Vec<String> {
    list(&HSTRING::new(), CM_GETIDLIST_FILTER_PRESENT)
}

fn list(class: &HSTRING, flags: u32) -> Vec<String> {
    unsafe {
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, class, flags) != CR_SUCCESS {
            return vec![];
        }
        let mut b = vec![0u16; n as usize + 64];
        if CM_Get_Device_ID_ListW(class, &mut b, flags) != CR_SUCCESS {
            return vec![];
        }
        strings(&b)
    }
}

pub fn node(id: &str) -> Option<u32> {
    let mut n = 0;
    unsafe { (CM_Locate_DevNodeW(&mut n, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some(n) }
}

pub fn property(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let mut b = vec![0u8; 1024];
    let (mut n, mut t) = (b.len() as u32, DEVPROPTYPE::default());
    unsafe {
        if CM_Get_DevNode_PropertyW(node, key, &mut t, Some(b.as_mut_ptr()), &mut n, 0) != CR_SUCCESS {
            return None;
        }
    }
    b.truncate(n as usize);
    Some(b)
}

pub fn interface_property(path: &str, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let path = HSTRING::from(path);
    let mut b = vec![0u8; 1024];
    let (mut n, mut t) = (b.len() as u32, DEVPROPTYPE::default());
    unsafe {
        if CM_Get_Device_Interface_PropertyW(PCWSTR(path.as_ptr()), key, &mut t, Some(b.as_mut_ptr()), &mut n, 0) != CR_SUCCESS {
            return None;
        }
    }
    b.truncate(n as usize);
    Some(b)
}

pub fn guid(node: u32, key: &DEVPROPKEY) -> Option<GUID> {
    let b: [u8; 16] = property(node, key)?.try_into().ok()?;
    Some(GUID {
        data1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        data2: u16::from_le_bytes([b[4], b[5]]),
        data3: u16::from_le_bytes([b[6], b[7]]),
        data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
    })
}
