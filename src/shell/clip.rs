//! Cut, copy and paste of files, compatible with File Explorer in both directions.
use super::Hwnd;
use crate::win::{from_wide, wide};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};
use windows::core::w;

struct Open;
impl Open {
    fn new(owner: Hwnd) -> Option<Open> {
        // Another program may be holding the clipboard for a moment.
        for _ in 0..10 {
            if unsafe { OpenClipboard(Some(owner.get())) }.is_ok() {
                return Some(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

unsafe fn put(format: u32, bytes: &[u8]) -> bool {
    unsafe {
        let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else { return false };
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h);
        if SetClipboardData(format, Some(HANDLE(h.0))).is_err() {
            let _ = GlobalFree(Some(h));
            return false;
        }
        true
    }
}

pub fn set_files(paths: &[String], cut: bool, owner: Hwnd) -> bool {
    let Some(_c) = Open::new(owner) else { return false };
    unsafe {
        let _ = EmptyClipboard();
        let head = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
        let mut b = std::slice::from_raw_parts(&head as *const _ as *const u8, size_of::<DROPFILES>()).to_vec();
        for p in paths {
            b.extend(wide(p).iter().flat_map(|c| c.to_le_bytes()));
        }
        b.extend([0, 0]);
        let effect: u32 = if cut { 2 } else { 5 };
        put(CF_HDROP.0 as u32, &b) && put(RegisterClipboardFormatW(w!("Preferred DropEffect")), &effect.to_le_bytes())
    }
}

/// Files waiting to be pasted, and whether they were cut.
pub fn get_files(owner: Hwnd) -> Option<(Vec<String>, bool)> {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_err() {
            return None;
        }
        let _c = Open::new(owner)?;
        let h = HDROP(GetClipboardData(CF_HDROP.0 as u32).ok()?.0);
        let n = DragQueryFileW(h, u32::MAX, None);
        let mut v = vec![];
        for i in 0..n {
            let len = DragQueryFileW(h, i, None);
            let mut b = vec![0u16; len as usize + 1];
            DragQueryFileW(h, i, Some(&mut b));
            v.push(from_wide(&b));
        }
        let mut cut = false;
        if let Ok(e) = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect"))) {
            let g = HGLOBAL(e.0);
            let p = GlobalLock(g) as *const u32;
            if !p.is_null() {
                cut = p.read_unaligned() & 2 != 0 && p.read_unaligned() & 1 == 0;
                let _ = GlobalUnlock(g);
            }
        }
        Some((v, cut))
    }
}

pub fn has_files() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_ok() }
}

/// Changes whenever anything is copied anywhere, so we only look when needed.
pub fn stamp() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub fn get_text(owner: Hwnd) -> Option<String> {
    unsafe {
        IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).ok()?;
        let _c = Open::new(owner)?;
        let g = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return None;
        }
        let s = from_wide(std::slice::from_raw_parts(p, GlobalSize(g) / 2));
        let _ = GlobalUnlock(g);
        Some(s)
    }
}

pub fn set_text(text: &str, owner: Hwnd) -> bool {
    let Some(_c) = Open::new(owner) else { return false };
    unsafe {
        let _ = EmptyClipboard();
        let b: Vec<u8> = wide(text).iter().flat_map(|c| c.to_le_bytes()).collect();
        put(CF_UNICODETEXT.0 as u32, &b)
    }
}

pub fn clear(owner: Hwnd) {
    if let Some(_c) = Open::new(owner) {
        unsafe {
            let _ = EmptyClipboard();
        }
    }
}
