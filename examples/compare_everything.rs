//! Developer check: runs the same searches through our index and through Everything (which must be open),
//! then looks at the disk to see who was right about each difference. Prints counts, not file names.
use rust_explorer::index::{Engine, State};
use rust_explorer::win;
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

static GOT: Mutex<Option<Vec<String>>> = Mutex::new(None);

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_COPYDATA {
            let c = &*(lp.0 as *const COPYDATASTRUCT);
            let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
            let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            let s = |mut o: usize| {
                let mut v = vec![];
                while b[o] != 0 || b[o + 1] != 0 {
                    v.push(u16::from_le_bytes([b[o], b[o + 1]]));
                    o += 2;
                }
                String::from_utf16_lossy(&v)
            };
            let out = (0..u(20)).map(|k| 28 + k * 12).map(|i| {
                let (name, dir) = (s(u(i + 4)), s(u(i + 8)));
                if dir.is_empty() { format!("{name}\\") } else if dir.ends_with('\\') { dir + &name } else { format!("{dir}\\{name}") }
            });
            *GOT.lock().unwrap() = Some(out.collect());
            return LRESULT(1);
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

fn main() {
    let e = Engine::new(None, || {});
    let t = Instant::now();
    e.sync_drives(&win::drives());
    unsafe {
        let mut ev = HWND::default();
        while t.elapsed() < Duration::from_secs(70) {
            ev = FindWindowW(w!("EVERYTHING_TASKBAR_NOTIFICATION"), None).unwrap_or_default();
            if !ev.is_invalid() && SendMessageW(ev, WM_USER, Some(WPARAM(401)), None).0 != 0 && e.status().1 == State::Ready {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("ours: {:?}; both ready after {:.1?}", e.status(), t.elapsed());
        if ev.is_invalid() {
            return println!("Everything is not running");
        }
        let hi = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("rx_compare"), ..Default::default() };
        RegisterClassW(&wc);
        let me = CreateWindowExW(Default::default(), w!("rx_compare"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi.into()), None).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        for q in ["png", ".rs", "minecraft", ".mp4", "config", "ab", "rust", "readme", ".lnk", "video"] {
            *GOT.lock().unwrap() = None;
            let mut m: Vec<u8> = vec![];
            for d in [me.0 as usize as u32, 77, 0, 0, u32::MAX] {
                m.extend(d.to_le_bytes());
            }
            win::wide(q).iter().for_each(|c| m.extend(c.to_le_bytes()));
            let cds = COPYDATASTRUCT { dwData: 2, cbData: m.len() as u32, lpData: m.as_mut_ptr() as _ };
            SendMessageW(ev, WM_COPYDATA, Some(WPARAM(me.0 as usize)), Some(LPARAM(&cds as *const _ as isize)));
            let t = Instant::now();
            while GOT.lock().unwrap().is_none() && t.elapsed() < Duration::from_secs(10) {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
            let theirs: HashSet<String> = GOT.lock().unwrap().take().unwrap_or_default().into_iter().map(|s| s.to_lowercase()).collect();
            let r = e.search(q, None, true, usize::MAX / 8);
            let ours: HashSet<String> = r.hits.iter().map(|h| h.path.to_lowercase()).collect();
            let mut why: BTreeMap<String, usize> = BTreeMap::new();
            let place = |p: &str| p.split('\\').take(3).collect::<Vec<_>>().join("\\");
            for p in theirs.difference(&ours) {
                let there = std::fs::symlink_metadata(win::long_path(p));
                let k = match there {
                    Ok(_) => format!("WE MISSED (exists)      {}", place(p)),
                    Err(e) if e.raw_os_error() == Some(5) => format!("we can't read it (access denied)  {}", place(p)),
                    Err(_) => format!("Everything is out of date  {}", place(p)),
                };
                *why.entry(k).or_default() += 1;
            }
            for p in ours.difference(&theirs) {
                let k = match std::fs::symlink_metadata(win::long_path(p)) {
                    Ok(_) => format!("Everything missed (exists) {}", place(p)),
                    Err(e) if e.raw_os_error() == Some(5) => format!("listed but locked  {}", place(p)),
                    Err(_) => format!("WE ARE OUT OF DATE      {}", place(p)),
                };
                *why.entry(k).or_default() += 1;
            }
            println!("{q:<10} ours {:>7}  everything {:>7}  same {:>7}  ({:.1?})", ours.len(), theirs.len(), ours.intersection(&theirs).count(), r.took);
            let mut why: Vec<_> = why.into_iter().collect();
            why.sort_by_key(|w| std::cmp::Reverse(w.1));
            for (k, n) in why.iter().take(7) {
                println!("      {n:>6}  {k}");
            }
        }
    }
}
