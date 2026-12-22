//! Sizes and dates, written the way Windows writes them on this PC.
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::core::PCWSTR;

pub fn size(b: u64) -> String {
    const U: [&str; 6] = ["bytes", "KB", "MB", "GB", "TB", "PB"];
    let (mut v, mut u) = (b as f64, 0);
    while v >= 1000.0 && u < U.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    match u {
        0 if b == 1 => "1 byte".into(),
        0 => format!("{b} bytes"),
        _ if v < 10.0 => format!("{v:.2} {}", U[u]),
        _ if v < 100.0 => format!("{v:.1} {}", U[u]),
        _ => format!("{v:.0} {}", U[u]),
    }
}

pub fn date(filetime: u64) -> String {
    if filetime == 0 {
        return String::new();
    }
    let ft = FILETIME { dwLowDateTime: filetime as u32, dwHighDateTime: (filetime >> 32) as u32 };
    let (mut utc, mut st) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut st).is_err() {
            return String::new();
        }
        let (mut d, mut t) = ([0u16; 64], [0u16; 64]);
        GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&st), PCWSTR::null(), Some(&mut d), PCWSTR::null());
        GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&st), PCWSTR::null(), Some(&mut t));
        format!("{} {}", crate::win::from_wide(&d), crate::win::from_wide(&t))
    }
}

pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn items(n: usize) -> String {
    if n == 1 { "1 item".into() } else { format!("{} items", count(n as u64)) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn readable() {
        assert_eq!(super::size(0), "0 bytes");
        assert_eq!(super::size(1), "1 byte");
        assert_eq!(super::size(1536), "1.50 KB");
        assert_eq!(super::size(5 << 30), "5.00 GB");
        assert_eq!(super::count(1234567), "1,234,567");
        assert!(!super::date(133_000_000_000_000_000).is_empty());
    }
}
