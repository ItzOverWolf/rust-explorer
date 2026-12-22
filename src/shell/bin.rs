//! The Recycle Bin.
use super::{Hwnd, Pidl, on_shell_thread};
use crate::win::from_wide;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, Interface, PCSTR, Result, s};

#[derive(Clone, Debug, PartialEq)]
pub struct Binned {
    pub name: String,
    /// The folder it was deleted from.
    pub from: String,
    pub deleted: u64,
    /// Where the data sits now, inside $Recycle.Bin.
    pub path: String,
}

const RECYCLE: GUID = GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871);

fn each(mut f: impl FnMut(&IShellItem2, Binned)) -> Result<()> {
    unsafe {
        let top: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let e: IEnumShellItems = top.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)?;
        loop {
            let mut one = [None];
            let mut n = 0;
            if e.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                return Ok(());
            }
            let Some(i) = one[0].take().and_then(|i| i.cast::<IShellItem2>().ok()) else { continue };
            let text = |p: Result<windows::core::PWSTR>| {
                p.map(|p| {
                    let s = from_wide(p.as_wide());
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
                .unwrap_or_default()
            };
            let key = |pid| PROPERTYKEY { fmtid: RECYCLE, pid };
            let when = i.GetFileTime(&key(3)).map_or(0, |t| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64);
            // Here Windows gives the whole original path as the "name"; keep the last part.
            let shown = text(i.GetDisplayName(SIGDN_NORMALDISPLAY));
            let mut name = shown.rsplit('\\').next().unwrap_or_default().to_string();
            let path = text(i.GetDisplayName(SIGDN_FILESYSPATH));
            // If Windows is set to hide extensions, put the real one back.
            let ext = crate::kinds::ext_of(path.rsplit('\\').next().unwrap_or_default());
            if !ext.is_empty() && !name.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) {
                name = format!("{name}.{ext}");
            }
            f(&i, Binned { name, from: text(i.GetString(&key(2))), deleted: when, path });
        }
    }
}

pub fn list() -> Vec<Binned> {
    let mut v = vec![];
    let _ = each(|_, b| v.push(b));
    v
}

/// Puts items back where they came from. `wanted` picks by the path inside the bin.
pub fn restore(wanted: impl Fn(&Binned) -> bool + Send + 'static, owner: Hwnd, done: impl FnOnce(usize) + Send + 'static) {
    on_shell_thread("restore", move || {
        let mut ids: Vec<Pidl> = vec![];
        let _ = each(|i, b| {
            if wanted(&b)
                && let Ok(p) = unsafe { SHGetIDListFromObject(i) }
            {
                ids.push(Pidl(p));
            }
        });
        let n = ids.len();
        if n > 0 {
            let raw: Vec<*const ITEMIDLIST> = ids.iter().map(|p| p.0 as *const _).collect();
            let r = unsafe {
                SHCreateShellItemArrayFromIDLists(&raw).and_then(|a| {
                    let m: IContextMenu = a.BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject)?;
                    let menu = windows::Win32::UI::WindowsAndMessaging::CreatePopupMenu()?;
                    let _ = m.QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL);
                    let c = CMINVOKECOMMANDINFO {
                        cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                        fMask: SEE_MASK_NOASYNC,
                        hwnd: owner.get(),
                        lpVerb: PCSTR(s!("undelete").0),
                        nShow: SW_SHOWNORMAL.0,
                        ..Default::default()
                    };
                    let r = m.InvokeCommand(&c);
                    let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(menu);
                    r
                })
            };
            done(if r.is_ok() { n } else { 0 });
        } else {
            done(0);
        }
    });
}

/// Windows asks "are you sure?" before anything is erased.
pub fn empty(owner: Hwnd, done: impl FnOnce() + Send + 'static) {
    on_shell_thread("empty-bin", move || {
        unsafe {
            let _ = SHEmptyRecycleBinW(Some(owner.get()), None, 0);
        }
        done();
    });
}
