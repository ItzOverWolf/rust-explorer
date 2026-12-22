//! Asks Windows to report every change on a drive, so the index never goes out of date.
use super::Drive;
use crate::win::{long_path, wide};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    ReadDirectoryChangesW,
};
use windows::core::PCWSTR;

/// Starts watching. Returns false if Windows refuses, in which case the drive is rescanned now and then instead.
pub fn start(drive: Arc<Drive>) -> bool {
    let p = wide(&long_path(&drive.root));
    let h = unsafe {
        CreateFileW(
            PCWSTR(p.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    };
    let Ok(h) = h else { return false };
    let h = h.0 as usize;
    let (armed_tx, armed_rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("watch".into())
        .spawn(move || {
            let h = HANDLE(h as *mut _);
            let mut buf = vec![0u32; 256 * 1024 / 4];
            let _ = armed_tx.send(());
            loop {
                let mut got = 0u32;
                let r = unsafe {
                    ReadDirectoryChangesW(
                        h,
                        buf.as_mut_ptr() as *mut _,
                        (buf.len() * 4) as u32,
                        true,
                        FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME,
                        Some(&mut got),
                        None,
                        None,
                    )
                };
                if drive.stop.load(Ordering::Relaxed) {
                    break;
                }
                if r.is_err() {
                    drive.watching.store(false, Ordering::Relaxed);
                    break;
                }
                if got == 0 {
                    // So much changed at once that Windows dropped the details: read the drive again.
                    drive.mark_all();
                    continue;
                }
                let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, got as usize) };
                drive.mark(changed_folders(bytes));
            }
            unsafe {
                let _ = CloseHandle(h);
            }
        })
        .is_ok()
        && armed_rx.recv().is_ok()
}

fn changed_folders(b: &[u8]) -> Vec<String> {
    let u = |i: usize| b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()) as usize);
    let (mut at, mut out) = (0, Vec::<String>::new());
    loop {
        let (next, len) = (u(at), u(at + 8));
        if let Some(raw) = b.get(at + 12..at + 12 + len) {
            let w: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let p = String::from_utf16_lossy(&w);
            let dir = p.rfind('\\').map_or("", |i| &p[..i]);
            if out.last().is_none_or(|l| l != dir) {
                out.push(dir.to_string());
            }
        }
        if next == 0 {
            return out;
        }
        at += next;
    }
}
