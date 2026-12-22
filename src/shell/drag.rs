//! Dragging files out of the window into other programs.
use super::{Hwnd, item_array};
use windows::Win32::System::Com::{IBindCtx, IDataObject};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropSource};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{BHID_DataObject, SHDoDragDrop};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

/// Hands the drag over to Windows until the mouse is let go. Must run on the window's own thread.
pub fn drag_out(paths: &[String], window: Hwnd) -> bool {
    unsafe {
        // If the button is already up, Windows would drop the files on whatever happens to be under the mouse.
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        if !cfg!(feature = "drive") && GetAsyncKeyState(button.0 as i32) >= 0 {
            return false;
        }
        let Ok(a) = item_array(paths) else { return false };
        let Ok(d) = a.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject) else { return false };
        SHDoDragDrop(Some(window.get()), &d, source().as_ref(), DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK).is_ok()
    }
}

/// Windows' own drag behaviour.
#[cfg(not(feature = "drive"))]
fn source() -> Option<IDropSource> {
    None
}

/// In tests the drag always calls itself off after a moment, so nothing can land anywhere.
#[cfg(feature = "drive")]
fn source() -> Option<IDropSource> {
    use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
    use windows::Win32::System::{Ole::*, SystemServices::MODIFIERKEYS_FLAGS};
    use windows::core::{BOOL, HRESULT, implement};
    #[implement(IDropSource)]
    struct Never(std::time::Instant);
    impl IDropSource_Impl for Never_Impl {
        fn QueryContinueDrag(&self, _: BOOL, _: MODIFIERKEYS_FLAGS) -> HRESULT {
            if self.0.elapsed().as_millis() > 400 { DRAGDROP_S_CANCEL } else { S_OK }
        }
        fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }
    // Windows' drag loop sleeps until the mouse moves. This wakes it without touching the real mouse.
    let ui = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    std::thread::spawn(move || {
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
            let _ = unsafe { PostThreadMessageW(ui, WM_MOUSEMOVE, WPARAM(0), LPARAM(0)) };
        }
    });
    Some(Never(std::time::Instant::now()).into())
}
