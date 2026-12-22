//! Watches the folder being looked at, so the view updates by itself.
use crate::win::{long_path, wide};
use std::sync::Arc;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::PCWSTR;

struct Stop(HANDLE);
unsafe impl Send for Stop {}
unsafe impl Sync for Stop {}
impl Drop for Stop {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Stops watching when dropped.
pub struct DirWatch(Arc<Stop>);

impl Drop for DirWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.0.0);
        }
    }
}

impl DirWatch {
    pub fn new(dir: &str, changed: impl Fn() + Send + 'static) -> Option<DirWatch> {
        unsafe {
            let p = wide(&long_path(dir));
            let stop = Arc::new(Stop(CreateEventW(None, true, false, None).ok()?));
            let h = CreateFileW(
                PCWSTR(p.as_ptr()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
            .ok()?;
            let (h, s) = (h.0 as usize, stop.clone());
            std::thread::Builder::new()
                .name("folder-watch".into())
                .spawn(move || {
                    let h = HANDLE(h as *mut _);
                    let mut buf = vec![0u32; 4096];
                    if let Ok(ev) = CreateEventW(None, true, false, None) {
                        loop {
                            let mut ov = OVERLAPPED { hEvent: ev, ..Default::default() };
                            let what = FILE_NOTIFY_CHANGE_FILE_NAME
                                | FILE_NOTIFY_CHANGE_DIR_NAME
                                | FILE_NOTIFY_CHANGE_SIZE
                                | FILE_NOTIFY_CHANGE_LAST_WRITE
                                | FILE_NOTIFY_CHANGE_ATTRIBUTES;
                            if ReadDirectoryChangesW(h, buf.as_mut_ptr() as _, 16384, false, what, None, Some(&mut ov), None).is_err() {
                                break;
                            }
                            let r = WaitForMultipleObjects(&[s.0, ev], false, INFINITE);
                            let mut n = 0;
                            if r == WAIT_OBJECT_0 {
                                // Wait for the cancel to finish: Windows still owns the buffer until then.
                                let _ = CancelIoEx(h, Some(&ov));
                                let _ = GetOverlappedResult(h, &ov, &mut n, true);
                                break;
                            }
                            if GetOverlappedResult(h, &ov, &mut n, true).is_err() {
                                changed();
                                break;
                            }
                            changed();
                        }
                        let _ = CloseHandle(ev);
                    }
                    let _ = CloseHandle(h);
                })
                .ok()?;
            Some(DirWatch(stop))
        }
    }
}
