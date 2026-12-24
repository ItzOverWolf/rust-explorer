//! The window's frame: glass effect, rounded corners, and handing folders to an already open window.
use crate::settings::Blur;
use crate::shell::Hwnd;
use crate::win::wide;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub fn set_frame(h: Hwnd, blur: Blur, dark: bool) {
    unsafe {
        let set = |a: DWMWINDOWATTRIBUTE, v: i32| {
            let _ = DwmSetWindowAttribute(h.get(), a, &v as *const _ as *const _, 4);
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as i32);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
        let m = if blur == Blur::None { 0 } else { -1 };
        let _ = DwmExtendFrameIntoClientArea(h.get(), &MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m });
        set(
            DWMWA_SYSTEMBACKDROP_TYPE,
            match blur {
                Blur::None => DWMSBT_NONE.0,
                Blur::Acrylic => DWMSBT_TRANSIENTWINDOW.0,
                Blur::Mica => DWMSBT_MAINWINDOW.0,
            },
        );
    }
}

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};

/// Where the maximize button is, in window pixels: left, top, right, bottom.
static MAX_BUTTON: [AtomicI32; 4] = [const { AtomicI32::new(0) }; 4];
static MAX_HOT: AtomicBool = AtomicBool::new(false);

pub fn place_max_button(r: [i32; 4]) {
    MAX_BUTTON.iter().zip(r).for_each(|(a, v)| a.store(v, Relaxed));
}

/// Whether the mouse is on the maximize button. Windows keeps that to itself so it can show snap layouts.
pub fn max_button_hot() -> bool {
    MAX_HOT.load(Relaxed)
}

/// Makes our drawing cover the whole window, without Windows' own title bar peeking through.
pub fn own_frame(h: Hwnd) {
    unsafe {
        let _ = SetWindowSubclass(h.get(), Some(frame_proc), 1, 0);
        let s = GetWindowLongPtrW(h.get(), GWL_STYLE);
        SetWindowLongPtrW(h.get(), GWL_STYLE, s & !(WS_SYSMENU.0 as isize));
        let _ = SetWindowPos(h.get(), None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

unsafe extern "system" fn frame_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let hot = |on: bool| {
            if MAX_HOT.swap(on, Relaxed) != on {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(h), None, false);
            }
        };
        match m {
            WM_NCCALCSIZE if wp.0 != 0 && !IsZoomed(h).as_bool() => return LRESULT(0),
            WM_STYLECHANGING if wp.0 as i32 == GWL_STYLE.0 => {
                // The system menu style is what makes Windows draw its own buttons.
                let s = &mut *(lp.0 as *mut STYLESTRUCT);
                s.styleNew &= !WS_SYSMENU.0;
            }
            WM_NCHITTEST => {
                let mut p = POINT { x: (lp.0 & 0xffff) as i16 as i32, y: (lp.0 >> 16 & 0xffff) as i16 as i32 };
                let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
                let [l, t, r, b] = [0, 1, 2, 3].map(|i| MAX_BUTTON[i].load(Relaxed));
                let on = p.x >= l && p.x < r && p.y >= t && p.y < b;
                hot(on);
                if on {
                    return LRESULT(HTMAXBUTTON as isize);
                }
            }
            WM_NCMOUSEMOVE if wp.0 == HTMAXBUTTON as usize => {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
            }
            WM_NCMOUSELEAVE => hot(false),
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp.0 == HTMAXBUTTON as usize => return LRESULT(0),
            WM_NCLBUTTONUP if wp.0 == HTMAXBUTTON as usize => {
                let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                hot(false);
                return LRESULT(0);
            }
            _ => {}
        }
        DefSubclassProc(h, m, wp, lp)
    }
}

/// Mouse position in screen pixels.
pub fn mouse() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// Mouse position in window pixels, even while another program is dragging something over it.
pub fn mouse_in(h: Hwnd) -> (i32, i32) {
    let (x, y) = mouse();
    let mut p = POINT { x, y };
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h.get(), &mut p);
    }
    (p.x, p.y)
}

/// The name under which an open window is found.
fn door_name() -> Vec<u16> {
    if cfg!(feature = "drive") {
        // Tests never knock at the copy someone is using, nor at each other.
        return wide(&format!("RustExplorerDoor {}", crate::settings::data_dir().display()));
    }
    wide("RustExplorerDoor")
}

/// The app's window, told to whoever knocks.
static MAIN: AtomicIsize = AtomicIsize::new(0);
type Knock = Box<dyn Fn(String) + Send>;
thread_local! {
    static KNOCK: std::cell::RefCell<Option<Knock>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn door(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_COPYDATA && lp.0 != 0 {
            let c = &*(lp.0 as *const COPYDATASTRUCT);
            if c.dwData == 0x5258 && c.cbData < 128 * 1024 && !c.lpData.is_null() {
                let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                let s = String::from_utf8_lossy(b).into_owned();
                KNOCK.with(|k| {
                    if let Some(f) = k.borrow().as_ref() {
                        f(s)
                    }
                });
                return LRESULT(MAIN.load(Relaxed));
            }
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

/// If the app is already open, passes the folder on to it. Returns whether that worked.
pub fn hand_over(path: &str) -> bool {
    let name = door_name();
    unsafe {
        let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), None, PCWSTR(name.as_ptr()), None) else { return false };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let c = COPYDATASTRUCT { dwData: 0x5258, cbData: path.len() as u32, lpData: path.as_ptr() as *mut _ };
        let mut r = 0usize;
        let sent = SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut r)).0 != 0;
        if !sent || r == 0 {
            return false;
        }
        // Windows lets this fresh program change what is in front more readily than one that was in the background.
        bring_forward(Hwnd(r as isize));
        true
    }
}

/// Listens for later launches.
pub fn listen(main: Hwnd, f: impl Fn(String) + Send + 'static) {
    MAIN.store(main.0, Relaxed);
    std::thread::spawn(move || unsafe {
        KNOCK.with(|k| *k.borrow_mut() = Some(Box::new(f)));
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let name = door_name();
        let name = PCWSTR(name.as_ptr());
        let wc = WNDCLASSW { lpfnWndProc: Some(door), hInstance: hi.into(), lpszClassName: name, ..Default::default() };
        RegisterClassW(&wc);
        if CreateWindowExW(Default::default(), name, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi.into()), None).is_err() {
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

pub fn bring_forward(h: Hwnd) {
    unsafe {
        if IsIconic(h.get()).as_bool() {
            let _ = ShowWindow(h.get(), SW_RESTORE);
        }
        let _ = SetForegroundWindow(h.get());
    }
}

pub fn fatal(text: &str) {
    let t = wide(text);
    unsafe {
        MessageBoxW(None, PCWSTR(t.as_ptr()), w!("Rust Explorer"), MB_ICONERROR);
    }
}
