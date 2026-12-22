//! Turns what someone types into a match test and a ranking.
use super::drive::{DEAD, DIR, DriveIndex, HIDDEN, NOISY};
use crate::kinds::{self, Kind};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq)]
enum Test {
    /// Name contains this (lower case).
    Has(String),
    /// Whole name fits a pattern with * and ?.
    Glob(String),
}

#[derive(Debug, Clone, Default)]
pub struct Query {
    want: Vec<Test>,
    avoid: Vec<Test>,
    exts: Vec<String>,
    kinds: Vec<Kind>,
    dirs_only: bool,
    files_only: bool,
    /// Folder names that must appear above the item, in this order.
    above: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub node: u32,
    pub score: i32,
}

impl Query {
    pub fn parse(text: &str) -> Query {
        let mut q = Query::default();
        for (tok, quoted) in tokens(text) {
            let low = tok.to_lowercase();
            if quoted {
                q.want.push(Test::Has(low));
                continue;
            }
            if let Some(v) = low.strip_prefix("ext:") {
                q.exts.extend(v.split([';', ',']).map(|e| e.trim_start_matches(['.', '*']).to_string()).filter(|e| !e.is_empty()));
            } else if let Some(v) = low.strip_prefix("type:").or(low.strip_prefix("kind:")) {
                q.kinds.extend(v.split([';', ',']).filter_map(kinds::kind_named));
            } else if let Some(v) = low.strip_prefix("folder:") {
                q.dirs_only = true;
                q.name_part(v);
            } else if let Some(v) = low.strip_prefix("file:") {
                q.files_only = true;
                q.name_part(v);
            } else if let Some(v) = low.strip_prefix('!').filter(|v| !v.is_empty()) {
                q.avoid.push(test_for(v));
            } else {
                q.name_part(&low);
            }
        }
        q
    }

    fn name_part(&mut self, low: &str) {
        let low = low.replace('/', "\\");
        let mut parts: Vec<&str> = low.split('\\').filter(|p| !p.is_empty()).collect();
        if low.contains('\\') {
            let last = if low.ends_with('\\') { None } else { parts.pop() };
            self.above.extend(parts.iter().filter(|p| !p.ends_with(':')).map(|p| p.to_string()));
            if let Some(l) = last {
                self.want.push(test_for(l));
            }
        } else if let Some(p) = parts.first() {
            self.want.push(test_for(p));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.want.is_empty()
            && self.avoid.is_empty()
            && self.exts.is_empty()
            && self.kinds.is_empty()
            && self.above.is_empty()
            && !self.dirs_only
            && !self.files_only
    }

    /// The text that narrows the search most; scanning for it skips nearly everything else.
    fn anchor(&self) -> Option<String> {
        let mut best: Option<String> = None;
        let mut offer = |s: &str| {
            if !s.is_empty() && best.as_ref().is_none_or(|b| s.len() > b.len()) {
                best = Some(s.to_string());
            }
        };
        for t in &self.want {
            match t {
                Test::Has(s) => offer(s),
                Test::Glob(g) => g.split(['*', '?']).for_each(&mut offer),
            }
        }
        if self.exts.len() == 1 {
            offer(&format!(".{}", self.exts[0]));
        }
        best
    }

    fn accepts(&self, idx: &DriveIndex, i: u32, hidden: bool) -> Option<i32> {
        let n = &idx.nodes[i as usize];
        if n.flags & DEAD != 0 || (!hidden && n.flags & HIDDEN != 0) {
            return None;
        }
        let is_dir = n.flags & DIR != 0;
        if (self.dirs_only && !is_dir) || (self.files_only && is_dir) {
            return None;
        }
        let name = idx.name(i);
        if !self.exts.is_empty() {
            let e = kinds::ext_of(name);
            if is_dir || !self.exts.iter().any(|x| super::drive::same_name(x, e)) {
                return None;
            }
        }
        if !self.kinds.is_empty() && !self.kinds.contains(&kinds::kind_of(name, is_dir)) {
            return None;
        }
        let mut score = 0;
        for t in &self.want {
            score += rate(t, name)?;
        }
        if !self.want.is_empty() {
            score /= self.want.len() as i32;
        }
        if self.avoid.iter().any(|t| rate(t, name).is_some()) {
            return None;
        }
        if !self.above.is_empty() {
            let mut left = self.above.len();
            let mut c = n.parent;
            while c != 0 && c != super::drive::NONE && left > 0 {
                if contains_ci(idx.name(c), &self.above[left - 1]) {
                    left -= 1;
                }
                c = idx.nodes[c as usize].parent;
            }
            if left > 0 {
                return None;
            }
        }
        if is_dir {
            score += 40;
        }
        if n.flags & NOISY != 0 {
            score -= 350;
        }
        if n.flags & HIDDEN != 0 {
            score -= 100;
        }
        Some(score - 6 * (n.depth as i32).min(20) - (n.len as i32).min(80) / 2)
    }

    /// Searches nodes `from..to`. Stops early if `ticket` moves on (someone typed another letter).
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &self,
        idx: &DriveIndex,
        from: usize,
        to: usize,
        scope: Option<u32>,
        hidden: bool,
        keep: usize,
        ticket: (&AtomicU64, u64),
    ) -> (usize, Vec<Found>) {
        let mut out: Vec<Found> = vec![];
        let mut total = 0;
        let mut take = |i: usize| {
            let i = i as u32;
            if let Some(score) = self.accepts(idx, i, hidden)
                && scope.is_none_or(|s| is_inside(idx, i, s))
            {
                total += 1;
                out.push(Found { node: i, score });
                if out.len() >= keep.saturating_mul(4).max(1024) {
                    trim(&mut out, keep);
                }
            }
        };
        if from >= to {
            return (0, out);
        }
        let stale = || ticket.0.load(Ordering::Relaxed) != ticket.1;
        match self.anchor().filter(|a| a.is_ascii()) {
            Some(a) => {
                let start = idx.nodes[from].off as usize;
                let end = idx.nodes.get(to).map_or(idx.names.len(), |n| n.off as usize);
                let hay = &idx.names[start..end];
                let mut cur = from;
                let mut skip_to = 0;
                let mut seen = 0u32;
                find_ci(hay, a.as_bytes(), |pos| {
                    if pos < skip_to {
                        return true;
                    }
                    let abs = (start + pos) as u32;
                    // Most hits are close together, so look nearby before jumping.
                    let mut near = 0;
                    while cur + 1 < to && idx.nodes[cur + 1].off <= abs {
                        cur += 1;
                        near += 1;
                        if near == 12 {
                            cur += idx.nodes[cur + 1..to].partition_point(|n| n.off <= abs);
                            break;
                        }
                    }
                    let n = &idx.nodes[cur];
                    skip_to = n.off as usize + n.len as usize + 1 - start;
                    take(cur);
                    seen += 1;
                    seen & 0xfff != 0 || !stale()
                });
            }
            None => {
                for i in from..to {
                    if i & 0x3fff == 0 && stale() {
                        break;
                    }
                    take(i);
                }
            }
        }
        trim(&mut out, keep);
        (total, out)
    }
}

pub fn trim(v: &mut Vec<Found>, keep: usize) {
    if v.len() > keep && keep > 0 {
        v.select_nth_unstable_by(keep - 1, |a, b| b.score.cmp(&a.score));
        v.truncate(keep);
    }
}

fn is_inside(idx: &DriveIndex, i: u32, scope: u32) -> bool {
    let stop = idx.nodes[scope as usize].depth;
    let mut c = idx.nodes[i as usize].parent;
    while c != super::drive::NONE {
        if c == scope {
            return true;
        }
        let n = &idx.nodes[c as usize];
        if n.depth <= stop {
            return false;
        }
        c = n.parent;
    }
    false
}

fn test_for(s: &str) -> Test {
    if s.contains(['*', '?']) { Test::Glob(s.to_string()) } else { Test::Has(s.to_string()) }
}

/// Splits on spaces; "quoted text" stays together.
fn tokens(text: &str) -> Vec<(String, bool)> {
    let (mut out, mut cur, mut inq) = (vec![], String::new(), false);
    for c in text.chars() {
        match c {
            '"' => {
                if inq && !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), true));
                } else if !cur.is_empty() && !cur.ends_with([':', '!']) {
                    out.push((std::mem::take(&mut cur), false));
                }
                inq = !inq;
            }
            c if c.is_whitespace() && !inq => {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), false));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push((cur, inq));
    }
    out
}

fn rate(t: &Test, name: &str) -> Option<i32> {
    match t {
        Test::Glob(g) => glob(g, name).then_some(500),
        Test::Has(s) => {
            let at = find_name(name, s)?;
            let stem = &name[..name.len() - kinds::ext_of(name).len()];
            let stem = stem.strip_suffix('.').unwrap_or(stem);
            Some(if name.len() == s.len() {
                1000
            } else if at == 0 && stem.len() == s.len() {
                950
            } else if at == 0 {
                700
            } else if starts_word(name, at) {
                500
            } else {
                250
            })
        }
    }
}

fn starts_word(name: &str, at: usize) -> bool {
    let Some(prev) = name.get(..at).and_then(|p| p.chars().next_back()) else { return true };
    let Some(here) = name.get(at..).and_then(|p| p.chars().next()) else { return true };
    !prev.is_alphanumeric() || (prev.is_lowercase() && here.is_uppercase()) || (prev.is_numeric() != here.is_numeric())
}

pub fn contains_ci(name: &str, low: &str) -> bool {
    find_name(name, low).is_some()
}

/// Case-insensitive find inside one name. `low` is already lower case.
fn find_name(name: &str, low: &str) -> Option<usize> {
    if low.is_ascii() {
        let (n, l) = (name.as_bytes(), low.as_bytes());
        if l.is_empty() {
            return Some(0);
        }
        (0..=n.len().checked_sub(l.len())?).find(|&i| n[i..i + l.len()].eq_ignore_ascii_case(l))
    } else {
        name.to_lowercase().find(low)
    }
}

/// * matches anything, ? matches one character. `pat` is already lower case.
fn glob(pat: &str, name: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let n: Vec<char> = name.chars().flat_map(|c| c.to_lowercase()).collect();
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < n.len() {
        if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if let Some((si, sj)) = star {
            i = si + 1;
            j = sj + 1;
            star = Some((si, sj + 1));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|&c| c == '*')
}

/// Letters that are rare in file names first: scanning for a rare one skips more.
fn rarity(b: u8) -> u8 {
    const COMMON: &[u8] = b"eatnsiorcld.mpu_-10hgf23b5476y98vwkxjzq";
    match COMMON.iter().position(|&c| c == b) {
        Some(i) => i as u8,
        None => 255,
    }
}

/// Calls `hit` with each position of `low` in `hay`, ignoring case, until it returns false.
fn find_ci(hay: &[u8], low: &[u8], mut hit: impl FnMut(usize) -> bool) {
    let (r, &b) = low.iter().enumerate().max_by_key(|(_, b)| rarity(**b)).unwrap();
    let mut check = |p: usize| -> bool {
        let Some(s) = p.checked_sub(r) else { return true };
        match hay.get(s..s + low.len()) {
            Some(w) if w.eq_ignore_ascii_case(low) => hit(s),
            _ => true,
        }
    };
    let up = b.to_ascii_uppercase();
    if up == b {
        for p in memchr::memchr_iter(b, hay) {
            if !check(p) {
                return;
            }
        }
    } else {
        for p in memchr::memchr2_iter(b, up, hay) {
            if !check(p) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DriveIndex {
        let mut d = DriveIndex::new("C:\\", 1);
        let dev = d.add(0, "Developer", DIR);
        let proj = d.add(dev, "Rust Projects", DIR);
        d.add(proj, "main.rs", 0);
        d.add(proj, "Main_Menu.PNG", 0);
        d.add(proj, "domain.txt", 0);
        let nm = d.add(proj, "node_modules", DIR);
        d.add(nm, "main.js", 0);
        d.add(0, "Übung.docx", 0);
        d.add(0, "کتاب.pdf", 0);
        d.add(dev, "secret main", HIDDEN);
        d
    }

    fn go(d: &DriveIndex, text: &str, scope: Option<u32>, hidden: bool) -> Vec<String> {
        let t = AtomicU64::new(0);
        let (total, mut v) = Query::parse(text).run(d, 1, d.nodes.len(), scope, hidden, 100, (&t, 0));
        v.sort_by_key(|f| -f.score);
        assert_eq!(total, v.len());
        v.iter().map(|f| d.name(f.node).to_string()).collect()
    }

    #[test]
    fn finds_and_ranks() {
        let d = sample();
        assert_eq!(go(&d, "MAIN", None, false), ["main.rs", "Main_Menu.PNG", "main.js", "domain.txt"]);
        assert_eq!(go(&d, "main", None, true).len(), 5);
        assert_eq!(go(&d, "main !rs", None, false).len(), 3);
        assert_eq!(go(&d, "menu main", None, false), ["Main_Menu.PNG"]);
        assert!(go(&d, "nothing-here", None, false).is_empty());
    }

    #[test]
    fn filters() {
        let d = sample();
        assert_eq!(go(&d, "*.png", None, false), ["Main_Menu.PNG"]);
        assert_eq!(go(&d, "ma?n.rs", None, false), ["main.rs"]);
        assert_eq!(go(&d, "ext:rs;js", None, false).len(), 2);
        assert_eq!(go(&d, "ext:png", None, false), ["Main_Menu.PNG"]);
        assert_eq!(go(&d, "type:code main", None, false), ["main.rs", "main.js"]);
        assert_eq!(go(&d, "folder:rust", None, false), ["Rust Projects"]);
        assert_eq!(go(&d, "file:", None, false).len(), 6);
        assert_eq!(go(&d, "developer\\main.js", None, false), ["main.js"]);
        assert_eq!(go(&d, "\"rust projects\"", None, false), ["Rust Projects"]);
        assert!(go(&d, "main\\developer", None, false).is_empty());
    }

    #[test]
    fn other_languages() {
        let d = sample();
        assert_eq!(go(&d, "übung", None, false), ["Übung.docx"]);
        assert_eq!(go(&d, "کتاب", None, false), ["کتاب.pdf"]);
    }

    #[test]
    fn stays_inside_a_folder() {
        let d = sample();
        let (nm, ok) = d.resolve("developer\\rust projects\\NODE_MODULES");
        assert!(ok);
        assert_eq!(go(&d, "main", Some(nm), false), ["main.js"]);
        assert_eq!(go(&d, "main", Some(0), false).len(), 4);
    }

    #[test]
    fn save_and_load() {
        let mut d = sample();
        let l = crate::index::scan::Listing::default();
        let (nm, _) = d.resolve("Developer\\Rust Projects\\node_modules");
        d.reconcile(nm, &l);
        assert_eq!(d.live(), 9);
        let f = std::env::temp_dir().join(format!("rx-save-{}.bin", std::process::id()));
        d.save(&f).unwrap();
        let e = DriveIndex::load(&f, "C:\\", 1).unwrap();
        assert_eq!(e.live(), 9);
        assert_eq!(go(&e, "main", None, true).len(), 4);
        assert_eq!(e.path(e.resolve("developer\\rust projects\\main.rs").0), "C:\\Developer\\Rust Projects\\main.rs");
        assert!(DriveIndex::load(&f, "C:\\", 2).is_err());
        let mut raw = std::fs::read(&f).unwrap();
        let n = raw.len();
        raw[n - 5] ^= 1;
        std::fs::write(&f, &raw).unwrap();
        assert!(DriveIndex::load(&f, "C:\\", 1).is_err(), "a damaged file must be refused");
        std::fs::write(&f, &raw[..n / 2]).unwrap();
        assert!(DriveIndex::load(&f, "C:\\", 1).is_err(), "a cut-off file must be refused");
        std::fs::remove_file(&f).unwrap();
    }
}
