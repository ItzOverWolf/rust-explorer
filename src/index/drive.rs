//! The in-memory index of one drive: every name, packed into flat arrays.
use super::scan::Listing;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::Path;

pub const DIR: u8 = 1;
pub const HIDDEN: u8 = 2;
/// Inside a folder people rarely mean (Windows, AppData, node_modules...). Ranked lower, never dropped.
pub const NOISY: u8 = 4;
pub const DEAD: u8 = 8;
pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
pub struct Node {
    pub parent: u32,
    pub off: u32,
    pub first_child: u32,
    pub next: u32,
    pub len: u16,
    pub flags: u8,
    pub depth: u8,
}

pub struct DriveIndex {
    /// Like `C:\`, always with the trailing slash.
    pub root: String,
    pub serial: u32,
    pub nodes: Vec<Node>,
    /// Names in node order, each followed by a newline (which no file name can contain).
    pub names: Vec<u8>,
    pub dead: u32,
    pub unreadable: u32,
}

const MAGIC: &[u8; 8] = b"RXINDEX2";

impl DriveIndex {
    pub fn new(root: &str, serial: u32) -> Self {
        let mut root = root.to_string();
        if !root.ends_with('\\') {
            root.push('\\');
        }
        let top = Node { parent: NONE, off: 0, first_child: NONE, next: NONE, len: 0, flags: DIR, depth: 0 };
        DriveIndex { root, serial, nodes: vec![top], names: vec![b'\n'], dead: 0, unreadable: 0 }
    }

    pub fn live(&self) -> usize {
        self.nodes.len() - 1 - self.dead as usize
    }

    pub fn name(&self, i: u32) -> &str {
        let n = &self.nodes[i as usize];
        std::str::from_utf8(&self.names[n.off as usize..n.off as usize + n.len as usize]).unwrap_or("")
    }

    pub fn path(&self, i: u32) -> String {
        let mut parts = vec![];
        let mut c = i;
        while c != 0 && c != NONE {
            parts.push(c);
            c = self.nodes[c as usize].parent;
        }
        let mut s = self.root.clone();
        for (k, p) in parts.iter().rev().enumerate() {
            if k > 0 {
                s.push('\\');
            }
            s.push_str(self.name(*p));
        }
        s
    }

    pub fn add(&mut self, parent: u32, name: &str, mut flags: u8) -> u32 {
        let id = self.nodes.len() as u32;
        let p = self.nodes[parent as usize];
        if p.flags & NOISY != 0 || (flags & DIR != 0 && is_noisy(name, p.depth)) {
            flags |= NOISY;
        }
        let off = self.names.len() as u32;
        self.names.extend_from_slice(name.as_bytes());
        self.names.push(b'\n');
        self.nodes.push(Node {
            parent,
            off,
            first_child: NONE,
            next: p.first_child,
            len: name.len() as u16,
            flags,
            depth: p.depth.saturating_add(1),
        });
        self.nodes[parent as usize].first_child = id;
        id
    }

    pub fn children(&self, dir: u32) -> impl Iterator<Item = u32> + '_ {
        let mut c = self.nodes[dir as usize].first_child;
        std::iter::from_fn(move || {
            if c == NONE {
                return None;
            }
            let r = c;
            c = self.nodes[c as usize].next;
            Some(r)
        })
    }

    pub fn child_named(&self, dir: u32, name: &str) -> Option<u32> {
        let mut loose = None;
        for c in self.children(dir) {
            let n = self.name(c);
            if n == name {
                return Some(c);
            }
            if loose.is_none() && same_name(n, name) {
                loose = Some(c);
            }
        }
        loose
    }

    /// Finds a path below the root. Returns the deepest part that is known, and whether that is all of it.
    pub fn resolve(&self, rel: &str) -> (u32, bool) {
        let mut at = 0;
        for part in rel.split('\\').filter(|p| !p.is_empty()) {
            match self.child_named(at, part) {
                Some(c) => at = c,
                None => return (at, false),
            }
        }
        (at, true)
    }

    fn kill(&mut self, top: u32) {
        let mut stack = vec![top];
        while let Some(i) = stack.pop() {
            stack.extend(self.children(i).collect::<Vec<_>>());
            let n = &mut self.nodes[i as usize];
            if n.flags & DEAD == 0 {
                n.flags |= DEAD;
                self.dead += 1;
            }
        }
    }

    /// Makes one folder match what is really on disk. Returns newly found folders that still need reading.
    pub fn reconcile(&mut self, dir: u32, real: &Listing) -> Vec<(u32, String)> {
        let mut want: HashMap<&str, (u8, bool)> = real.iter().map(|(n, f, walk)| (n, (f, walk))).collect();
        let old: Vec<u32> = self.children(dir).collect();
        let (mut keep, mut gone) = (Vec::with_capacity(old.len()), vec![]);
        for c in old {
            let same = match want.get(self.name(c)) {
                Some((f, _)) => {
                    let n = &self.nodes[c as usize];
                    (f & DIR == n.flags & DIR).then_some(*f)
                }
                None => None,
            };
            match same {
                Some(f) => {
                    want.remove(self.name(c));
                    let n = &mut self.nodes[c as usize];
                    n.flags = (n.flags & !HIDDEN) | (f & HIDDEN);
                    keep.push(c);
                }
                None => gone.push(c),
            }
        }
        if !gone.is_empty() {
            for g in gone {
                self.kill(g);
            }
            let mut next = NONE;
            for &c in keep.iter().rev() {
                self.nodes[c as usize].next = next;
                next = c;
            }
            self.nodes[dir as usize].first_child = next;
        }
        let mut found = vec![];
        for (name, flags, walk) in real.iter() {
            if want.contains_key(name) {
                let id = self.add(dir, name, flags);
                if walk {
                    found.push((id, self.path(id)));
                }
            }
        }
        found
    }

    /// Writes the index to disk without removed entries. A checksum guards against a half-written file.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        let mut map = vec![NONE; self.nodes.len()];
        let (mut meta, mut names) = (Vec::with_capacity(self.live() * 8), Vec::with_capacity(self.names.len()));
        let mut count = 0u32;
        for (i, n) in self.nodes.iter().enumerate().skip(1) {
            if n.flags & DEAD != 0 {
                continue;
            }
            count += 1;
            map[i] = count;
            let parent = if n.parent == 0 { 0 } else { map[n.parent as usize] };
            meta.extend_from_slice(&parent.to_le_bytes());
            meta.extend_from_slice(&n.len.to_le_bytes());
            meta.push(n.flags);
            meta.push(0);
            names.extend_from_slice(&self.names[n.off as usize..n.off as usize + n.len as usize + 1]);
        }
        let tmp = file.with_extension("tmp");
        {
            let mut w = io::BufWriter::new(std::fs::File::create(&tmp)?);
            w.write_all(MAGIC)?;
            w.write_all(&self.serial.to_le_bytes())?;
            w.write_all(&(self.root.len() as u32).to_le_bytes())?;
            w.write_all(self.root.as_bytes())?;
            w.write_all(&count.to_le_bytes())?;
            w.write_all(&(names.len() as u64).to_le_bytes())?;
            w.write_all(&(checksum(&meta) ^ checksum(&names).rotate_left(1)).to_le_bytes())?;
            w.write_all(&meta)?;
            w.write_all(&names)?;
            w.flush()?;
        }
        std::fs::rename(&tmp, file)
    }

    pub fn load(file: &Path, root: &str, serial: u32) -> io::Result<Self> {
        let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
        let mut f = std::fs::File::open(file)?;
        let size = f.metadata()?.len();
        let mut head = [0u8; 16];
        f.read_exact(&mut head)?;
        let u32at = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let rlen = u32at(&head, 12) as usize;
        if &head[..8] != MAGIC || rlen > 1024 {
            return Err(bad("not an index"));
        }
        let mut idx = DriveIndex::new(root, serial);
        let mut rest = vec![0u8; rlen + 20];
        f.read_exact(&mut rest)?;
        if u32at(&head, 8) != serial || rest[..rlen] != *idx.root.as_bytes() {
            return Err(bad("index is for another drive"));
        }
        let count = u32at(&rest, rlen) as usize;
        let nlen = u64::from_le_bytes(rest[rlen + 4..rlen + 12].try_into().unwrap());
        let sum = u64::from_le_bytes(rest[rlen + 12..rlen + 20].try_into().unwrap());
        if 16 + rest.len() as u64 + count as u64 * 8 + nlen != size {
            return Err(bad("index is incomplete"));
        }
        let mut meta = vec![0u8; count * 8];
        f.read_exact(&mut meta)?;
        idx.names.resize(1 + nlen as usize, 0);
        f.read_exact(&mut idx.names[1..])?;
        if checksum(&meta) ^ checksum(&idx.names[1..]).rotate_left(1) != sum || std::str::from_utf8(&idx.names).is_err() {
            return Err(bad("index is damaged"));
        }
        idx.nodes.reserve(count);
        let mut off = 1u32;
        for (i, m) in meta.chunks_exact(8).enumerate() {
            let parent = u32at(m, 0);
            let len = u16::from_le_bytes([m[4], m[5]]);
            if parent as usize > i || idx.names.get(off as usize + len as usize) != Some(&b'\n') {
                return Err(bad("index is inconsistent"));
            }
            let id = idx.nodes.len() as u32;
            let p = idx.nodes[parent as usize];
            idx.nodes.push(Node {
                parent,
                off,
                first_child: NONE,
                next: p.first_child,
                len,
                flags: m[6] & !DEAD,
                depth: p.depth.saturating_add(1),
            });
            idx.nodes[parent as usize].first_child = id;
            off += len as u32 + 1;
        }
        Ok(idx)
    }
}

pub fn same_name(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(b)
    } else {
        a.to_lowercase() == b.to_lowercase()
    }
}

fn is_noisy(name: &str, parent_depth: u8) -> bool {
    const ANYWHERE: [&str; 9] = [
        "node_modules", ".git", "appdata", "__pycache__", ".cargo", ".rustup", ".gradle", ".cache", ".vscode",
    ];
    const AT_ROOT: [&str; 5] = ["windows", "programdata", "$windows.~bt", "windows.old", "recovery"];
    ANYWHERE.iter().any(|n| n.eq_ignore_ascii_case(name))
        || (parent_depth == 0 && AT_ROOT.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

fn checksum(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ b.len() as u64;
    let mut it = b.chunks_exact(8);
    for c in &mut it {
        h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
    for &c in it.remainder() {
        h = (h ^ c as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
