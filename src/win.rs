//! Small, safe wrappers around the Windows calls used everywhere.
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, FILETIME, GetLastError};
use windows::Win32::Storage::FileSystem::{
    FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW,
    FindNextFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    WIN32_FIND_DATAW,
};
use windows::core::{Error, PCWSTR, Result};

pub const ATTR_HIDDEN: u32 = 0x2;
pub const ATTR_SYSTEM: u32 = 0x4;
pub const ATTR_DIR: u32 = 0x10;
pub const ATTR_REPARSE: u32 = 0x400;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_wide(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

/// Adds the prefix that lets Windows open paths longer than 260 characters.
pub fn long_path(p: &str) -> String {
    if p.starts_with(r"\\?\") || p.starts_with(r"\\.\") {
        p.to_string()
    } else if let Some(rest) = p.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{rest}")
    } else {
        format!(r"\\?\{}", p.replace('/', "\\"))
    }
}

pub struct FindItem<'a> {
    pub name: &'a [u16],
    pub attrs: u32,
    pub reparse_tag: u32,
    pub size: u64,
    pub modified: u64,
    pub created: u64,
}

impl FindItem<'_> {
    /// Junctions and symbolic links: shown, but never walked into (they can loop).
    pub fn is_link(&self) -> bool {
        self.attrs & ATTR_REPARSE != 0 && self.reparse_tag & 0x2000_0000 != 0
    }
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// Lists one folder. Everything Explorer shows comes back in this single pass.
pub fn for_each_in_dir(dir: &str, mut f: impl FnMut(FindItem)) -> Result<()> {
    let mut pat = long_path(dir);
    if !pat.ends_with('\\') {
        pat.push('\\');
    }
    pat.push('*');
    let pat = wide(&pat);
    let mut d = WIN32_FIND_DATAW::default();
    unsafe {
        let h = match FindFirstFileExW(
            PCWSTR(pat.as_ptr()),
            FindExInfoBasic,
            &mut d as *mut _ as *mut _,
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        ) {
            Ok(h) => h,
            // An empty drive root has no "." entry, so it reports "not found".
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(()),
            Err(e) => return Err(e),
        };
        loop {
            let n = d.cFileName.iter().position(|&c| c == 0).unwrap_or(d.cFileName.len());
            let name = &d.cFileName[..n];
            if name != [46u16] && name != [46u16, 46] {
                f(FindItem {
                    name,
                    attrs: d.dwFileAttributes,
                    reparse_tag: d.dwReserved0,
                    size: (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64,
                    modified: ft(d.ftLastWriteTime),
                    created: ft(d.ftCreationTime),
                });
            }
            if FindNextFileW(h, &mut d).is_err() {
                let e = GetLastError();
                let _ = FindClose(h);
                return if e == ERROR_NO_MORE_FILES { Ok(()) } else { Err(Error::from_hresult(e.to_hresult())) };
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DriveInfo {
    /// Like `C:\`
    pub root: String,
    pub label: String,
    pub file_system: String,
    pub serial: u32,
    pub total: u64,
    pub free: u64,
    pub kind: DriveKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
    Cd,
}

/// Every drive that is ready to use, each exactly once.
pub fn drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| drive_info(&format!("{}:\\", (b'A' + i) as char)))
        .collect()
}

pub fn drive_info(root: &str) -> Option<DriveInfo> {
    let w = wide(root);
    let p = PCWSTR(w.as_ptr());
    unsafe {
        let kind = match GetDriveTypeW(p) {
            2 => DriveKind::Removable,
            3 | 6 => DriveKind::Fixed,
            4 => DriveKind::Network,
            5 => DriveKind::Cd,
            _ => return None,
        };
        let (mut label, mut fs) = ([0u16; 261], [0u16; 64]);
        let mut serial = 0;
        GetVolumeInformationW(p, Some(&mut label), Some(&mut serial), None, None, Some(&mut fs)).ok()?;
        let (mut free, mut total) = (0, 0);
        let _ = GetDiskFreeSpaceExW(p, Some(&mut free), Some(&mut total), None);
        Some(DriveInfo {
            root: root.to_string(),
            label: from_wide(&label),
            file_system: from_wide(&fs),
            serial,
            total,
            free,
            kind,
        })
    }
}
