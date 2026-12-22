//! Copy, move, rename, delete and create, done by Windows itself.
use super::{Hwnd, item, on_shell_thread};
use crate::win::wide;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::UI::Shell::*;
use windows::core::{PCWSTR, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Copy { from: Vec<String>, to: String },
    Move { from: Vec<String>, to: String },
    /// Several renames at once; also used to undo moves (full target paths).
    Relocate(Vec<(String, String)>),
    Rename { path: String, name: String },
    /// Always to the Recycle Bin. Windows warns first if a place has none.
    Delete(Vec<String>),
    NewFolder { dir: String, name: String },
    NewFile { dir: String, name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Done,
    Cancelled,
    Failed(String),
}

pub fn run(op: Op, owner: Hwnd, done: impl FnOnce(Op, Outcome) + Send + 'static) {
    on_shell_thread("file-op", move || {
        let r = match run_now(&op, owner) {
            Ok(false) => Outcome::Done,
            Ok(true) => Outcome::Cancelled,
            // The person said no, or already saw Windows' own message about it.
            Err(e) if matches!(e.code().0 as u32, 0x8027_0000 | 0x8007_04c7) => Outcome::Cancelled,
            Err(e) => Outcome::Failed(e.message()),
        };
        done(op, r);
    });
}

/// Returns whether anything was skipped or cancelled.
pub fn run_now(op: &Op, owner: Hwnd) -> Result<bool> {
    unsafe {
        let f: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        if owner.0 != 0 {
            f.SetOwnerWindow(owner.get())?;
        }
        let mut flags = FOF_ALLOWUNDO | FOF_NOCONFIRMMKDIR | FOFX_SHOWELEVATIONPROMPT | FOFX_ADDUNDORECORD;
        match op {
            Op::Copy { from, to } => {
                let same = from.iter().any(|p| parent(p).eq_ignore_ascii_case(to.trim_end_matches('\\')));
                if same {
                    flags |= FOF_RENAMEONCOLLISION;
                }
                f.SetOperationFlags(flags)?;
                let dest = item(to)?;
                for p in from {
                    f.CopyItem(&item(p)?, &dest, PCWSTR::null(), None)?;
                }
            }
            Op::Move { from, to } => {
                f.SetOperationFlags(flags)?;
                let dest = item(to)?;
                for p in from {
                    if !parent(p).eq_ignore_ascii_case(to.trim_end_matches('\\')) {
                        f.MoveItem(&item(p)?, &dest, PCWSTR::null(), None)?;
                    }
                }
            }
            Op::Relocate(list) => {
                f.SetOperationFlags(flags)?;
                for (from, to) in list {
                    let t = Path::new(to);
                    let name = wide(&t.file_name().unwrap_or_default().to_string_lossy());
                    f.MoveItem(&item(from)?, &item(&t.parent().unwrap_or(t).to_string_lossy())?, PCWSTR(name.as_ptr()), None)?;
                }
            }
            Op::Rename { path, name } => {
                f.SetOperationFlags(flags)?;
                let n = wide(name);
                f.RenameItem(&item(path)?, PCWSTR(n.as_ptr()), None)?;
            }
            Op::Delete(list) => {
                f.SetOperationFlags(flags | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING | FOF_NOCONFIRMATION)?;
                for p in list {
                    f.DeleteItem(&item(p)?, None)?;
                }
            }
            Op::NewFolder { dir, name } | Op::NewFile { dir, name } => {
                f.SetOperationFlags(flags)?;
                let n = wide(name);
                let attrs = if matches!(op, Op::NewFolder { .. }) { 0x10 } else { 0x80 };
                f.NewItem(&item(dir)?, attrs, PCWSTR(n.as_ptr()), PCWSTR::null(), None)?;
            }
        }
        f.PerformOperations()?;
        Ok(f.GetAnyOperationsAborted()?.as_bool())
    }
}

fn parent(p: &str) -> String {
    Path::new(p).parent().map(|p| p.to_string_lossy().trim_end_matches('\\').to_string()).unwrap_or_default()
}

/// "New folder", then "New folder (2)", and so on.
pub fn free_name(dir: &str, base: &str, ext: &str) -> String {
    let dot = if ext.is_empty() { String::new() } else { format!(".{ext}") };
    let first = format!("{base}{dot}");
    if !PathBuf::from(dir).join(&first).exists() {
        return first;
    }
    (2..).map(|i| format!("{base} ({i}){dot}")).find(|n| !PathBuf::from(dir).join(n).exists()).unwrap()
}

/// Explains what is wrong with a file name, if anything.
pub fn name_problem(name: &str) -> Option<&'static str> {
    let t = name.trim();
    if t.is_empty() {
        return Some("The name can't be empty.");
    }
    if name.chars().any(|c| c < ' ' || "\\/:*?\"<>|".contains(c)) {
        return Some("A name can't contain any of these: \\ / : * ? \" < > |");
    }
    if t.ends_with('.') {
        return Some("A name can't end with a dot.");
    }
    let stem = t.split('.').next().unwrap_or("").to_ascii_uppercase();
    let numbered = |p: &str| stem.len() == 4 && stem.starts_with(p) && stem.as_bytes()[3].is_ascii_digit();
    if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT") {
        return Some("Windows keeps this name for itself.");
    }
    None
}
