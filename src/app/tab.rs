//! One tab: where it is, what it shows, what is selected.
use crate::dirwatch::DirWatch;
use crate::kinds::{Kind, kind_of};
use crate::settings::SortBy;
use crate::win;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub enum Place {
    Home,
    Folder(String),
    Bin,
    Linux,
}

impl Place {
    /// Understands typed addresses, saved tabs and command-line paths.
    pub fn parse(text: &str) -> Option<Place> {
        let t = text.trim().trim_matches('"');
        match t.to_ascii_lowercase().as_str() {
            "" => return None,
            "home" | "::home" => return Some(Place::Home),
            "recycle bin" | "::bin" => return Some(Place::Bin),
            "linux" | "::linux" => return Some(Place::Linux),
            _ => {}
        }
        let mut p = expand(t).replace('/', "\\");
        if p.len() == 2 && p.ends_with(':') {
            p.push('\\');
        }
        let abs = p.starts_with(r"\\") || (p.as_bytes().get(1) == Some(&b':') && p.as_bytes().get(2) == Some(&b'\\'));
        (abs && Path::new(&p).is_dir()).then(|| Place::Folder(tidy(&p)))
    }

    pub fn save(&self) -> String {
        match self {
            Place::Home => "::home".into(),
            Place::Bin => "::bin".into(),
            Place::Linux => "::linux".into(),
            Place::Folder(p) => p.clone(),
        }
    }

    /// Windows doesn't tell capital letters apart in folder names.
    pub fn same(&self, o: &Place) -> bool {
        match (self, o) {
            (Place::Folder(a), Place::Folder(b)) => a.to_lowercase() == b.to_lowercase(),
            _ => self == o,
        }
    }

    pub fn folder(&self) -> Option<&str> {
        match self {
            Place::Folder(p) => Some(p),
            _ => None,
        }
    }

    pub fn parent(&self) -> Option<Place> {
        match self {
            Place::Home => None,
            Place::Bin | Place::Linux => Some(Place::Home),
            Place::Folder(p) => {
                if let Some(rest) = p.strip_prefix(r"\\") {
                    if rest.split('\\').filter(|s| !s.is_empty()).count() <= 2 {
                        let linux = rest.to_ascii_lowercase().starts_with("wsl");
                        return Some(if linux { Place::Linux } else { Place::Home });
                    }
                }
                match Path::new(p).parent() {
                    Some(q) => Some(Place::Folder(q.to_string_lossy().into_owned())),
                    None => Some(Place::Home),
                }
            }
        }
    }
}

/// Turns %APPDATA% and ~ into real folders.
fn expand(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    if let Some(r) = t.strip_prefix('~')
        && (r.is_empty() || r.starts_with(['\\', '/']))
    {
        out = std::env::var("USERPROFILE").unwrap_or_default();
        rest = r;
    }
    while let Some(a) = rest.find('%') {
        let Some(b) = rest[a + 1..].find('%') else { break };
        let name = &rest[a + 1..a + 1 + b];
        out.push_str(&rest[..a]);
        match std::env::var(name) {
            Ok(v) if !name.is_empty() => out.push_str(&v),
            _ => out.push_str(&rest[a..a + b + 2]),
        }
        rest = &rest[a + b + 2..];
    }
    out + rest
}

pub fn tidy(p: &str) -> String {
    let t = p.trim_end_matches('\\');
    if t.len() == 2 && t.ends_with(':') { format!("{}\\", t.to_ascii_uppercase()) } else { t.to_string() }
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('\\') { format!("{dir}{name}") } else { format!("{dir}\\{name}") }
}

pub fn name_of(p: &str) -> &str {
    let t = p.trim_end_matches('\\');
    t.rsplit('\\').next().unwrap_or(t)
}

pub fn dir_of(p: &str) -> String {
    Path::new(p).parent().map(|q| q.to_string_lossy().into_owned()).unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub hidden: bool,
    pub size: u64,
    pub modified: u64,
    pub created: u64,
    pub kind: Kind,
    /// Search results: the folder it is in. Recycle Bin: the folder it came from.
    pub from: String,
}

pub fn list_folder(path: &str) -> Result<Vec<Entry>, String> {
    let mut v = vec![];
    win::for_each_in_dir(path, |e| {
        let name = String::from_utf16_lossy(e.name);
        let is_dir = e.attrs & win::ATTR_DIR != 0;
        v.push(Entry {
            path: join(path, &name),
            kind: kind_of(&name, is_dir),
            is_dir,
            hidden: e.attrs & win::ATTR_HIDDEN != 0,
            size: if is_dir { 0 } else { e.size },
            modified: e.modified,
            created: e.created,
            from: String::new(),
            name,
        });
    })
    .map_err(|e| match e.code().0 as u32 & 0xffff {
        2 | 3 | 53 | 67 => "This folder isn't here any more.".to_string(),
        5 => "Windows doesn't allow opening this folder without administrator rights.".to_string(),
        21 => "This drive isn't ready.".to_string(),
        _ => e.message(),
    })?;
    Ok(v)
}

/// "file2" comes before "file10", and capital letters don't matter.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |i: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = i.peek().filter(|c| c.is_ascii_digit()) {
                        s.push(*c);
                        i.next();
                    }
                    s.trim_start_matches('0').to_string()
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let o = m.len().cmp(&n.len()).then_with(|| m.cmp(&n));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    // Symbols such as _ and . sort before letters, as in File Explorer.
                    return c.is_alphanumeric().cmp(&d.is_alphanumeric()).then(o);
                }
                x.next();
                y.next();
            }
        }
    }
}

pub fn arrange(list: &[Entry], by: SortBy, down: bool, hidden: bool, only: &[Kind]) -> Vec<u32> {
    let mut v: Vec<u32> = (0..list.len() as u32)
        .filter(|&i| {
            let e = &list[i as usize];
            (hidden || !e.hidden) && (only.is_empty() || only.contains(&e.kind))
        })
        .collect();
    v.sort_by(|&a, &b| {
        let (a, b) = (&list[a as usize], &list[b as usize]);
        let o = match by {
            SortBy::Name => natural(&a.name, &b.name),
            SortBy::Date => a.modified.cmp(&b.modified),
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Type => {
                let e = |x: &Entry| crate::kinds::ext_of(&x.name).to_ascii_lowercase();
                (a.kind as u8).cmp(&(b.kind as u8)).then_with(|| e(a).cmp(&e(b)))
            }
        };
        let o = if down { o.reverse() } else { o };
        // Folders stay on top whichever way things are sorted.
        b.is_dir.cmp(&a.is_dir).then(o).then_with(|| natural(&a.name, &b.name))
    });
    v
}

pub enum Load {
    Busy(Instant),
    Ready,
    Failed(String),
}

pub struct Found {
    pub list: Arc<Vec<Entry>>,
    pub total: usize,
    pub took: Duration,
    pub busy: bool,
    pub version: u64,
}

pub struct Visit {
    pub place: Place,
    pub scroll: f32,
    pub focus: Option<String>,
}

pub struct Tab {
    pub id: u64,
    pub place: Place,
    pub back: Vec<Visit>,
    pub fwd: Vec<Visit>,
    pub list: Arc<Vec<Entry>>,
    pub order: Arc<Vec<u32>>,
    pub load: Load,
    /// Ignores answers that arrive after the person has moved on.
    pub turn: u64,
    pub sel: HashSet<String>,
    pub focus: Option<String>,
    pub anchor: Option<String>,
    pub reveal: Option<String>,
    pub search: String,
    pub found: Option<Found>,
    pub found_sort: Option<(SortBy, bool)>,
    pub search_turn: u64,
    pub search_at: Instant,
    pub only: Vec<Kind>,
    pub watch: Option<DirWatch>,
    pub changed: Option<Instant>,
    pub scroll: f32,
    pub set_scroll: Option<f32>,
    pub typed: (String, Instant),
    pub band: Option<(egui::Pos2, HashSet<String>)>,
}

impl Tab {
    pub fn new(id: u64, place: Place) -> Tab {
        Tab {
            id,
            place,
            back: vec![],
            fwd: vec![],
            list: Arc::default(),
            order: Arc::default(),
            load: Load::Ready,
            turn: 0,
            sel: HashSet::new(),
            focus: None,
            anchor: None,
            reveal: None,
            search: String::new(),
            found: None,
            found_sort: None,
            search_turn: 0,
            search_at: Instant::now(),
            only: vec![],
            watch: None,
            changed: None,
            scroll: 0.0,
            set_scroll: None,
            typed: (String::new(), Instant::now()),
            band: None,
        }
    }

    pub fn searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    pub fn shows(&self, p: &Place) -> bool {
        self.place.same(p) && !self.searching()
    }

    /// What is on screen: the folder, or the search results.
    pub fn shown(&self) -> Arc<Vec<Entry>> {
        match &self.found {
            Some(f) if self.searching() => f.list.clone(),
            _ if self.searching() => Arc::default(),
            _ => self.list.clone(),
        }
    }

    pub fn selected(&self) -> Vec<Entry> {
        let l = self.shown();
        self.order.iter().map(|&i| &l[i as usize]).filter(|e| self.sel.contains(&e.path)).cloned().collect()
    }

    pub fn select_only(&mut self, path: &str) {
        self.sel.clear();
        self.sel.insert(path.to_string());
        self.focus = Some(path.to_string());
        self.anchor = self.focus.clone();
    }

    pub fn index_of(&self, path: &str) -> Option<usize> {
        let l = self.shown();
        self.order.iter().position(|&i| l[i as usize].path == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order() {
        let mut v = vec!["file10.txt", "File2.txt", "file1.txt", "_x", "a", "B", "img 007", "img 7b", "img 10"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["_x", "a", "B", "file1.txt", "File2.txt", "file10.txt", "img 007", "img 7b", "img 10"]);
    }

    #[test]
    fn ups_and_addresses() {
        let f = |s: &str| Place::Folder(s.into());
        assert_eq!(f(r"C:\Users\Me").parent(), Some(f(r"C:\Users")));
        assert_eq!(f(r"C:\Users").parent(), Some(f(r"C:\")));
        assert_eq!(f(r"C:\").parent(), Some(Place::Home));
        assert_eq!(f(r"\\server\share").parent(), Some(Place::Home));
        assert_eq!(f(r"\\server\share\x").parent(), Some(f(r"\\server\share\")));
        assert_eq!(f(r"\\wsl.localhost\Ubuntu").parent(), Some(Place::Linux));
        assert_eq!(Place::parse("c:"), Some(f("C:\\")));
        assert_eq!(Place::parse("\"C:/Windows/\""), Some(f("C:\\Windows")));
        assert!(matches!(Place::parse("%WINDIR%\\System32"), Some(Place::Folder(_))));
        assert_eq!(Place::parse("not a path"), None);
        assert_eq!(Place::parse("C:\\definitely\\not\\here"), None);
    }

    #[test]
    fn sorting_keeps_folders_first() {
        let e = |name: &str, is_dir: bool, size: u64, hidden: bool| Entry {
            name: name.into(), path: name.into(), is_dir, hidden, size, modified: size, created: 0, kind: kind_of(name, is_dir), from: String::new(),
        };
        let l = vec![e("b.rs", false, 5, false), e("z", true, 0, false), e("a.png", false, 9, false), e("secret", false, 1, true)];
        let names = |v: Vec<u32>| v.into_iter().map(|i| l[i as usize].name.as_str()).collect::<Vec<_>>();
        assert_eq!(names(arrange(&l, SortBy::Name, false, false, &[])), ["z", "a.png", "b.rs"]);
        assert_eq!(names(arrange(&l, SortBy::Size, true, true, &[])), ["z", "a.png", "b.rs", "secret"]);
        assert_eq!(names(arrange(&l, SortBy::Name, true, false, &[Kind::Code])), ["b.rs"]);
    }
}
