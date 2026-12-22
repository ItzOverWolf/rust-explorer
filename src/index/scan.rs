//! Reads folders from disk, many at a time.
use super::drive::{DIR, DriveIndex, HIDDEN};
use crate::win;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, mpsc};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_PRIORITY_BELOW_NORMAL,
};

/// The contents of one folder: names packed together, plus flags.
#[derive(Default)]
pub struct Listing {
    names: String,
    items: Vec<(u32, u8, bool)>,
}

impl Listing {
    pub fn iter(&self) -> impl Iterator<Item = (&str, u8, bool)> {
        let mut start = 0;
        self.items.iter().map(move |&(end, flags, walk)| {
            let n = &self.names[start..end as usize];
            start = end as usize;
            (n, flags, walk)
        })
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

pub fn list(dir: &str) -> windows::core::Result<Listing> {
    let mut l = Listing::default();
    win::for_each_in_dir(dir, |e| {
        // Control characters are not legal in names, and a newline would break the packed format.
        if e.name.iter().any(|&c| c < 32) {
            return;
        }
        let start = l.names.len();
        l.names.extend(char::decode_utf16(e.name.iter().copied()).map(|r| r.unwrap_or('\u{FFFD}')));
        let is_dir = e.attrs & win::ATTR_DIR != 0;
        let mut flags = 0;
        if is_dir {
            flags |= DIR;
        }
        if e.attrs & (win::ATTR_HIDDEN | win::ATTR_SYSTEM) != 0 {
            flags |= HIDDEN;
        }
        let name = &l.names[start..];
        let private = is_dir
            && (name.eq_ignore_ascii_case("$recycle.bin") || name.eq_ignore_ascii_case("system volume information"));
        let walk = is_dir && !e.is_link() && !private;
        l.items.push((l.names.len() as u32, flags, walk));
    })?;
    Ok(l)
}

/// Reads a whole drive (or any folder) into a fresh index.
pub fn scan(root: &str, serial: u32, threads: usize, polite: bool, progress: &AtomicU64) -> DriveIndex {
    let mut idx = DriveIndex::new(root, serial);
    let todo = Mutex::new((vec![(0u32, idx.root.clone())], false));
    let wake = Condvar::new();
    let (tx, rx) = mpsc::channel::<(u32, Option<Listing>)>();
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            let (todo, wake, tx) = (&todo, &wake, tx.clone());
            s.spawn(move || {
                if polite {
                    be_polite();
                }
                loop {
                    let (id, path) = {
                        let mut g = todo.lock().unwrap();
                        loop {
                            if let Some(x) = g.0.pop() {
                                break x;
                            }
                            if g.1 {
                                return;
                            }
                            g = wake.wait(g).unwrap();
                        }
                    };
                    if tx.send((id, list(&path).ok())).is_err() {
                        return;
                    }
                }
            });
        }
        drop(tx);
        let mut pending = 1usize;
        let mut found = vec![];
        while pending > 0 {
            let Ok((id, l)) = rx.recv() else { break };
            pending -= 1;
            match l {
                Some(l) => {
                    let base = idx.path(id);
                    for (name, flags, walk) in l.iter() {
                        let c = idx.add(id, name, flags);
                        if walk {
                            let sep = if base.ends_with('\\') { "" } else { "\\" };
                            found.push((c, format!("{base}{sep}{name}")));
                        }
                    }
                    progress.fetch_add(l.len() as u64, Ordering::Relaxed);
                }
                None => idx.unreadable += 1,
            }
            if !found.is_empty() {
                pending += found.len();
                todo.lock().unwrap().0.append(&mut found);
                wake.notify_all();
            }
        }
        todo.lock().unwrap().1 = true;
        wake.notify_all();
    });
    idx
}

/// Lets everything else on the PC go first.
pub fn be_polite() {
    unsafe {
        let t = GetCurrentThread();
        let _ = SetThreadPriority(t, THREAD_MODE_BACKGROUND_BEGIN);
        let _ = SetThreadPriority(t, THREAD_PRIORITY_BELOW_NORMAL);
    }
}
