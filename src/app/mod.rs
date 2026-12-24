//! The app: holds everything on screen and carries out what the person asks for.
//! Drawing code never changes things directly; it queues an `Act`, and all of them run at the end of the frame.
mod customize;
#[cfg(feature = "drive")]
mod drive;
mod files;
mod frame;
mod home;
mod menus;
mod pane;
mod sidebar;
pub mod tab;
mod widgets;

use crate::icons::{Icons, Key as Icon, Mark, Stock};
use crate::index::{self, Engine};
use crate::kinds::Kind;
use crate::settings::{Rgb, Settings, SortBy, View, data_dir};
use crate::shell::{self, Hwnd, Places, bin, clip, menu::Picked, ops, ops::Op, ops::Outcome};
use crate::theme::{self, Palette};
use crate::win::{self, DriveInfo, DriveKind};
use crate::{fmt, kinds, takeover, window};
use egui::{Context, Pos2, Rect, Vec2, pos2, vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tab::{Entry, Found, Load, Place, Tab, Visit, arrange, dir_of, join, list_folder, name_of, tidy};

pub enum Msg {
    Listed(u64, u64, Result<Vec<Entry>, String>),
    Found { tab: u64, turn: u64, list: Vec<Entry>, total: usize, took: Duration, version: u64, last: bool },
    Changed(u64),
    OpDone(Op, Outcome, Option<Undo>),
    Drives(Vec<DriveInfo>),
    Menu(Picked),
    Say(String, bool),
    OpenOutside(String),
    /// Another program wants to show these files in their folder.
    ShowFiles(Vec<String>),
    Picture(PictureKey, Option<egui::TextureHandle>),
    PickedPicture(String),
    Parcel(shell::share::Parcel),
    BinCount(usize),
    Preview(String, Preview),
    Refresh,
}

type PictureKey = (String, u32);

#[derive(Clone, Debug, PartialEq)]
pub enum Undo {
    Relocate(Vec<(String, String)>),
    Restore(Vec<String>),
    /// Takes away something that was just made or copied (to the Recycle Bin).
    Remove(Vec<String>),
}

#[derive(Default, Clone)]
pub struct Preview {
    pub text: Option<String>,
    pub inside: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum Act {
    Go(Place),
    GoTab(Place, bool),
    /// Goes to the tab that has this open, or opens one.
    Show(Place),
    Reveal(String),
    Back,
    Forward,
    Up,
    Refresh,
    NewTab,
    CloseTab(usize),
    CloseOthers(usize),
    SwitchTab(usize),
    MoveTab(usize, usize),
    OpenSelected(bool),
    OpenWith,
    RunAsAdmin,
    Cut,
    Copy,
    Paste(Option<String>),
    CopyPath,
    StartRename,
    Rename(String, String),
    Delete,
    Share,
    NewFolder,
    NewFile(&'static str, &'static str),
    SelectAll,
    SelectNone,
    Invert,
    Sort(SortBy),
    SortDown(bool),
    BestMatch,
    /// For the folder on screen only.
    SetView(View),
    /// Every folder without a look of its own gets the one on screen.
    DefaultView,
    Only(Kind),
    OnlyClear,
    Hidden,
    Extensions,
    DetailsPane,
    Customize,
    Properties(Vec<String>),
    WindowsMenu(Vec<String>),
    Terminal(String),
    Pin(String),
    Unpin(String),
    Paint(String, Option<Rgb>),
    AskNickname(String),
    Undo,
    Restore,
    EmptyBin,
    EditAddress,
    FocusSearch,
    Everywhere(bool),
    Drop { paths: Vec<String>, to: Target, copy: Option<bool> },
    PickPicture,
    Network,
    TakeOver(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Folder(String),
    Bin,
    Pins,
}

#[derive(Clone, PartialEq, Debug)]
pub enum MenuKind {
    New,
    Sort,
    View,
    Filter,
    More,
    Files,
    Blank,
    Place(String),
    Drive(String),
    Tab(usize),
    Bin,
}

pub struct Menu {
    pub kind: MenuKind,
    pub at: Pos2,
    pub born: u64,
    pub size: Vec2,
}

pub struct Rename {
    pub path: String,
    pub text: String,
    pub fresh: bool,
}

pub struct Drag {
    pub paths: Vec<String>,
    pub target: Option<Target>,
    pub tab_hover: Option<(usize, Instant)>,
}

pub struct Toast {
    pub text: String,
    pub bad: bool,
    pub until: Instant,
    pub undo: bool,
}

pub struct App {
    pub s: Settings,
    saved: Settings,
    save_at: Option<Instant>,
    pub pal: Palette,
    pub icons: Icons,
    pub engine: Arc<Engine>,
    pub places: Places,
    pub tabs: Vec<Tab>,
    pub cur: usize,
    next_id: u64,
    pub drives: Vec<DriveInfo>,
    pub distros: Vec<String>,
    pub bin_count: usize,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub hwnd: Hwnd,
    pub ctx: Context,
    pub acts: Vec<Act>,
    pub menu: Option<Menu>,
    pub rename: Option<Rename>,
    pub drag: Option<Drag>,
    dragged_out: Option<(Vec<String>, Instant)>,
    pub toast: Option<Toast>,
    undo: Vec<Undo>,
    pub address: Option<(String, bool)>,
    pub want_search: bool,
    pub nickname: Option<(String, String, bool)>,
    pub customizing: bool,
    pub opens_folders: bool,
    clip_stamp: u32,
    pub clip_cut: HashSet<String>,
    pub can_paste: bool,
    select_after: Option<(Vec<String>, bool)>,
    /// Ctrl + wheel so far: parts of a notch, and when.
    zoomed: (f32, Instant),
    picture: Option<(PictureKey, Option<egui::TextureHandle>)>,
    picture_busy: bool,
    pub preview: Option<(String, Preview)>,
    pub home_sel: Option<String>,
    pub frame: u64,
    pub drops_ok: bool,
    /// A text box had the keyboard last frame.
    pub typing: bool,
    pub pane_rect: Rect,
    #[cfg(feature = "drive")]
    driver: Option<drive::Driver>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Vec<String>) -> App {
        let ctx = cc.egui_ctx.clone();
        let s = Settings::load();
        theme::install_fonts(&ctx);
        let pal = Palette::new(&s);
        pal.apply(&ctx);
        let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => Hwnd(h.hwnd.get()),
            _ => Hwnd(0),
        };
        window::own_frame(hwnd);
        window::set_frame(hwnd, s.blur, pal.dark);
        let (tx, rx) = channel();

        let (c, last) = (ctx.clone(), std::sync::Mutex::new(Instant::now()));
        let engine = Engine::new(Some(data_dir()), move || {
            // Files change all the time; there is no need to redraw for every one of them.
            let mut l = last.lock().unwrap();
            if l.elapsed() > Duration::from_millis(400) {
                *l = Instant::now();
                c.request_repaint_after(Duration::from_millis(250));
            }
        });
        let (t, c, e) = (tx.clone(), ctx.clone(), engine.clone());
        std::thread::spawn(move || watch_drives(t, c, e));
        let (t, c) = (tx.clone(), ctx.clone());
        window::listen(hwnd, move |p| {
            let _ = t.send(Msg::OpenOutside(p));
            c.request_repaint();
        });

        let mut app = App {
            saved: s.clone(),
            save_at: None,
            pal,
            icons: Icons::new(&ctx),
            engine,
            places: Places::load(),
            tabs: vec![],
            cur: 0,
            next_id: 1,
            drives: vec![],
            distros: shell::linux_distros(),
            bin_count: 0,
            tx,
            rx,
            hwnd,
            ctx,
            acts: vec![],
            menu: None,
            rename: None,
            drag: None,
            dragged_out: None,
            toast: None,
            undo: vec![],
            address: None,
            want_search: false,
            nickname: None,
            customizing: false,
            opens_folders: takeover::is_on(),
            clip_stamp: 0,
            clip_cut: HashSet::new(),
            can_paste: false,
            select_after: None,
            zoomed: (0.0, Instant::now()),
            picture: None,
            picture_busy: false,
            preview: None,
            home_sel: None,
            frame: 0,
            drops_ok: true,
            typing: false,
            pane_rect: Rect::NOTHING,
            #[cfg(feature = "drive")]
            driver: drive::Driver::new(),
            s,
        };
        let mut open: Vec<Place> = vec![];
        if app.s.keep_tabs {
            open.extend(app.s.tabs.iter().filter_map(|t| Place::parse(t)).take(30));
        }
        let mut front = None;
        for a in &start {
            let mut v = vec![];
            app.outside(a, &mut v);
            if let Some(p) = v.pop() {
                let i = open.iter().position(|o| o.same(&p)).unwrap_or(open.len());
                if i == open.len() {
                    open.push(p);
                }
                front = Some(i);
            } else {
                app.say(format!("“{a}” couldn't be opened. It may be gone, or its drive isn't connected."), true);
            }
        }
        // Started on its own it shows Home, never the folder from last time.
        let front = front.or_else(|| open.iter().position(|o| *o == Place::Home)).unwrap_or_else(|| {
            open.insert(0, Place::Home);
            0
        });
        for p in open {
            app.add_tab(p);
        }
        app.cur = front;
        app.load(front, true);
        app.count_bin();
        app
    }

    /// A folder opens; a file opens its folder with the file selected.
    fn outside(&mut self, text: &str, out: &mut Vec<Place>) {
        if let Some(p) = Place::parse(text) {
            if let Place::Folder(f) = &p {
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                shell::reveal::answer(f.clone(), self.hwnd, move |v| {
                    let _ = tx.send(Msg::ShowFiles(v));
                    ctx.request_repaint();
                });
            }
            out.push(p);
        } else if std::path::Path::new(text).is_file() {
            out.push(Place::Folder(tidy(&dir_of(text))));
            self.select_after = Some((vec![text.to_string()], false));
        }
    }

    fn add_tab(&mut self, p: Place) -> usize {
        self.tabs.push(Tab::new(self.next_id, p));
        self.next_id += 1;
        self.tabs.len() - 1
    }

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.cur]
    }
    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.cur]
    }

    /// How the list on screen is sorted. `None` means best match first.
    pub fn sorting(&self) -> Option<(SortBy, bool)> {
        if self.tab().searching() { self.tab().found_sort } else { Some((self.s.sort, self.s.sort_down)) }
    }

    pub fn say(&mut self, text: impl Into<String>, bad: bool) {
        let secs = if bad { 7 } else { 4 };
        self.toast = Some(Toast { text: text.into(), bad, until: Instant::now() + Duration::from_secs(secs), undo: false });
    }

    // ---- Names and pictures -------------------------------------------------------------------

    pub fn drive(&self, root: &str) -> Option<&DriveInfo> {
        self.drives.iter().find(|d| d.root.eq_ignore_ascii_case(root))
    }

    pub fn drive_name(&self, root: &str) -> String {
        let letter = root.trim_end_matches('\\');
        let base = self.s.nicknames.get(&root.to_ascii_uppercase()).cloned().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| {
            match self.drive(root) {
                Some(d) if !d.label.is_empty() => d.label.clone(),
                Some(d) if d.kind == DriveKind::Removable => "USB drive".into(),
                Some(d) if d.kind == DriveKind::Cd => "Disc".into(),
                Some(d) if d.kind == DriveKind::Network => "Network drive".into(),
                _ => "Local Disk".into(),
            }
        });
        format!("{base} ({letter})")
    }

    pub fn title(&self, p: &Place) -> String {
        match p {
            Place::Home => "Home".into(),
            Place::Bin => "Recycle Bin".into(),
            Place::Linux => "Linux".into(),
            Place::Folder(f) if is_root(f) => self.drive_name(f),
            Place::Folder(f) => name_of(f).to_string(),
        }
    }

    pub fn known(&self) -> [(&'static str, &str); 5] {
        let p = &self.places;
        [
            ("Desktop", p.desktop.as_str()),
            ("Downloads", p.downloads.as_str()),
            ("Documents", p.documents.as_str()),
            ("Pictures", p.pictures.as_str()),
            ("Videos", p.videos.as_str()),
        ]
    }

    /// The colour a folder gets when nobody has chosen one.
    fn built_in_color(&self, path: &str) -> Rgb {
        let p = &self.places;
        let same = |q: &str| q.eq_ignore_ascii_case(path);
        if same(&p.desktop) {
            [42, 160, 216]
        } else if same(&p.downloads) {
            [32, 162, 122]
        } else if same(&p.documents) {
            [118, 142, 170]
        } else if same(&p.pictures) {
            [48, 128, 220]
        } else if same(&p.videos) {
            [226, 78, 72]
        } else {
            self.s.folder_color
        }
    }

    pub fn folder_key(&self, path: &str) -> Icon {
        let p = &self.places;
        let same = |q: &str| q.eq_ignore_ascii_case(path);
        let mark = if same(&p.desktop) {
            Mark::Screen
        } else if same(&p.downloads) {
            Mark::Download
        } else if same(&p.documents) {
            Mark::Lines
        } else if same(&p.pictures) {
            Mark::Picture
        } else if same(&p.videos) {
            Mark::Play
        } else if same(&p.home) {
            Mark::Person
        } else {
            crate::icons::mark_for(name_of(path))
        };
        let color = self.s.folder_colors.get(&path.to_lowercase()).copied().unwrap_or_else(|| self.built_in_color(path));
        Icon::Folder(color, mark)
    }

    pub fn place_key(&self, p: &Place) -> Icon {
        match p {
            Place::Home => Icon::Folder(self.s.folder_color, Mark::House),
            Place::Bin => Icon::Stock(if self.bin_count > 0 { Stock::BinFull } else { Stock::Bin }),
            Place::Linux => Icon::Linux,
            Place::Folder(f) if is_root(f) => Icon::Stock(match self.drive(f).map(|d| d.kind) {
                Some(DriveKind::Removable) => Stock::Usb,
                Some(DriveKind::Network) => Stock::NetDrive,
                Some(DriveKind::Cd) => Stock::Disc,
                _ => Stock::Drive,
            }),
            Place::Folder(f) => self.folder_key(f),
        }
    }

    /// Icons to try for an item, best first.
    pub fn entry_keys(&self, e: &Entry, size: f32) -> Vec<Icon> {
        if e.is_dir {
            return vec![if is_root(&e.path) { self.place_key(&Place::Folder(e.path.clone())) } else { self.folder_key(&e.path) }];
        }
        let ext = kinds::ext_of(&e.name).to_ascii_lowercase();
        let mut v = vec![];
        let preview = matches!(e.kind, Kind::Image | Kind::Video | Kind::Audio | Kind::Model) || ext == "pdf";
        if preview && size >= 28.0 && ext != "ico" {
            v.push(Icon::Thumb(e.path.clone(), e.modified));
        }
        if let Some(i) = crate::icons::code_index(&e.name) {
            v.push(Icon::Code(i));
        } else if e.kind == Kind::Archive && ext != "iso" {
            v.push(Icon::Archive);
        } else if matches!(ext.as_str(), "exe" | "lnk" | "url" | "ico" | "msi" | "scr" | "appref-ms" | "cur") {
            v.push(Icon::File(e.path.clone()));
        } else {
            v.push(Icon::Ext(ext));
        }
        v
    }

    pub fn label(&self, e: &Entry) -> String {
        let ext = kinds::ext_of(&e.name);
        if self.s.show_ext || e.is_dir || ext.is_empty() || e.kind == Kind::Other {
            e.name.clone()
        } else {
            e.name[..e.name.len() - ext.len() - 1].to_string()
        }
    }

    // ---- Loading -----------------------------------------------------------------------------

    /// Reads a tab's folder in the background. `fresh` means we just arrived there.
    pub fn load(&mut self, i: usize, fresh: bool) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        let t = &mut self.tabs[i];
        t.turn += 1;
        t.changed = None;
        let (id, turn) = (t.id, t.turn);
        if fresh {
            t.load = Load::Busy(Instant::now());
            t.list = Arc::default();
            t.order = Arc::default();
            t.watch = None;
        }
        let send = {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            move |r| {
                let _ = tx.send(Msg::Listed(id, turn, r));
                ctx.request_repaint();
            }
        };
        match t.place.clone() {
            Place::Home => t.load = Load::Ready,
            Place::Folder(p) => {
                if t.watch.is_none() {
                    let (p2, tx, ctx) = (p.clone(), tx, ctx);
                    // Network folders can take seconds to answer, so this must not wait for them.
                    if !p.starts_with(r"\\") {
                        t.watch = crate::dirwatch::DirWatch::new(&p2, move || {
                            let _ = tx.send(Msg::Changed(id));
                            ctx.request_repaint_after(Duration::from_millis(120));
                        });
                    }
                }
                std::thread::spawn(move || send(list_folder(&p)));
            }
            Place::Bin => shell::on_shell_thread("bin", move || {
                let list = bin::list().into_iter().map(|b| {
                    let m = std::fs::symlink_metadata(win::long_path(&b.path)).ok();
                    let is_dir = m.as_ref().is_some_and(|m| m.is_dir());
                    Entry {
                        kind: kinds::kind_of(&b.name, is_dir),
                        is_dir,
                        hidden: false,
                        size: if is_dir { 0 } else { m.map_or(0, |m| m.len()) },
                        modified: b.deleted,
                        created: 0,
                        from: b.from,
                        path: b.path,
                        name: b.name,
                    }
                });
                send(Ok(list.collect()))
            }),
            Place::Linux => {
                let list = self.distros.iter().map(|d| Entry {
                    name: d.clone(),
                    path: format!(r"\\wsl.localhost\{d}"),
                    is_dir: true,
                    hidden: false,
                    size: 0,
                    modified: 0,
                    created: 0,
                    kind: Kind::Folder,
                    from: String::new(),
                });
                send(Ok(list.collect()));
            }
        }
    }

    pub fn arrange_tab(&mut self, i: usize) {
        let s = &self.s;
        let t = &mut self.tabs[i];
        let l = t.shown();
        t.order = Arc::new(if t.searching() {
            match t.found_sort {
                Some((by, down)) => arrange(&l, by, down, true, &t.only),
                // Results come best match first.
                None => (0..l.len() as u32).filter(|&k| t.only.is_empty() || t.only.contains(&l[k as usize].kind)).collect(),
            }
        } else {
            arrange(&l, s.sort, s.sort_down, s.show_hidden, &t.only)
        });
    }

    pub fn start_search(&mut self) {
        let hidden = self.s.show_hidden;
        let everywhere = self.s.search_everywhere;
        let (tx, ctx, engine) = (self.tx.clone(), self.ctx.clone(), self.engine.clone());
        let t = &mut self.tabs[self.cur];
        t.search_turn += 1;
        t.search_at = Instant::now();
        let (id, turn, text) = (t.id, t.search_turn, t.search.trim().to_string());
        if text.is_empty() {
            t.found = None;
            t.found_sort = None;
            t.sel.clear();
            self.arrange_tab(self.cur);
            return;
        }
        let version = engine.version();
        if let Some(f) = &mut t.found {
            f.busy = true;
            f.version = version;
        } else {
            // Nothing to show yet, and the folder's own order no longer applies.
            t.order = Arc::default();
            t.sel.clear();
        }
        let scope = if everywhere { None } else { t.place.folder().map(String::from) };
        std::thread::spawn(move || {
            let covered = scope.as_ref().is_none_or(|s| engine.drives().iter().any(|d| s.to_lowercase().starts_with(&d.root.to_lowercase())));
            const KEEP: usize = 3000;
            let r = if covered {
                engine.search(&text, scope.as_deref(), hidden, KEEP)
            } else {
                walk_and_search(&text, scope.as_deref().unwrap_or_default(), hidden, KEEP)
            };
            let send = |list, last| {
                let _ = tx.send(Msg::Found { tab: id, turn, list, total: r.total, took: r.took, version, last });
                ctx.request_repaint();
            };
            let mut list: Vec<Entry> = r.hits.iter().map(|h| Entry {
                kind: kinds::kind_of(&h.name, h.is_dir),
                name: h.name.clone(),
                from: tidy(&dir_of(&h.path)),
                path: h.path.clone(),
                is_dir: h.is_dir,
                hidden: h.hidden,
                size: 0,
                modified: 0,
                created: 0,
            }).collect();
            // Names first, so results appear at once; sizes and dates follow a moment later.
            send(list.clone(), false);
            list.retain_mut(|e| {
                use std::os::windows::fs::MetadataExt;
                match std::fs::symlink_metadata(win::long_path(&e.path)) {
                    Ok(m) => {
                        e.size = if e.is_dir { 0 } else { m.len() };
                        e.modified = m.last_write_time();
                        e.created = m.creation_time();
                        true
                    }
                    // Deleted since it was indexed.
                    Err(x) => x.kind() != std::io::ErrorKind::NotFound,
                }
            });
            send(list, true);
        });
    }

    fn pump(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Listed(id, turn, r) => {
                    let Some(i) = self.tabs.iter().position(|t| t.id == id && t.turn == turn) else { continue };
                    match r {
                        Ok(l) => {
                            let t = &mut self.tabs[i];
                            t.list = Arc::new(l);
                            t.load = Load::Ready;
                            if !t.searching() {
                                let here: HashSet<&str> = t.list.iter().map(|e| e.path.as_str()).collect();
                                t.sel.retain(|p| here.contains(p.as_str()));
                                self.arrange_tab(i);
                            }
                            self.apply_select_after(i);
                        }
                        Err(e) => {
                            let t = &mut self.tabs[i];
                            t.load = Load::Failed(e);
                            t.list = Arc::default();
                            t.order = Arc::default();
                            t.watch = None;
                        }
                    }
                }
                Msg::Found { tab, turn, list, total, took, version, last } => {
                    let Some(i) = self.tabs.iter().position(|t| t.id == tab && t.search_turn == turn) else { continue };
                    let t = &mut self.tabs[i];
                    if !t.searching() {
                        continue;
                    }
                    let first = t.found.is_none();
                    t.found = Some(Found { list: Arc::new(list), total, took, busy: !last, version });
                    if first {
                        t.set_scroll = Some(0.0);
                    }
                    self.arrange_tab(i);
                }
                Msg::Changed(id) => {
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                        t.changed.get_or_insert_with(Instant::now);
                    }
                }
                Msg::OpDone(op, r, undo) => self.op_done(op, r, undo),
                Msg::Drives(d) => self.drives = d,
                Msg::Menu(p) => match p {
                    Picked::Rename => self.acts.push(Act::StartRename),
                    Picked::Done => self.acts.push(Act::Refresh),
                    Picked::Nothing => {}
                },
                Msg::Say(t, bad) => self.say(t, bad),
                Msg::OpenOutside(p) => {
                    let mut v = vec![];
                    self.outside(&p, &mut v);
                    match v.pop() {
                        Some(p) => self.acts.push(Act::Show(p)),
                        None => self.say(format!("“{p}” couldn't be opened. It may be gone, or its drive isn't connected."), true),
                    }
                    window::bring_forward(self.hwnd);
                }
                Msg::ShowFiles(v) => {
                    self.acts.push(Act::Show(Place::Folder(tidy(&dir_of(&v[0])))));
                    self.select_after = Some((v, false));
                    window::bring_forward(self.hwnd);
                }
                Msg::Picture(k, t) => {
                    self.picture_busy = false;
                    if t.is_none() {
                        self.say("That picture couldn't be opened.", true);
                        self.s.picture = None;
                    }
                    self.picture = Some((k, t));
                }
                Msg::PickedPicture(p) => self.s.picture = Some(p),
                Msg::Parcel(p) => {
                    if let Err(e) = shell::share::show(p, self.hwnd) {
                        self.say(format!("Sharing didn't open: {}", e.message()), true);
                    }
                }
                Msg::BinCount(n) => self.bin_count = n,
                Msg::Preview(path, p) => self.preview = Some((path, p)),
                Msg::Refresh => self.load(self.cur, false),
            }
        }
        // Re-read a changed folder once things settle, but at least once a second during long copies.
        for i in 0..self.tabs.len() {
            if self.tabs[i].changed.is_some_and(|c| c.elapsed() > Duration::from_millis(110)) {
                if i == self.cur {
                    self.load(i, false);
                } else {
                    self.tabs[i].changed = None;
                    self.tabs[i].load = Load::Busy(Instant::now());
                }
            }
        }
        let v = self.engine.version();
        let t = self.tab();
        if t.searching() && t.found.as_ref().is_some_and(|f| !f.busy && f.version != v) && t.search_at.elapsed() > Duration::from_secs(2) {
            self.start_search();
        }
    }

    fn apply_select_after(&mut self, i: usize) {
        let Some((paths, rename)) = &self.select_after else { return };
        let (low, rename): (Vec<String>, bool) = (paths.iter().map(|p| p.to_lowercase()).collect(), *rename);
        let here: Vec<Entry> = self.tabs[i].list.iter().filter(|e| low.contains(&e.path.to_lowercase())).cloned().collect();
        let Some(e) = here.first().cloned() else { return };
        self.select_after = None;
        let t = &mut self.tabs[i];
        t.select_only(&e.path);
        t.sel.extend(here.into_iter().map(|e| e.path));
        t.reveal = Some(e.path.clone());
        if rename {
            self.rename = Some(Rename { text: e.name, path: e.path, fresh: true });
        }
    }

    fn count_bin(&self) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        shell::on_shell_thread("bin-count", move || {
            use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
            let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
            if unsafe { SHQueryRecycleBinW(None, &mut i) }.is_ok() {
                let _ = tx.send(Msg::BinCount(i.i64NumItems as usize));
                ctx.request_repaint();
            }
        });
    }

    // ---- File actions ------------------------------------------------------------------------

    pub fn run_op(&mut self, op: Op) {
        let undo = undo_for(&op);
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        ops::run(op, self.hwnd, move |op, r| {
            let _ = tx.send(Msg::OpDone(op, r, undo));
            ctx.request_repaint();
        });
    }

    fn op_done(&mut self, op: Op, r: Outcome, undo: Option<Undo>) {
        match r {
            Outcome::Done => {
                let n = |v: &Vec<String>| if v.len() == 1 { format!("\u{201C}{}\u{201D}", name_of(&v[0])) } else { fmt::items(v.len()) };
                let text = match &op {
                    Op::Delete(v) => Some(format!("Moved {} to the Recycle Bin", n(v))),
                    Op::Move { from, to } => Some(format!("Moved {} to {}", n(from), self.title(&Place::Folder(tidy(to))))),
                    Op::Copy { from, to } => Some(format!("Copied {} to {}", n(from), self.title(&Place::Folder(tidy(to))))),
                    _ => None,
                };
                if let Some(u) = undo {
                    self.undo.push(u);
                    if self.undo.len() > 50 {
                        self.undo.remove(0);
                    }
                    if let Some(t) = text {
                        self.say(t, false);
                        self.toast.as_mut().unwrap().undo = true;
                    }
                }
                match &op {
                    Op::NewFolder { dir, name } | Op::NewFile { dir, name } => self.select_after = Some((vec![join(dir, name)], true)),
                    Op::Rename { path, name } => {
                        let to = join(&dir_of(path), name);
                        self.s.follow(path, &to);
                        self.select_after = Some((vec![to], false));
                    }
                    Op::Relocate(v) => {
                        v.iter().for_each(|(from, to)| self.s.follow(from, to));
                        if let [(_, to)] = v.as_slice() {
                            self.select_after = Some((vec![to.clone()], false));
                        }
                    }
                    Op::Move { from, to } => {
                        // Some may have been skipped.
                        for p in from.iter().filter(|p| !std::path::Path::new(p).exists()) {
                            self.s.follow(p, &join(to, name_of(p)));
                        }
                        if !self.clip_cut.is_empty() {
                            clip::clear(self.hwnd);
                        }
                    }
                    _ => {}
                }
            }
            Outcome::Cancelled => {}
            Outcome::Failed(e) => self.say(e.trim().to_string(), true),
        }
        self.count_bin();
        self.load(self.cur, false);
        if self.tab().searching() {
            self.start_search();
        }
    }

    fn do_undo(&mut self) {
        let Some(u) = self.undo.pop() else { return self.say("Nothing to undo.", false) };
        self.toast = None;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        let owner = self.hwnd;
        match u {
            Undo::Relocate(v) => ops::run(Op::Relocate(v), owner, move |op, r| {
                let _ = tx.send(Msg::OpDone(op, r, None));
                ctx.request_repaint();
            }),
            Undo::Remove(v) => ops::run(Op::Delete(v), owner, move |op, r| {
                let _ = tx.send(Msg::OpDone(op, r, None));
                ctx.request_repaint();
            }),
            Undo::Restore(paths) => shell::on_shell_thread("undo", move || {
                // If something was deleted twice, bring back the newest one.
                let all = bin::list();
                let pick: HashSet<String> = paths.iter().filter_map(|p| {
                    all.iter().filter(|b| join(&b.from, &b.name).eq_ignore_ascii_case(p)).max_by_key(|b| b.deleted).map(|b| b.path.clone())
                }).collect();
                let want = pick.len();
                bin::restore(move |b| pick.contains(&b.path), owner, move |n| {
                    let _ = tx.send(if n == 0 || n < want {
                        Msg::Say("Some items couldn't be restored. Check the Recycle Bin.".into(), true)
                    } else {
                        Msg::Say(format!("Restored {}", fmt::items(n)), false)
                    });
                    let _ = tx.send(Msg::Refresh);
                    ctx.request_repaint();
                });
            }),
        }
    }

    fn drop_files(&mut self, paths: Vec<String>, to: Target, copy: Option<bool>) {
        match to {
            Target::Bin => self.run_op(Op::Delete(paths)),
            Target::Pins => {
                for p in paths.into_iter().filter(|p| std::path::Path::new(p).is_dir()) {
                    self.acts.push(Act::Pin(p));
                }
            }
            Target::Folder(to) => {
                let low = to.to_lowercase();
                if paths.iter().any(|p| low == p.to_lowercase() || low.starts_with(&format!("{}\\", p.to_lowercase()))) {
                    return self.say("A folder can't be moved into itself.", true);
                }
                // Same drive moves, another drive copies, like File Explorer.
                let drive = |p: &str| p.get(..2).unwrap_or("").to_ascii_lowercase();
                let copy = copy.unwrap_or_else(|| paths.iter().any(|p| drive(p) != drive(&to)));
                let same = paths.iter().all(|p| tidy(&dir_of(p)).eq_ignore_ascii_case(tidy(&to).as_str()));
                if same && !copy {
                    return;
                }
                self.run_op(if copy { Op::Copy { from: paths, to } } else { Op::Move { from: paths, to } });
            }
        }
    }

    // ---- Acts --------------------------------------------------------------------------------

    fn go(&mut self, p: Place) {
        let t = &mut self.tabs[self.cur];
        if t.place == p && !t.searching() {
            return self.load(self.cur, false);
        }
        let from = std::mem::replace(&mut t.place, p);
        t.back.push(Visit { place: from, scroll: t.scroll, focus: t.focus.take() });
        t.fwd.clear();
        self.arrive(0.0, None);
    }

    fn arrive(&mut self, scroll: f32, focus: Option<String>) {
        let t = &mut self.tabs[self.cur];
        t.search.clear();
        t.found = None;
        t.found_sort = None;
        t.search_turn += 1;
        t.sel.clear();
        t.anchor = None;
        t.only.clear();
        t.set_scroll = Some(scroll);
        if let Some(f) = focus {
            t.sel.insert(f.clone());
            t.focus = Some(f);
        }
        self.rename = None;
        self.address = None;
        self.load(self.cur, true);
    }

    fn act(&mut self, a: Act) {
        match a {
            Act::Go(p) => self.go(p),
            Act::GoTab(p, front) => {
                let i = self.add_tab(p);
                // Next to the current tab, like a browser.
                let t = self.tabs.remove(i);
                let at = (self.cur + 1).min(self.tabs.len());
                self.tabs.insert(at, t);
                if front {
                    self.act(Act::SwitchTab(at));
                } else {
                    self.load(at, true);
                }
            }
            Act::Show(p) => match self.tabs.iter().position(|t| t.shows(&p)) {
                Some(i) => {
                    self.act(Act::SwitchTab(i));
                    self.load(i, false);
                }
                None => self.act(Act::GoTab(p, true)),
            },
            Act::Reveal(path) => {
                self.go(Place::Folder(tidy(&dir_of(&path))));
                self.select_after = Some((vec![path], false));
            }
            Act::Back => {
                let t = &mut self.tabs[self.cur];
                if t.searching() {
                    return self.arrive(0.0, None);
                }
                if let Some(v) = t.back.pop() {
                    let was = std::mem::replace(&mut t.place, v.place);
                    let left = was.folder().map(String::from);
                    t.fwd.push(Visit { place: was, scroll: t.scroll, focus: t.focus.take() });
                    self.arrive(v.scroll, v.focus.or(left));
                }
            }
            Act::Forward => {
                let t = &mut self.tabs[self.cur];
                if let Some(v) = t.fwd.pop() {
                    let was = std::mem::replace(&mut t.place, v.place);
                    t.back.push(Visit { place: was, scroll: t.scroll, focus: t.focus.take() });
                    self.arrive(v.scroll, v.focus);
                }
            }
            Act::Up => {
                if let Some(p) = self.tab().place.parent() {
                    let from = self.tab().place.folder().map(String::from);
                    self.go(p);
                    self.select_after = from.map(|f| (vec![f], false));
                }
            }
            Act::Refresh => {
                self.count_bin();
                self.load(self.cur, false);
                if self.tab().searching() {
                    self.start_search();
                }
            }
            Act::NewTab => self.act(Act::GoTab(Place::Home, true)),
            Act::CloseTab(i) => {
                if self.tabs.len() == 1 {
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else if i < self.tabs.len() {
                    self.tabs.remove(i);
                    if self.cur > i || self.cur == self.tabs.len() {
                        self.cur -= 1;
                    }
                    self.act(Act::SwitchTab(self.cur));
                }
            }
            Act::CloseOthers(i) => {
                if i < self.tabs.len() {
                    let t = self.tabs.remove(i);
                    self.tabs = vec![t];
                    self.act(Act::SwitchTab(0));
                }
            }
            Act::SwitchTab(i) => {
                if i < self.tabs.len() {
                    self.cur = i;
                    self.rename = None;
                    self.address = None;
                    // Tabs from last time, or changed while in the background, load when first shown.
                    let t = self.tab();
                    let stale = t.turn == 0 || matches!(t.load, Load::Busy(_));
                    if stale {
                        self.load(i, self.tab().turn == 0);
                    }
                }
            }
            Act::MoveTab(a, b) => {
                if a < self.tabs.len() && b < self.tabs.len() {
                    let t = self.tabs.remove(a);
                    self.tabs.insert(b, t);
                    self.cur = b;
                }
            }
            Act::OpenSelected(new_tab) => {
                let sel = self.tab().selected();
                if self.tab().place == Place::Bin {
                    if let Some(e) = sel.first() {
                        self.act(Act::Properties(vec![e.path.clone()]));
                    }
                    return;
                }
                let many = sel.len() > 1 || new_tab;
                if sel.len() > 15 {
                    return self.say("That's a lot at once. Select 15 items or fewer to open them together.", true);
                }
                for e in sel {
                    let folder = if e.is_dir { Some(e.path.clone()) } else { shell::folder_shortcut(&e.path) };
                    match folder {
                        Some(p) if many => self.act(Act::GoTab(Place::Folder(tidy(&p)), false)),
                        Some(p) => self.go(Place::Folder(tidy(&p))),
                        None => self.open_file(&e.path, ""),
                    }
                }
            }
            Act::OpenWith => {
                if let Some(e) = self.tab().selected().first() {
                    shell::open_with(&e.path, self.hwnd);
                }
            }
            Act::RunAsAdmin => {
                if let Some(e) = self.tab().selected().first() {
                    self.open_file(&e.path, "runas");
                }
            }
            Act::Cut | Act::Copy => {
                let v: Vec<String> = self.tab().selected().into_iter().map(|e| e.path).collect();
                if !v.is_empty() && self.tab().place != Place::Bin {
                    let cut = matches!(a, Act::Cut);
                    if clip::set_files(&v, cut, self.hwnd) {
                        self.clip_stamp = clip::stamp();
                        self.clip_cut = if cut { v.into_iter().collect() } else { HashSet::new() };
                        self.can_paste = true;
                    } else {
                        self.say("Another program is using the clipboard. Try again.", true);
                    }
                }
            }
            Act::Paste(to) => {
                let to = to.or_else(|| self.tab().place.folder().map(String::from));
                let Some(to) = to else { return };
                if let Some((v, cut)) = clip::get_files(self.hwnd).filter(|f| !f.0.is_empty()) {
                    self.drop_files(v, Target::Folder(to), Some(!cut));
                }
            }
            Act::CopyPath => {
                let v: Vec<String> = self.tab().selected().iter().map(|e| e.path.clone()).collect();
                let v = if v.is_empty() { self.tab().place.folder().map(|p| vec![p.to_string()]).unwrap_or_default() } else { v };
                if !v.is_empty() && clip::set_text(&v.join("\r\n"), self.hwnd) {
                    self.say(if v.len() == 1 { "Path copied" } else { "Paths copied" }, false);
                }
            }
            Act::StartRename => {
                if self.tab().place != Place::Bin
                    && let Some(e) = self.tab().selected().first()
                {
                    self.rename = Some(Rename { path: e.path.clone(), text: e.name.clone(), fresh: true });
                }
            }
            Act::Rename(path, name) => {
                self.rename = None;
                let name = name.trim_end().to_string();
                if name != name_of(&path) {
                    match ops::name_problem(&name) {
                        Some(p) => self.say(p, true),
                        None => {
                            let to = join(&dir_of(&path), &name);
                            if !to.eq_ignore_ascii_case(&path) && std::fs::symlink_metadata(win::long_path(&to)).is_ok() {
                                return self.say(format!("There is already something called \u{201C}{name}\u{201D} here."), true);
                            }
                            self.run_op(Op::Rename { path, name });
                        }
                    }
                }
            }
            Act::Delete => {
                let v: Vec<String> = self.tab().selected().into_iter().map(|e| e.path).collect();
                if v.is_empty() {
                    return;
                }
                if self.tab().place == Place::Bin {
                    return self.say("Items here are already deleted. Use Restore, or Empty Recycle Bin.", false);
                }
                self.run_op(Op::Delete(v));
            }
            Act::Share => {
                let v: Vec<String> = self.tab().selected().into_iter().map(|e| e.path).collect();
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(match shell::share::prepare(&v) {
                        Ok(p) => Msg::Parcel(p),
                        Err(e) => Msg::Say(format!("These can't be shared: {}", e.message()), true),
                    });
                    ctx.request_repaint();
                });
            }
            Act::NewFolder => {
                if let Some(d) = self.tab().place.folder().map(String::from) {
                    let name = ops::free_name(&d, "New folder", "");
                    self.run_op(Op::NewFolder { dir: d, name });
                }
            }
            Act::NewFile(base, ext) => {
                if let Some(d) = self.tab().place.folder().map(String::from) {
                    let name = ops::free_name(&d, base, ext);
                    self.run_op(Op::NewFile { dir: d, name });
                }
            }
            Act::SelectAll | Act::Invert => {
                let all = matches!(a, Act::SelectAll);
                let t = self.tab_mut();
                let l = t.shown();
                let v: HashSet<String> = t.order.iter().map(|&i| &l[i as usize].path).filter(|p| all || !t.sel.contains(*p)).cloned().collect();
                t.sel = v;
            }
            Act::SelectNone => self.tab_mut().sel.clear(),
            Act::Sort(by) if self.tab().searching() => {
                let t = self.tab_mut();
                let down = matches!(by, SortBy::Date | SortBy::Size);
                t.found_sort = Some((by, t.found_sort.map_or(down, |(b, d)| if b == by { !d } else { down })));
                self.arrange_tab(self.cur);
            }
            Act::BestMatch => {
                self.tab_mut().found_sort = None;
                self.arrange_tab(self.cur);
            }
            Act::Sort(by) => {
                self.s.sort_down = if self.s.sort == by { !self.s.sort_down } else { matches!(by, SortBy::Date | SortBy::Size) };
                self.s.sort = by;
                self.arrange_all();
            }
            Act::SortDown(d) if self.tab().searching() => {
                let t = self.tab_mut();
                t.found_sort = t.found_sort.map(|s| (s.0, d));
                self.arrange_tab(self.cur);
            }
            Act::SortDown(d) => {
                self.s.sort_down = d;
                self.arrange_all();
            }
            Act::SetView(v) => {
                let Some(f) = self.look_of() else { return };
                self.s.folder_views.insert(f, v);
                let t = self.tab_mut();
                t.reveal = t.focus.clone();
            }
            Act::DefaultView => {
                self.s.view = self.view();
                self.say("Folders you haven't changed yourself now look like this one.", false);
            }
            Act::Only(k) => {
                let t = self.tab_mut();
                match t.only.iter().position(|x| *x == k) {
                    Some(i) => {
                        t.only.remove(i);
                    }
                    None => t.only.push(k),
                }
                self.arrange_tab(self.cur);
            }
            Act::OnlyClear => {
                self.tab_mut().only.clear();
                self.arrange_tab(self.cur);
            }
            Act::Hidden => {
                self.s.show_hidden = !self.s.show_hidden;
                self.arrange_all();
                if self.tab().searching() {
                    self.start_search();
                }
            }
            Act::Extensions => self.s.show_ext = !self.s.show_ext,
            Act::DetailsPane => {
                self.s.details_pane = !self.s.details_pane || self.customizing;
                self.customizing = false;
            }
            Act::Customize => self.customizing = !self.customizing,
            Act::Properties(v) => {
                if !v.is_empty() {
                    shell::menu::properties(v);
                }
            }
            Act::WindowsMenu(v) => {
                let folder = self.tab().place.folder().map(String::from).or_else(|| v.first().map(|p| dir_of(p))).unwrap_or_default();
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                shell::menu::show(folder, v, window::mouse(), move |p| {
                    let _ = tx.send(Msg::Menu(p));
                    ctx.request_repaint();
                });
            }
            Act::Terminal(d) => shell::terminal(&d),
            Act::Pin(p) => {
                let p = tidy(&p);
                if !self.s.pins.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
                    self.s.pins.push(p);
                }
            }
            Act::Unpin(p) => self.s.pins.retain(|x| !x.eq_ignore_ascii_case(&p)),
            Act::Paint(p, c) => {
                match c {
                    Some(c) => self.s.folder_colors.insert(p.to_lowercase(), c),
                    None => self.s.folder_colors.remove(&p.to_lowercase()),
                };
            }
            Act::AskNickname(root) => {
                let now = self.s.nicknames.get(&root.to_ascii_uppercase()).cloned().unwrap_or_default();
                self.nickname = Some((root, now, true));
            }
            Act::Undo => self.do_undo(),
            Act::Restore => {
                let pick: HashSet<String> = self.tab().selected().into_iter().map(|e| e.path).collect();
                if pick.is_empty() {
                    return;
                }
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                bin::restore(move |b| pick.contains(&b.path), self.hwnd, move |n| {
                    let _ = tx.send(Msg::Say(format!("Restored {}", fmt::items(n)), false));
                    let _ = tx.send(Msg::Refresh);
                    ctx.request_repaint();
                });
            }
            Act::EmptyBin => {
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                bin::empty(self.hwnd, move || {
                    let _ = tx.send(Msg::Refresh);
                    ctx.request_repaint();
                });
            }
            Act::EditAddress => {
                let p = self.tab().place.folder().unwrap_or("").to_string();
                self.address = Some((p, true));
            }
            Act::FocusSearch => self.want_search = true,
            Act::Everywhere(b) => {
                self.s.search_everywhere = b;
                self.start_search();
            }
            Act::Drop { paths, to, copy } => self.drop_files(paths, to, copy),
            Act::PickPicture => {
                let (tx, ctx, h) = (self.tx.clone(), self.ctx.clone(), self.hwnd);
                shell::on_shell_thread("pick", move || {
                    if let Some(p) = shell::pick_image(h) {
                        let _ = tx.send(Msg::PickedPicture(p));
                        ctx.request_repaint();
                    }
                });
            }
            Act::TakeOver(on) => {
                let r = if on { takeover::on() } else { Ok(takeover::off()) };
                self.opens_folders = takeover::is_on();
                match r {
                    Ok(()) if on => self.say("Folders now open in Rust Explorer.", false),
                    Ok(()) => self.say("Folders open in File Explorer again.", false),
                    Err(e) => self.say(format!("Windows didn't allow the change: {}", e.message()), true),
                }
            }
            Act::Network => {
                self.open_file("explorer.exe", "network");
            }
        }
        if self.tabs[self.cur].place == Place::Bin {
            self.count_bin();
        }
    }

    fn arrange_all(&mut self) {
        (0..self.tabs.len()).for_each(|i| self.arrange_tab(i));
    }

    fn open_file(&mut self, path: &str, verb: &str) {
        // Tests may only run the script they made themselves, never someone's real programs.
        if cfg!(feature = "drive") && !path.ends_with("runme.cmd") {
            return self.say("(test) would open this", false);
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        // The network view needs Windows' own window for now.
        let (verb, args) = if verb == "network" { ("", "shell:NetworkPlacesFolder") } else { (verb, "") };
        shell::open(path, verb, args, self.hwnd, move |e| {
            let _ = tx.send(Msg::Say(e, true));
            ctx.request_repaint();
        });
    }

    // ---- Every frame -------------------------------------------------------------------------

    fn check_clipboard(&mut self) {
        let s = clip::stamp();
        if s != self.clip_stamp {
            self.clip_stamp = s;
            self.can_paste = clip::has_files();
            self.clip_cut = clip::get_files(self.hwnd).filter(|f| f.1).map(|f| f.0.into_iter().collect()).unwrap_or_default();
        }
    }

    fn save_soon(&mut self) {
        self.s.tabs = if self.s.keep_tabs { self.tabs.iter().map(|t| t.place.save()).collect() } else { vec![] };
        let (size, max) = self.ctx.input(|i| (i.viewport().inner_rect.map(|r| r.size()), i.viewport().maximized.unwrap_or(false)));
        self.s.maximized = max;
        if let Some(z) = size.filter(|z| !max && z.x > 300.0 && z.y > 200.0) {
            self.s.window = [z.x.round(), z.y.round()];
        }
        if self.s != self.saved {
            let looks = |s: &Settings| {
                (s.theme.clone(), s.accent, s.tint, s.opacity.to_bits(), s.blur, s.picture.clone(), s.text_size.to_bits())
            };
            if looks(&self.s) != looks(&self.saved) {
                self.pal = Palette::new(&self.s);
                self.pal.apply(&self.ctx);
                window::set_frame(self.hwnd, self.s.blur, self.pal.dark);
                self.ctx.request_repaint();
            }
            self.saved = self.s.clone();
            self.save_at = Some(Instant::now() + Duration::from_millis(800));
        }
        if let Some(t) = self.save_at {
            let left = t.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.save_at = None;
                self.s.save();
            } else {
                self.ctx.request_repaint_after(left);
            }
        }
    }

    fn load_picture(&mut self) {
        let Some(p) = self.s.picture.clone() else {
            self.picture = None;
            return;
        };
        let key = (p, self.s.picture_blur.round() as u32);
        if self.picture_busy || self.picture.as_ref().is_some_and(|x| x.0 == key) {
            return;
        }
        self.picture_busy = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let tex = (|| {
                let r = image::ImageReader::open(&key.0).ok()?.with_guessed_format().ok()?;
                let mut i = r.decode().ok()?;
                // A blurred picture has no fine detail, so a small copy is enough (and much faster).
                let max = if key.1 > 0 { 1280 } else { 2560 };
                if i.width() > max || i.height() > max {
                    i = i.thumbnail(max, max);
                }
                let mut b = i.to_rgba8();
                if key.1 > 0 {
                    b = image::imageops::fast_blur(&b, key.1 as f32 * b.width() as f32 / 1920.0);
                }
                let c = egui::ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], &b);
                Some(ctx.load_texture("background", c, egui::TextureOptions::LINEAR_REPEAT))
            })();
            let _ = tx.send(Msg::Picture(key, tex));
            ctx.request_repaint();
        });
    }

    /// What the app thinks is going on, for tests to check.
    #[cfg(feature = "drive")]
    fn report(&mut self) {
        for a in self.driver.as_mut().map(|d| std::mem::take(&mut d.acts)).unwrap_or_default() {
            let sel: Vec<String> = self.tab().selected().into_iter().map(|e| e.path).collect();
            self.acts.push(match a.as_str() {
                "windows" => Act::WindowsMenu(sel),
                "properties" => Act::Properties(sel),
                "openwith" => Act::OpenWith,
                "share" => Act::Share,
                "restore" => Act::Restore,
                "bin" => Act::Go(Place::Bin),
                "linux" => Act::Go(Place::Linux),
                "terminal" => Act::Terminal(sel[0].clone()),
                a => panic!("unknown act {a}"),
            });
        }
        let Some(p) = self.driver.as_mut().and_then(|d| d.report.take()) else { return };
        let t = self.tab();
        let l = t.shown();
        let mut sel: Vec<_> = t.sel.iter().map(|p| name_of(p)).collect();
        sel.sort();
        let j = serde_json::json!({
            "tabs": self.tabs.iter().map(|t| t.place.save()).collect::<Vec<_>>(), "tab": self.cur, "place": t.place.save(),
            "items": t.order.iter().take(200).map(|&i| l[i as usize].name.clone()).collect::<Vec<_>>(), "count": t.order.len(),
            "selected": sel, "focus": t.focus, "search": t.search, "found": t.found.as_ref().map(|f| f.total), "took_ms": t.found.as_ref().map(|f| f.took.as_secs_f64() * 1e3),
            "toast": self.toast.as_ref().map(|t| t.text.clone()), "menu": self.menu.as_ref().map(|m| format!("{:?} {:?} {:?}", m.kind, m.at, m.size)),
            "rename": self.rename.as_ref().map(|r| r.text.clone()), "address": self.address.as_ref().map(|a| a.0.clone()), "undo": self.undo.len(),
            "view": String::from(self.view()), "pins": self.s.pins, "drag": self.drag.is_some(), "index": self.engine.status().0,
            "shared": shell::share::ASKED.load(std::sync::atomic::Ordering::Relaxed),
            "failed": if let Load::Failed(e) = &t.load { Some(e.clone()) } else { None }, "scroll": t.scroll, "bin": self.bin_count,
            "opens_folders": self.opens_folders,
        });
        let _ = std::fs::write(p, serde_json::to_string_pretty(&j).unwrap());
    }

    pub fn save_now(&mut self) {
        self.save_soon();
        self.s.save();
        self.engine.save_all();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        self.frame += 1;
        self.icons.tick();
        self.pump();
        self.check_clipboard();
        self.load_picture();
        self.draw(ui);
        let mut guard = 0;
        while !self.acts.is_empty() && guard < 8 {
            for a in std::mem::take(&mut self.acts) {
                self.act(a);
            }
            guard += 1;
        }
        #[cfg(feature = "drive")]
        self.report();
        self.save_soon();
        if self.drag.is_none() && self.ctx.input(|i| i.viewport().focused == Some(true)) {
            // Notices things copied in other programs.
            self.ctx.request_repaint_after(Duration::from_secs(2));
        }
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_now();
        shell::reveal::finish();
    }

    /// Ctrl+C, X and V mean "text" inside a text box and "files" everywhere else.
    fn raw_input_hook(&mut self, _ctx: &Context, raw: &mut egui::RawInput) {
        #[cfg(feature = "drive")]
        if let Some(d) = &mut self.driver {
            d.feed(_ctx, raw);
        }
        if !self.typing {
            return;
        }
        let mut more = vec![];
        for e in &raw.events {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = e
                && modifiers.command
                && !modifiers.alt
            {
                match key {
                    egui::Key::C => more.push(egui::Event::Copy),
                    egui::Key::X => more.push(egui::Event::Cut),
                    egui::Key::V => more.extend(clip::get_text(self.hwnd).map(|t| egui::Event::Paste(t.replace(['\r', '\n'], " ")))),
                    _ => {}
                }
            }
        }
        raw.events.extend(more);
    }
}

pub fn is_root(p: &str) -> bool {
    p.len() <= 3 && p.as_bytes().get(1) == Some(&b':')
}

fn undo_for(op: &Op) -> Option<Undo> {
    let free = |to: &str, v: &[String]| -> Vec<(String, String)> {
        // Only what lands on a free name can be undone safely; a replaced file is gone either way.
        v.iter().map(|p| (join(to, name_of(p)), p.clone())).filter(|(n, _)| std::fs::symlink_metadata(win::long_path(n)).is_err()).collect()
    };
    match op {
        Op::Rename { path, name } => Some(Undo::Relocate(vec![(join(&dir_of(path), name), path.clone())])),
        Op::Move { from, to } => Some(Undo::Relocate(free(to, from))).filter(|u| *u != Undo::Relocate(vec![])),
        Op::Copy { from, to } => Some(Undo::Remove(free(to, from).into_iter().map(|x| x.0).collect())).filter(|u| *u != Undo::Remove(vec![])),
        Op::Delete(v) => Some(Undo::Restore(v.clone())),
        Op::NewFolder { dir, name } | Op::NewFile { dir, name } => Some(Undo::Remove(vec![join(dir, name)])),
        Op::Relocate(_) => None,
    }
}

/// For places the index doesn't cover, such as network folders: read them now, then search.
fn walk_and_search(text: &str, dir: &str, hidden: bool, keep: usize) -> index::Results {
    let t = Instant::now();
    let n = std::sync::atomic::AtomicU64::new(0);
    let ix = index::scan::scan(dir, 0, 8, false, &n);
    let mut r = index::search_one(&ix, text, hidden, keep);
    r.took = t.elapsed();
    r
}

fn watch_drives(tx: Sender<Msg>, ctx: Context, engine: Arc<Engine>) {
    let mut last: Vec<DriveInfo> = vec![];
    let mut mask = 0;
    let mut tick = 0u32;
    loop {
        let now = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        if now != mask || tick % 10 == 0 {
            mask = now;
            let d = win::drives();
            if d != last {
                engine.sync_drives(&d);
                last = d.clone();
                if tx.send(Msg::Drives(d)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
        tick += 1;
        std::thread::sleep(Duration::from_secs(2));
    }
}

pub(crate) fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
