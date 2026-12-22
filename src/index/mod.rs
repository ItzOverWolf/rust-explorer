//! Our own file index: finds any file on any drive by name, instantly.
//!
//! How it stays right: Windows tells us which folders changed, and we re-read those folders from disk
//! instead of trusting the order of the messages. If Windows loses track, the drive is read again.
pub mod drive;
pub mod query;
pub mod scan;
pub mod watch;

use crate::win;
use drive::DriveIndex;
use query::{Found, Query};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Starting,
    /// First full read; searches see nothing on this drive yet.
    Reading,
    /// Usable now, from the saved copy, while the drive is being checked.
    Refreshing,
    Ready,
}

#[derive(Default)]
struct Pending {
    folders: HashSet<String>,
    all: bool,
}

pub struct Drive {
    pub root: String,
    serial: u32,
    index: RwLock<Option<DriveIndex>>,
    state: AtomicU8,
    pub(crate) watching: AtomicBool,
    pub(crate) stop: AtomicBool,
    progress: AtomicU64,
    pending: Mutex<Pending>,
    wake: Condvar,
    /// Bumped on every change, so callers know when to search again.
    version: AtomicU64,
    unsaved: AtomicBool,
}

impl Drive {
    pub(crate) fn mark(&self, folders: Vec<String>) {
        let mut p = self.pending.lock().unwrap();
        p.folders.extend(folders);
        if p.folders.len() > 20_000 {
            p.all = true;
            p.folders.clear();
        }
        self.wake.notify_all();
    }

    pub(crate) fn mark_all(&self) {
        self.pending.lock().unwrap().all = true;
        self.wake.notify_all();
    }

    #[doc(hidden)]
    pub fn stop_for_test(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wake.notify_all();
    }

    pub fn state(&self) -> State {
        match self.state.load(Ordering::Relaxed) {
            0 => State::Starting,
            1 => State::Reading,
            2 => State::Refreshing,
            _ => State::Ready,
        }
    }

    fn set_state(&self, s: State) {
        self.state.store(s as u8, Ordering::Relaxed);
    }

    /// Re-reads one folder (and anything new below it).
    fn refresh_folder(&self, rel: &str) {
        let (id, path) = {
            let g = self.index.read().unwrap();
            let Some(ix) = g.as_ref() else { return };
            // Unknown folder: its nearest known parent will bring it in.
            let (id, _) = ix.resolve(rel);
            (id, ix.path(id))
        };
        let mut todo = vec![(id, path)];
        while let Some((id, path)) = todo.pop() {
            match scan::list(&path) {
                Ok(l) => {
                    if let Some(ix) = self.index.write().unwrap().as_mut()
                        && ix.nodes.get(id as usize).is_some_and(|n| n.flags & drive::DEAD == 0)
                    {
                        todo.extend(ix.reconcile(id, &l));
                    }
                }
                Err(_) if id != 0 && !std::path::Path::new(&path).exists() => {
                    let parent = {
                        let g = self.index.read().unwrap();
                        g.as_ref().map(|ix| (ix.nodes[id as usize].parent, ix))
                            .filter(|(p, _)| *p != drive::NONE)
                            .map(|(p, ix)| (p, ix.path(p)))
                    };
                    todo.extend(parent);
                }
                Err(_) => {}
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Results {
    pub hits: Vec<Hit>,
    pub total: usize,
    pub took: Duration,
}

pub struct Engine {
    drives: RwLock<Vec<Arc<Drive>>>,
    folder: Option<PathBuf>,
    ticket: AtomicU64,
    on_change: Arc<dyn Fn() + Send + Sync>,
}

impl Engine {
    /// `folder` is where saved copies live; `None` keeps everything in memory.
    pub fn new(folder: Option<PathBuf>, on_change: impl Fn() + Send + Sync + 'static) -> Arc<Engine> {
        if let Some(f) = &folder {
            let _ = std::fs::create_dir_all(f);
        }
        Arc::new(Engine { drives: RwLock::new(vec![]), folder, ticket: AtomicU64::new(0), on_change: Arc::new(on_change) })
    }

    /// Starts on every local drive, and drops drives that were unplugged. Safe to call again at any time.
    pub fn sync_drives(&self, list: &[win::DriveInfo]) {
        let local: Vec<_> = list
            .iter()
            .filter(|d| matches!(d.kind, win::DriveKind::Fixed | win::DriveKind::Removable) && d.total > 0)
            .collect();
        self.drives.write().unwrap().retain(|d| {
            let here = local.iter().any(|l| l.root == d.root && l.serial == d.serial);
            if !here {
                d.stop.store(true, Ordering::Relaxed);
                d.wake.notify_all();
            }
            here
        });
        for l in local {
            if !self.drives.read().unwrap().iter().any(|d| d.root == l.root) {
                self.add(&l.root, l.serial, l.kind != win::DriveKind::Removable);
            }
        }
    }

    pub fn add_root(&self, root: &str, serial: u32) -> Arc<Drive> {
        self.add(root, serial, true)
    }

    /// `watch` is off for USB sticks: watching keeps them busy and would block "safely remove".
    fn add(&self, root: &str, serial: u32, watch: bool) -> Arc<Drive> {
        let mut root = root.to_string();
        if !root.ends_with('\\') {
            root.push('\\');
        }
        let d = Arc::new(Drive {
            root,
            serial,
            index: RwLock::new(None),
            state: AtomicU8::new(0),
            watching: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            progress: AtomicU64::new(0),
            pending: Mutex::default(),
            wake: Condvar::new(),
            version: AtomicU64::new(0),
            unsaved: AtomicBool::new(false),
        });
        self.drives.write().unwrap().push(d.clone());
        let (d2, file, tell) = (d.clone(), self.file_for(&d), self.on_change.clone());
        std::thread::Builder::new().name("index".into()).spawn(move || run_drive(d2, watch, file, tell)).unwrap();
        d
    }

    fn file_for(&self, d: &Drive) -> Option<PathBuf> {
        let safe: String = d.root.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        self.folder.as_ref().map(|f| f.join(format!("index-{safe}.bin")))
    }

    /// Goes up whenever anything in the index changes.
    pub fn version(&self) -> u64 {
        self.drives.read().unwrap().iter().map(|d| d.version.load(Ordering::Relaxed)).sum()
    }

    /// (items indexed or read so far, slowest drive's state)
    pub fn status(&self) -> (u64, State) {
        let g = self.drives.read().unwrap();
        let mut n = 0;
        let mut worst = State::Ready;
        for d in g.iter() {
            let s = d.state();
            if (s as u8) < worst as u8 {
                worst = s;
            }
            n += match d.index.read().unwrap().as_ref() {
                Some(ix) => ix.live() as u64,
                None => d.progress.load(Ordering::Relaxed),
            };
        }
        (n, worst)
    }

    pub fn drives(&self) -> Vec<Arc<Drive>> {
        self.drives.read().unwrap().clone()
    }

    /// `scope` limits the search to one folder and everything below it.
    /// Starting a new search makes older ones stop early.
    pub fn search(&self, text: &str, scope: Option<&str>, hidden: bool, keep: usize) -> Results {
        let t0 = Instant::now();
        let me = self.ticket.fetch_add(1, Ordering::Relaxed) + 1;
        let q = Query::parse(text);
        if q.is_empty() {
            return Results::default();
        }
        let drives = self.drives();
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 12);
        let mut total = 0;
        let mut best: Vec<(i32, Hit)> = vec![];
        for d in &drives {
            let g = d.index.read().unwrap();
            let Some(ix) = g.as_ref() else { continue };
            let scope_node = match scope {
                None => None,
                Some(s) => {
                    let s = if s.ends_with('\\') { s.to_string() } else { format!("{s}\\") };
                    if s.len() < ix.root.len() || !drive::same_name(s.get(..ix.root.len()).unwrap_or(""), &ix.root) {
                        continue;
                    }
                    match ix.resolve(&s[ix.root.len()..]) {
                        (n, true) => Some(n),
                        _ => continue,
                    }
                }
            };
            let n = ix.nodes.len();
            let parts = if n < 20_000 { 1 } else { cores };
            let step = n.div_ceil(parts).max(1);
            let (mut found, mut count): (Vec<Found>, usize) = (vec![], 0);
            std::thread::scope(|s| {
                let hs: Vec<_> = (0..parts)
                    .map(|p| {
                        let (q, ticket) = (&q, &self.ticket);
                        let (a, b) = ((p * step).max(1), ((p + 1) * step).min(n));
                        s.spawn(move || q.run(ix, a, b, scope_node, hidden, keep, (ticket, me)))
                    })
                    .collect();
                for h in hs {
                    if let Ok((c, f)) = h.join() {
                        count += c;
                        found.extend(f);
                    }
                }
            });
            total += count;
            query::trim(&mut found, keep);
            best.extend(found.into_iter().map(|f| {
                let fl = ix.nodes[f.node as usize].flags;
                let hit = Hit {
                    name: ix.name(f.node).to_string(),
                    path: ix.path(f.node),
                    is_dir: fl & drive::DIR != 0,
                    hidden: fl & drive::HIDDEN != 0,
                };
                (f.score, hit)
            }));
        }
        best.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())).then_with(|| a.1.path.cmp(&b.1.path)));
        best.truncate(keep);
        Results { hits: best.into_iter().map(|b| b.1).collect(), total, took: t0.elapsed() }
    }

    /// Saves anything not yet on disk. Called when the app closes.
    pub fn save_all(&self) {
        for d in self.drives() {
            if let Some(f) = self.file_for(&d) {
                save_drive(&d, &f);
            }
        }
    }
}

/// Searches a single index on this thread.
pub fn search_one(ix: &DriveIndex, text: &str, hidden: bool, keep: usize) -> Results {
    let ticket = AtomicU64::new(0);
    let (total, mut f) = Query::parse(text).run(ix, 1, ix.nodes.len(), None, hidden, keep, (&ticket, 0));
    f.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| ix.name(a.node).cmp(ix.name(b.node))));
    let hits = f.into_iter().map(|f| {
        let fl = ix.nodes[f.node as usize].flags;
        Hit { name: ix.name(f.node).into(), path: ix.path(f.node), is_dir: fl & drive::DIR != 0, hidden: fl & drive::HIDDEN != 0 }
    });
    Results { hits: hits.collect(), total, took: Duration::ZERO }
}

fn save_drive(d: &Drive, file: &std::path::Path) {
    if d.unsaved.swap(false, Ordering::Relaxed)
        && let Some(ix) = d.index.read().unwrap().as_ref()
        && ix.save(file).is_err()
    {
        d.unsaved.store(true, Ordering::Relaxed);
    }
}

fn run_drive(d: Arc<Drive>, watch: bool, file: Option<PathBuf>, tell: Arc<dyn Fn() + Send + Sync>) {
    let changed = |d: &Drive| {
        d.version.fetch_add(1, Ordering::Relaxed);
        d.unsaved.store(true, Ordering::Relaxed);
        tell();
    };
    // Watch first, then read: nothing that happens in between can be missed.
    d.watching.store(watch && watch::start(d.clone()), Ordering::Relaxed);
    let saved = file.as_ref().and_then(|f| DriveIndex::load(f, &d.root, d.serial).ok());
    let had_saved = saved.is_some();
    if had_saved {
        *d.index.write().unwrap() = saved;
        d.version.fetch_add(1, Ordering::Relaxed);
    }
    d.pending.lock().unwrap().all = true;
    let mut polite = had_saved;
    let mut last_save = Instant::now();
    let mut last_full = Instant::now();
    loop {
        let work = {
            let mut p = d.pending.lock().unwrap();
            while p.folders.is_empty() && !p.all && !d.stop.load(Ordering::Relaxed) {
                let (g, t) = d.wake.wait_timeout(p, Duration::from_secs(60)).unwrap();
                p = g;
                if t.timed_out() {
                    break;
                }
            }
            if !p.all && !p.folders.is_empty() {
                // Let a burst of changes settle so each folder is read once, not a hundred times.
                drop(p);
                std::thread::sleep(Duration::from_millis(120));
                p = d.pending.lock().unwrap();
            }
            std::mem::take(&mut *p)
        };
        if d.stop.load(Ordering::Relaxed) {
            return;
        }
        if work.all {
            d.set_state(if d.index.read().unwrap().is_some() { State::Refreshing } else { State::Reading });
            d.progress.store(0, Ordering::Relaxed);
            tell();
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            let threads = if polite { 4.min(cores) } else { 8.min(cores) };
            let fresh = scan::scan(&d.root, d.serial, threads, polite, &d.progress);
            *d.index.write().unwrap() = Some(fresh);
            polite = true;
            last_full = Instant::now();
            d.set_state(State::Ready);
            changed(&d);
            if let Some(f) = &file {
                save_drive(&d, f);
                last_save = Instant::now();
            }
        } else if !work.folders.is_empty() {
            for f in &work.folders {
                d.refresh_folder(f);
            }
            changed(&d);
        }
        if let Some(f) = &file
            && last_save.elapsed() > Duration::from_secs(600)
        {
            save_drive(&d, f);
            last_save = Instant::now();
        }
        if !d.watching.load(Ordering::Relaxed) && last_full.elapsed() > Duration::from_secs(300) {
            d.mark_all();
        }
    }
}
