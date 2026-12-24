//! Everything we ask Windows to do for us: opening, copying, deleting, menus, thumbnails.
//! Using Windows' own versions means the usual progress windows, "replace or skip?" questions and Undo.
pub mod bin;
pub mod clip;
pub mod drag;
pub mod image;
pub mod menu;
pub mod ops;
pub mod reveal;
pub mod share;

use crate::win::{from_wide, wide};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, PCWSTR, Result};

/// A window handle that can be passed between threads.
#[derive(Clone, Copy, Default, Debug)]
pub struct Hwnd(pub isize);
impl Hwnd {
    pub fn get(self) -> HWND {
        HWND(self.0 as *mut _)
    }
}

/// Runs shell work on its own thread, so a slow program can never freeze the window.
pub fn on_shell_thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(move || unsafe {
        let ok = OleInitialize(None).is_ok();
        f();
        if ok {
            OleUninitialize();
        }
    });
}

pub(crate) struct Pidl(pub *mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) }
    }
}

pub(crate) fn pidl(path: &str) -> Result<Pidl> {
    let w = wide(&path.replace('/', "\\"));
    let mut p = std::ptr::null_mut();
    unsafe { SHParseDisplayName(PCWSTR(w.as_ptr()), None, &mut p, 0, None)? };
    Ok(Pidl(p))
}

pub(crate) fn item(path: &str) -> Result<IShellItem> {
    let w = wide(&path.replace('/', "\\"));
    unsafe { SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None) }
}

pub(crate) fn item_array(paths: &[String]) -> Result<IShellItemArray> {
    let p: Vec<Pidl> = paths.iter().filter_map(|p| pidl(p).ok()).collect();
    let raw: Vec<*const ITEMIDLIST> = p.iter().map(|p| p.0 as *const _).collect();
    unsafe { SHCreateShellItemArrayFromIDLists(&raw) }
}

/// Opens a file with its usual program (or runs it). `verb` is "" for the default, or "runas", "edit", "print".
pub fn open(path: &str, verb: &str, args: &str, owner: Hwnd, failed: impl FnOnce(String) + Send + 'static) {
    let (path, verb, args) = (path.to_string(), verb.to_string(), args.to_string());
    on_shell_thread("open", move || unsafe {
        let dir = std::path::Path::new(&path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let (p, v, d, a) = (wide(&path), wide(&verb), wide(&dir), wide(&args));
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_INVOKEIDLIST,
            hwnd: owner.get(),
            lpVerb: if verb.is_empty() { PCWSTR::null() } else { PCWSTR(v.as_ptr()) },
            lpFile: PCWSTR(p.as_ptr()),
            lpParameters: if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) },
            lpDirectory: PCWSTR(d.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut i) {
            // 1223: the person pressed Cancel, which is not an error.
            if e.code().0 as u32 & 0xffff != 1223 {
                failed(e.message());
            }
        }
    });
}

pub fn open_with(path: &str, owner: Hwnd) {
    let path = path.to_string();
    on_shell_thread("open-with", move || unsafe {
        let p = wide(&path);
        let i = OPENASINFO { pcszFile: PCWSTR(p.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC };
        let _ = SHOpenWithDialog(Some(owner.get()), &i);
    });
}

/// Opens a terminal in a folder: Windows Terminal if it is there, otherwise PowerShell.
pub fn terminal(dir: &str) {
    use std::os::windows::process::CommandExt;
    const NEW_CONSOLE: u32 = 0x10;
    if std::process::Command::new("wt.exe").arg("-d").arg(dir).spawn().is_err() {
        let _ = std::process::Command::new("powershell.exe").current_dir(dir).creation_flags(NEW_CONSOLE).spawn();
    }
}

pub fn known_folder(id: &GUID) -> Option<String> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Some(s)
    }
}

pub struct Places {
    pub home: String,
    pub desktop: String,
    pub downloads: String,
    pub documents: String,
    pub pictures: String,
    pub videos: String,
    pub music: String,
}

impl Places {
    pub fn load() -> Places {
        let home = known_folder(&FOLDERID_Profile).unwrap_or_else(|| "C:\\".into());
        let get = |id: &GUID, name: &str| known_folder(id).unwrap_or_else(|| format!("{home}\\{name}"));
        Places {
            desktop: get(&FOLDERID_Desktop, "Desktop"),
            downloads: get(&FOLDERID_Downloads, "Downloads"),
            documents: get(&FOLDERID_Documents, "Documents"),
            pictures: get(&FOLDERID_Pictures, "Pictures"),
            videos: get(&FOLDERID_Videos, "Videos"),
            music: get(&FOLDERID_Music, "Music"),
            home,
        }
    }
}

/// The names of installed Linux systems (WSL), read from the registry so nothing has to start up.
pub fn linux_distros() -> Vec<String> {
    use windows::Win32::System::Registry::*;
    use windows::core::w;
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        let base = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Lxss");
        if RegOpenKeyExW(HKEY_CURRENT_USER, base, None, KEY_READ, &mut k).is_err() {
            return out;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut n = name.len() as u32;
            if RegEnumKeyExW(k, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let (mut v, mut size) = ([0u16; 256], 512u32);
            let got = RegGetValueW(k, PCWSTR(name.as_ptr()), w!("DistributionName"), RRF_RT_REG_SZ, None, Some(v.as_mut_ptr() as *mut _), Some(&mut size));
            if got.is_ok() {
                out.push(from_wide(&v));
            }
        }
        let _ = RegCloseKey(k);
    }
    out.retain(|d| !d.starts_with("docker-desktop"));
    out.sort();
    out
}

/// Where a shortcut points, if it is a shortcut to a folder.
pub fn folder_shortcut(path: &str) -> Option<String> {
    use windows::Win32::System::Com::{IPersistFile, STGM_READ};
    use windows::core::Interface;
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return None;
    }
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL).ok()?;
        let w = wide(path);
        l.cast::<IPersistFile>().ok()?.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(from_wide(&b)).filter(|t| !t.is_empty() && std::path::Path::new(t).is_dir())
    }
}

/// Asks for a picture file with the normal Windows dialog. Call from a shell thread.
pub fn pick_image(owner: Hwnd) -> Option<String> {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::core::w;
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Pictures"), pszSpec: w!("*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif") }]).ok()?;
        d.SetTitle(w!("Choose a background picture")).ok()?;
        d.Show(Some(owner.get())).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0 as *const _));
        Some(s)
    }
}
