//! "Show in folder" from other programs.
//!
//! Windows opens the folder first, then looks for a window that shows it and asks that window to select the
//! files. Without an answer the other program waits 20 seconds, so for a moment after a folder was opened
//! from outside we answer here.
use super::{Hwnd, Pidl, on_shell_thread, pidl};
use crate::win::from_wide;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// How long to stay ready for the question.
const READY: Duration = Duration::from_secs(5);
/// Several files are asked for one by one, right after each other.
const MORE: Duration = Duration::from_millis(120);

#[derive(Default)]
struct Asked {
    paths: Vec<String>,
    last: Option<Instant>,
}

/// Looks like a File Explorer window to Windows, as far as selecting files goes.
// Not agile: Windows has to call it on its own thread, which is what makes the `Rc`s fine.
#[implement(IWebBrowserApp, IServiceProvider, IShellView, Agile = false)]
struct Desk {
    hwnd: Hwnd,
    folder: Rc<Pidl>,
    asked: Rc<RefCell<Asked>>,
}

/// A place in Windows' list of folder windows. It has to be given back: Windows keeps it even after the
/// program is gone, and would then ask nobody to show that folder.
struct Ticket<'a>(&'a IShellWindows, i32);
impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        let _ = unsafe { self.0.Revoke(self.1) };
    }
}

static CLOSING: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicUsize = AtomicUsize::new(0);

/// Gives everything back before the program ends.
pub fn finish() {
    CLOSING.store(true, SeqCst);
    let end = Instant::now() + Duration::from_secs(1);
    while BUSY.load(SeqCst) > 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Calls `found` with the files another program wants to see in `folder`, if there are any.
pub fn answer(folder: String, hwnd: Hwnd, found: impl FnOnce(Vec<String>) + Send + 'static) {
    BUSY.fetch_add(1, SeqCst);
    on_shell_thread("reveal", move || {
        let asked = wait(&folder, hwnd).unwrap_or_default();
        BUSY.fetch_sub(1, SeqCst);
        if !asked.is_empty() {
            found(asked);
        }
    });
}

fn wait(folder: &str, hwnd: Hwnd) -> Result<Vec<String>> {
    let id = Rc::new(pidl(folder)?);
    let asked = Rc::new(RefCell::new(Asked::default()));
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let desk: IWebBrowserApp = Desk { hwnd, folder: id.clone(), asked: asked.clone() }.into();
        let place = InitVariantFromBuffer(id.0 as *const _, ILGetSize(Some(id.0)))?;
        let (_pending, _window) = {
            static ONE_BY_ONE: Mutex<()> = Mutex::new(());
            let _turn = ONE_BY_ONE.lock();
            // The folder has to be known before the window is: a program that is already waiting looks only once,
            // at the moment the window signs up. Windows pairs the two by the thread the window belongs to.
            let thread = GetWindowThreadProcessId(hwnd.get(), None) as i32;
            let pending = Ticket(&all, all.RegisterPending(thread, &place, &VARIANT::default(), SWC_BROWSER)?);
            (pending, Ticket(&all, all.Register(&desk, hwnd.0 as i32, SWC_BROWSER)?))
        };
        let end = Instant::now() + READY;
        loop {
            let last = asked.borrow().last;
            let until = last.map_or(end, |l| l + MORE);
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || CLOSING.load(SeqCst) {
                break;
            }
            MsgWaitForMultipleObjectsEx(None, left.as_millis().min(100) as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        let _ = CoDisconnectObject(&desk, None);
    }
    Ok(std::mem::take(&mut asked.borrow_mut().paths))
}

/// The parts of a File Explorer window that nobody needs for this.
macro_rules! not_here {
    ($($name:ident($($arg:ty),*) $(-> $out:ty)?;)*) => {
        $(fn $name(&self, $(_: $arg),*) -> Result<not_here!(@ $($out)?)> {
            Err(E_NOTIMPL.into())
        })*
    };
    (@) => { () };
    (@ $out:ty) => { $out };
}

impl IServiceProvider_Impl for Desk_Impl {
    fn QueryService(&self, _: *const GUID, riid: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
        unsafe { self.to_interface::<IWebBrowserApp>().query(riid, out).ok() }
    }
}

impl IShellView_Impl for Desk_Impl {
    /// The question itself. `one` is the file's place inside the folder.
    fn SelectItem(&self, one: *const ITEMIDLIST, flags: u32) -> Result<()> {
        let mut a = self.asked.borrow_mut();
        a.last = Some(Instant::now());
        if flags & SVSI_DESELECTOTHERS.0 as u32 != 0 {
            a.paths.clear();
        }
        if one.is_null() || flags & SVSI_SELECT.0 as u32 == 0 {
            return Ok(());
        }
        unsafe {
            let full = Pidl(ILCombine(Some(self.folder.0), Some(one)));
            let i: IShellItem = SHCreateItemFromIDList(full.0)?;
            let p = i.GetDisplayName(SIGDN_FILESYSPATH)?;
            a.paths.push(from_wide(p.as_wide()));
            CoTaskMemFree(Some(p.0 as *const _));
        }
        Ok(())
    }
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT {
        S_FALSE
    }
    fn UIActivate(&self, _: u32) -> Result<()> {
        Ok(())
    }
    not_here! {
        EnableModeless(BOOL);
        Refresh();
        CreateViewWindow(Ref<IShellView>, *const FOLDERSETTINGS, Ref<IShellBrowser>, *const RECT) -> HWND;
        DestroyViewWindow();
        GetCurrentInfo() -> FOLDERSETTINGS;
        AddPropertySheetPages(u32, LPFNSVADDPROPSHEETPAGE, LPARAM);
        SaveViewState();
        GetItemObject(&_SVGIO, *const GUID, *mut *mut core::ffi::c_void);
    }
}

impl IOleWindow_Impl for Desk_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(self.hwnd.get())
    }
    not_here! { ContextSensitiveHelp(BOOL); }
}

impl IWebBrowserApp_Impl for Desk_Impl {
    fn HWND(&self) -> Result<SHANDLE_PTR> {
        Ok(SHANDLE_PTR(self.hwnd.0))
    }
    not_here! {
        Quit();
        ClientToWindow(*mut i32, *mut i32);
        PutProperty(&BSTR, &VARIANT);
        GetProperty(&BSTR) -> VARIANT;
        Name() -> BSTR;
        FullName() -> BSTR;
        Path() -> BSTR;
        Visible() -> VARIANT_BOOL;
        SetVisible(VARIANT_BOOL);
        StatusBar() -> VARIANT_BOOL;
        SetStatusBar(VARIANT_BOOL);
        StatusText() -> BSTR;
        SetStatusText(&BSTR);
        ToolBar() -> i32;
        SetToolBar(i32);
        MenuBar() -> VARIANT_BOOL;
        SetMenuBar(VARIANT_BOOL);
        FullScreen() -> VARIANT_BOOL;
        SetFullScreen(VARIANT_BOOL);
    }
}

impl IWebBrowser_Impl for Desk_Impl {
    /// The list of files. Windows asks this for the `IShellView` through `QueryService`.
    fn Document(&self) -> Result<IDispatch> {
        self.to_interface::<IWebBrowserApp>().cast()
    }
    not_here! {
        GoBack();
        GoForward();
        GoHome();
        GoSearch();
        Navigate(&BSTR, *const VARIANT, *const VARIANT, *const VARIANT, *const VARIANT);
        Refresh();
        Refresh2(*const VARIANT);
        Stop();
        Application() -> IDispatch;
        Parent() -> IDispatch;
        Container() -> IDispatch;
        TopLevelContainer() -> VARIANT_BOOL;
        Type() -> BSTR;
        Left() -> i32;
        SetLeft(i32);
        Top() -> i32;
        SetTop(i32);
        Width() -> i32;
        SetWidth(i32);
        Height() -> i32;
        SetHeight(i32);
        LocationName() -> BSTR;
        LocationURL() -> BSTR;
        Busy() -> VARIANT_BOOL;
    }
}

impl IDispatch_Impl for Desk_Impl {
    not_here! {
        GetTypeInfoCount() -> u32;
        GetTypeInfo(u32, u32) -> ITypeInfo;
        GetIDsOfNames(*const GUID, *const PCWSTR, u32, u32, *mut i32);
        Invoke(i32, *const GUID, u32, DISPATCH_FLAGS, *const DISPPARAMS, *mut VARIANT, *mut EXCEPINFO, *mut u32);
    }
}
