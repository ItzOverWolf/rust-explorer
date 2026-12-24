//! Makes Windows open folders here instead of in File Explorer, and puts everything back afterwards.
//!
//! Only settings of the current user are touched. Windows' own entries stay as they are underneath,
//! so taking ours away again is enough to get File Explorer back.
use crate::win::wide;
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::core::{PCWSTR, Result};

/// Tests use a place of their own, so they never change what really opens folders.
#[cfg(any(test, feature = "drive"))]
const ROOT: &str = r"Software\RustExplorerTest";
#[cfg(not(any(test, feature = "drive")))]
const ROOT: &str = "Software";

/// The File Explorer button and Win+E.
const EXPLORER_BUTTON: &str = "CLSID\\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";

struct Entry {
    key: String,
    name: &'static str,
    value: String,
}

/// Everything that is set while folders open in the program `exe`.
fn entries(exe: &str) -> Vec<Entry> {
    let mut v = vec![];
    let mut add = |key: String, name, value: &str| v.push(Entry { key: format!("{ROOT}\\Classes\\{key}"), name, value: value.into() });
    for kind in ["Directory", "Drive"] {
        for verb in ["open", "explore"] {
            let k = format!("{kind}\\shell\\{verb}");
            add(format!("{k}\\command"), "", &format!("\"{exe}\" \"%1\""));
            // Empty, because Windows' own entry has one here that would win over the command.
            add(format!("{k}\\command"), "DelegateExecute", "");
            add(k, if verb == "open" { "MultiSelectModel" } else { "ProgrammaticAccessOnly" }, if verb == "open" { "Document" } else { "" });
        }
        add(format!("{kind}\\shell"), "", "open");
    }
    for verb in ["open", "opennewwindow"] {
        let k = format!("{EXPLORER_BUTTON}\\shell\\{verb}\\command");
        add(k.clone(), "", &format!("\"{exe}\""));
        add(k, "DelegateExecute", "");
    }
    v
}

/// Remembers which program was put in, and what was there before.
fn note() -> String {
    format!("{ROOT}\\RustExplorer\\OpensFolders")
}

type Raw = (REG_VALUE_TYPE, Vec<u8>);

fn get(key: &str, name: &str) -> Option<Raw> {
    let (k, n) = (wide(key), wide(name));
    let mut kind = REG_NONE;
    let mut data = vec![0u8; 8192];
    let mut size = data.len() as u32;
    let flags = RRF_RT_ANY | RRF_NOEXPAND;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), flags, Some(&mut kind), Some(data.as_mut_ptr() as *mut _), Some(&mut size)) };
    data.truncate(size as usize);
    r.is_ok().then_some((kind, data))
}

fn set(key: &str, name: &str, (kind, data): &Raw) -> Result<()> {
    let (k, n) = (wide(key), wide(name));
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), kind.0, Some(data.as_ptr() as *const _), data.len() as u32).ok() }
}

fn text(s: &str) -> Raw {
    (REG_SZ, wide(s).into_iter().flat_map(u16::to_le_bytes).collect())
}

fn read_text(r: &Raw) -> String {
    let w: Vec<u16> = r.1.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    crate::win::from_wide(&w)
}

/// Removes a key, and the ones above it, as long as they are completely empty.
fn prune(key: &str) {
    let mut key = key;
    while key.len() > ROOT.len() + "\\Classes".len() {
        let k = wide(key);
        let (mut keys, mut values) = (0, 0);
        unsafe {
            let mut h = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), None, KEY_READ, &mut h) == WIN32_ERROR(0) {
                let r = RegQueryInfoKeyW(h, None, None, None, Some(&mut keys), None, None, Some(&mut values), None, None, None, None);
                let _ = RegCloseKey(h);
                if r.is_err() || keys + values > 0 || RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr())).is_err() {
                    return;
                }
            }
        }
        let Some(i) = key.rfind('\\') else { return };
        key = &key[..i];
    }
}

fn this_program() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Whether folders open in this program.
pub fn is_on() -> bool {
    is_on_for(&this_program())
}

pub fn on() -> Result<()> {
    let r = on_for(&this_program());
    if r.is_err() {
        // Half a switch would be worse than none.
        off_quietly();
    }
    tell_windows();
    r
}

pub fn off() {
    off_quietly();
    tell_windows();
}

fn tell_windows() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn is_on_for(exe: &str) -> bool {
    entries(exe).iter().filter(|e| e.key.ends_with("\\command")).all(|e| get(&e.key, e.name) == Some(text(&e.value)))
}

fn on_for(exe: &str) -> Result<()> {
    off_quietly();
    set(&note(), "", &text(exe))?;
    for e in entries(exe) {
        if let Some(before) = get(&e.key, e.name) {
            set(&note(), &format!("{}|{}", e.key, e.name), &before)?;
        }
        set(&e.key, e.name, &text(&e.value))?;
    }
    Ok(())
}

fn off_quietly() {
    let Some(exe) = get(&note(), "") else { return };
    for e in entries(&read_text(&exe)) {
        // If another program changed this after us, it is no longer ours to touch.
        if get(&e.key, e.name) == Some(text(&e.value)) {
            match get(&note(), &format!("{}|{}", e.key, e.name)) {
                Some(before) => {
                    let _ = set(&e.key, e.name, &before);
                }
                None => {
                    let (k, n) = (wide(&e.key), wide(e.name));
                    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())) };
                }
            }
        }
        prune(&e.key);
    }
    let k = wide(&note());
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr())) };
    let above = wide(&format!("{ROOT}\\RustExplorer"));
    let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(above.as_ptr())) };
}

/// Places that only File Explorer can show, such as a phone.
pub fn only_file_explorer(path: &str) -> bool {
    path.starts_with("::{")
}

/// Opens File Explorer itself, whatever is set here.
pub fn file_explorer(path: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wipe() {
        let k = wide(ROOT);
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr())) };
    }

    /// One test, because all of it uses the same place in the registry.
    #[test]
    fn switching_on_and_off_leaves_no_trace() {
        wipe();
        let dir = |k: &str| format!("{ROOT}\\Classes\\Directory\\shell{k}");
        let (a, b) = (r"C:\Some Where\Rust Explorer.exe", r"D:\Other\Rust Explorer.exe");
        // Other programs' menu entries, and another file manager that was here first.
        set(&dir(r"\Wiz\command"), "", &text("wiz.exe")).unwrap();
        let theirs = (REG_EXPAND_SZ, text(r#""%LOCALAPPDATA%\files.exe" "%1""#).1);
        set(&dir(r"\open\command"), "", &theirs).unwrap();
        set(&dir(""), "", &text("openinfiles")).unwrap();

        assert!(!is_on_for(a));
        on_for(a).unwrap();
        assert!(is_on_for(a) && !is_on_for(b));
        assert_eq!(read_text(&get(&dir(r"\open\command"), "").unwrap()), format!("\"{a}\" \"%1\""));
        assert_eq!(read_text(&get(&dir(""), "").unwrap()), "open");

        // Twice, and from another copy: what came first must not be forgotten.
        on_for(a).unwrap();
        on_for(b).unwrap();
        assert!(is_on_for(b) && !is_on_for(a));
        off_quietly();
        assert_eq!(get(&dir(r"\open\command"), ""), Some(theirs));
        assert_eq!(get(&dir(r"\open\command"), "DelegateExecute"), None);
        assert_eq!(get(&dir(""), ""), Some(text("openinfiles")));
        assert_eq!(get(&dir(r"\Wiz\command"), ""), Some(text("wiz.exe")));
        for gone in [r"Classes\Drive", r"Classes\CLSID", r"Classes\Directory\shell\explore", "RustExplorer"] {
            let k = wide(&format!("{ROOT}\\{gone}"));
            let mut h = HKEY::default();
            assert!(unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), None, KEY_READ, &mut h) }.is_err(), "{gone} is still there");
        }

        // Another program takes over after us: switching ours off leaves that alone.
        on_for(a).unwrap();
        set(&dir(r"\open\command"), "", &text("newer.exe")).unwrap();
        off_quietly();
        assert_eq!(get(&dir(r"\open\command"), ""), Some(text("newer.exe")));
        off_quietly();
        assert_eq!(get(&dir(r"\open\command"), ""), Some(text("newer.exe")), "off twice changes nothing");
        wipe();
    }
}
