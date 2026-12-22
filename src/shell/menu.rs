//! The full Windows right-click menu, including entries added by other programs (7-Zip, VLC and so on).
//! It runs on its own thread, so a slow entry can't freeze the window.
use super::{Pidl, item_array, on_shell_thread, pidl};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCSTR, PCWSTR, Result, w};

#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Nothing,
    /// We handle renaming ourselves, inside the list.
    Rename,
    Done,
}

thread_local! {
    static SUB: RefCell<(Option<IContextMenu2>, Option<IContextMenu3>)> = const { RefCell::new((None, None)) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // Lets "Send to", "Open with" and icons draw themselves.
        if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
            let (two, three) = SUB.with(|s| s.borrow().clone());
            if let Some(c) = three {
                let mut r = LRESULT(0);
                if c.HandleMenuMsg2(m, wp, lp, Some(&mut r)).is_ok() {
                    return r;
                }
            } else if let Some(c) = two
                && c.HandleMenuMsg(m, wp, lp).is_ok()
            {
                return LRESULT(if m == WM_INITMENUPOPUP { 0 } else { 1 });
            }
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

/// `paths` empty means the menu for the folder's own background.
pub fn show(folder: String, paths: Vec<String>, at: (i32, i32), done: impl FnOnce(Picked) + Send + 'static) {
    on_shell_thread("menu", move || {
        let r = unsafe { run(&folder, &paths, at) };
        SUB.with(|s| *s.borrow_mut() = (None, None));
        done(r.unwrap_or(Picked::Nothing));
    });
}

unsafe fn context_menu(folder: &str, paths: &[String], owner: HWND) -> Result<IContextMenu> {
    unsafe {
        if paths.is_empty() {
            let p: Pidl = pidl(folder)?;
            let f: IShellFolder = SHBindToObject(None, p.0, None)?;
            f.CreateViewObject(owner)
        } else {
            item_array(paths)?.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject)
        }
    }
}

unsafe fn run(folder: &str, paths: &[String], at: (i32, i32)) -> Result<Picked> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: w!("RustExplorerMenu"), ..Default::default() };
        RegisterClassW(&wc);
        let own = CreateWindowExW(WS_EX_TOOLWINDOW, w!("RustExplorerMenu"), None, WS_POPUP, at.0, at.1, 0, 0, None, None, Some(hi), None)?;
        let menu = CreatePopupMenu()?;
        let result = (|| {
            let cm = context_menu(folder, paths, own)?;
            SUB.with(|s| *s.borrow_mut() = (cm.cast().ok(), cm.cast().ok()));
            cm.QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL | CMF_CANRENAME | CMF_EXPLORE).ok()?;
            let _ = ShowWindow(own, SW_SHOW);
            let _ = SetForegroundWindow(own);
            let id = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.0, at.1, own, None).0;
            let _ = PostMessageW(Some(own), WM_NULL, WPARAM(0), LPARAM(0));
            if id <= 0 {
                return Ok(Picked::Nothing);
            }
            let cmd = (id - 1) as usize;
            let mut verb = [0u16; 128];
            let _ = cm.GetCommandString(cmd, GCS_VERBW, None, windows::core::PSTR(verb.as_mut_ptr() as *mut u8), verb.len() as u32);
            if crate::win::from_wide(&verb).eq_ignore_ascii_case("rename") {
                return Ok(Picked::Rename);
            }
            let dir = crate::win::wide(folder);
            let c = CMINVOKECOMMANDINFOEX {
                cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE | SEE_MASK_NOASYNC,
                hwnd: own,
                lpVerb: PCSTR(cmd as *const u8),
                lpVerbW: PCWSTR(cmd as *const u16),
                lpDirectoryW: PCWSTR(dir.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ptInvoke: POINT { x: at.0, y: at.1 },
                ..Default::default()
            };
            cm.InvokeCommand(&c as *const _ as *const CMINVOKECOMMANDINFO)?;
            // Some entries finish their work through this window's messages.
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_secs(3) {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            Ok(Picked::Done)
        })();
        let _ = DestroyMenu(menu);
        let _ = DestroyWindow(own);
        result
    }
}

/// The Properties window for one or more items.
pub fn properties(paths: Vec<String>) {
    on_shell_thread("properties", move || unsafe {
        let Ok(a) = item_array(&paths) else { return };
        let Ok(d) = a.BindToHandler::<_, windows::Win32::System::Com::IDataObject>(None::<&IBindCtx>, &BHID_DataObject) else { return };
        if SHMultiFileProperties(&d, 0).is_err() {
            return;
        }
        // The window belongs to this thread: stay until it is closed.
        let mut quiet = 0;
        while quiet < 40 {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            quiet = if thread_has_window() { 0 } else { quiet + 1 };
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    });
}

fn thread_has_window() -> bool {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    unsafe extern "system" fn see(h: HWND, lp: LPARAM) -> windows::core::BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                *(lp.0 as *mut bool) = true;
            }
        }
        true.into()
    }
    let mut any = false;
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(see), LPARAM(&mut any as *mut _ as isize));
    }
    any
}
