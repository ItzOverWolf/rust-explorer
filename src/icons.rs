//! Icons: our own colourable folders and code files, plus Windows' icons and thumbnails for the rest.
use crate::kinds::ext_of;
use crate::settings::Rgb;
use crate::shell::image::{Pixels, Want, load, stock};
use crate::shell::on_shell_thread;
use crate::theme::{luma, mix};
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2};
use resvg::{tiny_skia, usvg};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use windows::Win32::UI::Shell::{SHSTOCKICONID, SIID_DRIVECD, SIID_DRIVEFIXED, SIID_DRIVENET, SIID_DRIVEREMOVE, SIID_RECYCLER, SIID_RECYCLERFULL};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mark {
    None,
    Download,
    Lines,
    Picture,
    Play,
    Screen,
    Code,
    Note,
    Game,
    Branch,
    Gear,
    Box,
    House,
    Camera,
    Person,
    Check,
    Bolt,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stock {
    Drive,
    Usb,
    NetDrive,
    Disc,
    Bin,
    BinFull,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Folder(Rgb, Mark),
    /// Index into `CODE`.
    Code(usize),
    Archive,
    Blank,
    Linux,
    Stock(Stock),
    /// One Windows icon shared by every file of a type.
    Ext(String),
    /// A file with an icon of its own, like a program.
    File(String),
    Thumb(String, u64),
}

/// Extension, letters on the badge, badge colour.
pub const CODE: &[(&str, &str, Rgb)] = &[
    ("docx", "DOC", [34, 98, 190]),
    ("doc", "DOC", [34, 98, 190]),
    ("odt", "DOC", [34, 98, 190]),
    ("xlsx", "XLS", [24, 122, 72]),
    ("xls", "XLS", [24, 122, 72]),
    ("xlsm", "XLS", [24, 122, 72]),
    ("ods", "XLS", [24, 122, 72]),
    ("csv", "CSV", [24, 122, 72]),
    ("pptx", "PPT", [205, 72, 38]),
    ("ppt", "PPT", [205, 72, 38]),
    ("odp", "PPT", [205, 72, 38]),
    ("pdf", "PDF", [206, 40, 40]),
    ("rs", "RS", [214, 96, 38]),
    ("py", "PY", [55, 118, 171]),
    ("ipynb", "NB", [243, 118, 38]),
    ("js", "JS", [240, 200, 40]),
    ("mjs", "JS", [240, 200, 40]),
    ("cjs", "JS", [240, 200, 40]),
    ("ts", "TS", [49, 120, 198]),
    ("jsx", "JSX", [20, 158, 202]),
    ("tsx", "TSX", [20, 158, 202]),
    ("html", "&lt;/&gt;", [227, 79, 38]),
    ("htm", "&lt;/&gt;", [227, 79, 38]),
    ("css", "CSS", [124, 77, 208]),
    ("scss", "SCSS", [205, 103, 153]),
    ("sass", "SASS", [205, 103, 153]),
    ("less", "LESS", [44, 82, 140]),
    ("json", "{ }", [203, 152, 28]),
    ("jsonc", "{ }", [203, 152, 28]),
    ("yaml", "YML", [170, 60, 70]),
    ("yml", "YML", [170, 60, 70]),
    ("toml", "TOML", [156, 66, 33]),
    ("xml", "XML", [90, 130, 60]),
    ("sql", "SQL", [70, 120, 160]),
    ("sh", "SH", [60, 150, 70]),
    ("bash", "SH", [60, 150, 70]),
    ("ps1", "PS", [36, 114, 200]),
    ("psm1", "PS", [36, 114, 200]),
    ("bat", "BAT", [92, 102, 116]),
    ("cmd", "CMD", [92, 102, 116]),
    ("c", "C", [85, 110, 170]),
    ("h", "H", [130, 90, 170]),
    ("cpp", "C++", [0, 89, 156]),
    ("cc", "C++", [0, 89, 156]),
    ("hpp", "H++", [130, 90, 170]),
    ("cs", "C#", [104, 33, 122]),
    ("java", "JAVA", [200, 90, 30]),
    ("kt", "KT", [150, 90, 240]),
    ("kts", "KT", [150, 90, 240]),
    ("go", "GO", [0, 160, 200]),
    ("rb", "RB", [190, 40, 40]),
    ("php", "PHP", [119, 123, 180]),
    ("swift", "SW", [240, 81, 56]),
    ("dart", "DART", [2, 125, 180]),
    ("lua", "LUA", [40, 60, 160]),
    ("vue", "VUE", [65, 184, 131]),
    ("svelte", "SV", [255, 62, 0]),
    ("astro", "AS", [188, 82, 238]),
    ("zig", "ZIG", [236, 145, 28]),
    ("asm", "ASM", [110, 110, 110]),
    ("r", "R", [39, 109, 195]),
    ("jl", "JL", [149, 88, 178]),
    ("ex", "EX", [110, 74, 126]),
    ("exs", "EX", [110, 74, 126]),
    ("hs", "HS", [94, 80, 134]),
    ("scala", "SC", [220, 50, 47]),
    ("pl", "PL", [57, 69, 126]),
    ("gradle", "GRDL", [2, 48, 58]),
    ("cmake", "MAKE", [6, 79, 140]),
    ("ini", "INI", [120, 130, 140]),
    ("cfg", "CFG", [120, 130, 140]),
    ("conf", "CFG", [120, 130, 140]),
    ("env", "ENV", [190, 160, 40]),
    ("lock", "LOCK", [120, 130, 140]),
    ("gitignore", "GIT", [240, 80, 50]),
    ("gitattributes", "GIT", [240, 80, 50]),
    ("dockerfile", "DKR", [36, 150, 237]),
    ("wgsl", "GPU", [0, 130, 110]),
    ("glsl", "GPU", [0, 130, 110]),
    ("hlsl", "GPU", [0, 130, 110]),
    ("mcfunction", "MC", [90, 150, 60]),
    ("mcmeta", "MC", [90, 150, 60]),
    ("vb", "VB", [104, 33, 122]),
    ("fs", "F#", [55, 139, 186]),
    ("gd", "GD", [71, 140, 191]),
    ("md", "MD", [84, 110, 140]),
];

pub fn code_index(name: &str) -> Option<usize> {
    let low = name.to_ascii_lowercase();
    let ext = match low.as_str() {
        "dockerfile" => "dockerfile",
        "makefile" | "cmakelists.txt" => "cmake",
        ".gitignore" | ".gitattributes" | ".gitmodules" => "gitignore",
        ".env" => "env",
        _ => ext_of(&low),
    };
    CODE.iter().position(|c| c.0 == ext)
}

/// Picks a symbol for well-known folder names, so projects are easy to read at a glance.
pub fn mark_for(name: &str) -> Mark {
    match name.to_ascii_lowercase().as_str() {
        "src" | "source" | "code" | "developer" | "development" | "dev" | "projects" | "repos" | "scripts" | "lib" | "app"
        | "components" => Mark::Code,
        ".git" | ".github" => Mark::Branch,
        "node_modules" | "vendor" | "packages" | "crates" | "applications" | "apps" | "programs" | "program files"
        | "program files (x86)" => Mark::Box,
        "target" | "build" | "dist" | "out" | "bin" | "config" | ".config" | ".vscode" | "settings" | "windows" => Mark::Gear,
        "docs" | "documentation" | "notes" => Mark::Lines,
        "test" | "tests" => Mark::Check,
        "assets" | "images" | "img" | "textures" | "wallpapers" | "photos" => Mark::Picture,
        "screenshots" | "captures" => Mark::Camera,
        "games" | "gaming" | "minecraft" | ".minecraft" | "steamlibrary" => Mark::Game,
        "youtube" | "movies" | "recordings" | "videos" | "clips" => Mark::Play,
        "sounds" | "audio" | "music" => Mark::Note,
        "downloads" => Mark::Download,
        "mods" | "plugins" => Mark::Bolt,
        "users" => Mark::Person,
        _ => Mark::None,
    }
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

pub fn folder_svg(c: Rgb, mark: Mark) -> String {
    let (back, top, low) = (mix(c, [70, 40, 0], 0.22), mix(c, [255; 3], 0.34), c);
    let ink = if luma(c) > 0.6 { hex(mix(c, [60, 30, 0], 0.62)) } else { "#ffffff".into() };
    let line = |d: &str| format!(r#"<path d="{d}" fill="none" stroke="{ink}" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" opacity=".92"/>"#);
    let fill = |d: &str| format!(r#"<path d="{d}" fill="{ink}" opacity=".92"/>"#);
    let m = match mark {
        Mark::None => String::new(),
        Mark::Download => line("M32 27v13m-6-6l6 6 6-6M24 47h16"),
        Mark::Lines => line("M22 30h20M22 38h20M22 46h12"),
        Mark::Picture => fill("M18 49l10-14 7 8 4-4 7 10z") + &format!(r#"<circle cx="41" cy="31" r="3.4" fill="{ink}" opacity=".92"/>"#),
        Mark::Play => fill("M26 28.5c0-1.6 1.7-2.5 3-1.7l13.5 8.5c1.200.8 1.200 2.600 0 3.400L29 47.200c-1.300.8-3-.1-3-1.700z"),
        Mark::Screen => line("M21 27.500h22a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H21a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2zM26 48.500h12"),
        Mark::Code => line("M26 30l-8 8 8 8M38 30l8 8-8 8M34.500 28l-5 20"),
        Mark::Note => line("M28 46V29l13-3v17") + &format!(r#"<circle cx="25" cy="46" r="3.800" fill="{ink}"/><circle cx="38" cy="43" r="3.800" fill="{ink}"/>"#),
        Mark::Game => line("M24 29h16a7 7 0 0 1 7 7v4a6 6 0 0 1-11 3h-8a6 6 0 0 1-11-3v-4a7 7 0 0 1 7-7zM25.500 33v5M23 35.500h5") + &format!(r#"<circle cx="39" cy="35.500" r="2" fill="{ink}"/>"#),
        Mark::Branch => line("M25 31v14M25 41c0-5 14-2 14-8") + &format!(r#"<circle cx="25" cy="28.500" r="3.600" fill="{ink}"/><circle cx="25" cy="47.500" r="3.600" fill="{ink}"/><circle cx="39" cy="31" r="3.600" fill="{ink}"/>"#),
        Mark::Gear => line("M32 26l10 6v12l-10 6-10-6V32z") + &format!(r#"<circle cx="32" cy="38" r="3.800" fill="{ink}"/>"#),
        Mark::Box => line("M32 26l11 5.500v13L32 50l-11-5.500v-13zM21.500 32L32 37.500 42.500 32M32 38v11.500"),
        Mark::House => line("M20 38l12-11 12 11M23.500 36v12h17V36"),
        Mark::Camera => line("M21 31h5l2-3.500h8l2 3.500h5a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H21a2 2 0 0 1-2-2V33a2 2 0 0 1 2-2z") + &format!(r#"<circle cx="32" cy="38.500" r="4" fill="{ink}"/>"#),
        Mark::Person => format!(r#"<circle cx="32" cy="32" r="5.500" fill="{ink}" opacity=".92"/>"#) + &fill("M21 49c0-6 5-9.500 11-9.500S43 43 43 49z"),
        Mark::Check => line("M22 38.500l7 7 14-15"),
        Mark::Bolt => fill("M34.500 25L22 40h8.500L28 51l14-16h-9z"),
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs>
<linearGradient id="f" x1="0" y1="0" x2=".25" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>
<path d="M5 15a5 5 0 0 1 5-5h13.600a5 5 0 0 1 3.500 1.500L31 15.300H54a5 5 0 0 1 5 5V46H5z" fill="{}"/>
<path d="M5 24.500a4 4 0 0 1 4-4h16.200a6 6 0 0 0 3.900-1.500l2-1.700a6 6 0 0 1 3.900-1.500H54a5 5 0 0 1 5 5V50a5 5 0 0 1-5 5H10a5 5 0 0 1-5-5z" fill="url(#f)"/>
<path d="M5.600 24.500a3.400 3.400 0 0 1 3.400-3.400h16.200a6.600 6.600 0 0 0 4.300-1.600l2-1.700a5.400 5.400 0 0 1 3.500-1.400H54a4.400 4.400 0 0 1 4.400 4.400" fill="none" stroke="#fff" stroke-opacity=".38" stroke-width="1.200"/>
{m}</svg>"##,
        hex(top), hex(low), hex(back)
    )
}

pub fn code_svg(label: &str, c: Rgb, px: u32) -> String {
    let ink = if luma(c) > 0.62 { "#1d1d1d" } else { "#ffffff" };
    let n = label.replace("&lt;", "<").replace("&gt;", ">").chars().count();
    if px < 30 {
        // Too small for a page and letters: the badge becomes the whole icon.
        let size = [0.0, 40.0, 34.0, 25.0, 19.0][n.min(4)];
        return format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="5" y="7" width="54" height="50" rx="11" fill="{}"/>
<text x="32" y="{}" font-family="Segoe UI" font-weight="700" font-size="{size}" text-anchor="middle" fill="{ink}">{label}</text></svg>"##,
            hex(c), 32.0 + size * 0.36
        );
    }
    let size = [0.0, 20.0, 18.0, 15.0, 12.5][n.min(4)];
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#e6e9ee"/></linearGradient></defs>
<path d="M12 8a4 4 0 0 1 4-4h22l14 14v38a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z" fill="url(#p)" stroke="#000" stroke-opacity=".14"/>
<path d="M38 4l14 14H41a3 3 0 0 1-3-3z" fill="#c3cad4"/>
<path d="M19 15h12M19 22h19M19 29h15" stroke="{0}" stroke-opacity=".5" stroke-width="2.600" stroke-linecap="round"/>
<rect x="7" y="35" width="50" height="20" rx="5" fill="{0}"/>
<text x="32" y="{1}" font-family="Segoe UI" font-weight="700" font-size="{size}" text-anchor="middle" fill="{ink}">{label}</text></svg>"##,
        hex(c), 45.0 + size * 0.36
    )
}

const ARCHIVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffd978"/><stop offset="1" stop-color="#f2ab33"/></linearGradient></defs>
<path d="M8 14a6 6 0 0 1 6-6h36a6 6 0 0 1 6 6v36a6 6 0 0 1-6 6H14a6 6 0 0 1-6-6z" fill="url(#a)"/>
<path d="M32 8v26" stroke="#7a5312" stroke-width="7"/><path d="M32 9v25" stroke="#ffe9b5" stroke-width="7" stroke-dasharray="3 3"/>
<rect x="25" y="33" width="14" height="16" rx="3.500" fill="#5f6b7a"/><rect x="29" y="40" width="6" height="6" rx="1.500" fill="#dfe5ec"/></svg>"##;

const BLANK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M12 8a4 4 0 0 1 4-4h22l14 14v38a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z" fill="#eef1f5" stroke="#000" stroke-opacity=".14"/><path d="M38 4l14 14H41a3 3 0 0 1-3-3z" fill="#c3cad4"/></svg>"##;

const LINUX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="5" y="9" width="54" height="46" rx="8" fill="#2b2f36"/><path d="M5 17a8 8 0 0 1 8-8h38a8 8 0 0 1 8 8v3H5z" fill="#f0a33a"/><path d="M15 30l8 7-8 7M28 45h14" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

/// The app's own icon: File Explorer's shape, leaning orange.
pub const APP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs>
<linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ee8a1c"/><stop offset="1" stop-color="#d96f10"/></linearGradient>
<linearGradient id="f" x1="0" y1="0" x2=".3" y2="1"><stop offset="0" stop-color="#ffc766"/><stop offset="1" stop-color="#fb9a2e"/></linearGradient>
<linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2f9bea"/><stop offset="1" stop-color="#0f62b8"/></linearGradient></defs>
<path d="M3 12.500A4.500 4.500 0 0 1 7.500 8h15.200a5 5 0 0 1 3.500 1.500l3.800 3.800H56.500A4.500 4.500 0 0 1 61 17.800V44H3z" fill="url(#b)"/>
<path d="M3 21.500A3.500 3.500 0 0 1 6.500 18h50.700A3.800 3.800 0 0 1 61 21.800V52a4.500 4.500 0 0 1-4.500 4.500h-49A4.500 4.500 0 0 1 3 52z" fill="url(#f)"/>
<path d="M12 44.500a6.500 6.500 0 0 1 6.500-6.500h27a6.500 6.500 0 0 1 6.500 6.500v12H12z" fill="url(#t)"/>
<rect x="21" y="46.500" width="22" height="5.600" rx="2.800" fill="#0a4c93"/></svg>"##;

pub struct Svg {
    opts: usvg::Options,
    fonts: usvg::FontdbResolver,
}

impl Default for Svg {
    fn default() -> Self {
        let fonts = usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            if let Ok(b) = std::fs::read(format!("{dir}\\Fonts\\segoeuib.ttf")) {
                db.load_font_data(b);
            }
            db
        });
        Svg { opts: usvg::Options::default(), fonts }
    }
}

impl Svg {
    /// Returns premultiplied RGBA.
    pub fn render(&self, svg: &str, px: u32) -> Option<Vec<u8>> {
        let t = usvg::Tree::from_str(svg, &self.opts, &usvg::Resolvers { font: &self.fonts, ..Default::default() }).ok()?;
        let mut m = tiny_skia::Pixmap::new(px, px)?;
        let k = px as f32 / t.size().width();
        resvg::render(&t, tiny_skia::Transform::from_scale(k, k), &mut m.as_mut());
        Some(m.data().to_vec())
    }
}

struct Slot {
    tex: Option<TextureHandle>,
    used: u64,
}

type Job = (Key, u32);

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
}

pub struct Icons {
    ctx: egui::Context,
    svg: Svg,
    slots: HashMap<Job, Slot>,
    waiting: HashSet<Job>,
    queue: Arc<(Mutex<Queue>, Condvar)>,
    done: Receiver<(Job, Option<Pixels>)>,
    frame: u64,
}

const SIZES: [u32; 9] = [16, 20, 24, 32, 48, 64, 96, 160, 256];
const KEEP: usize = 1400;

impl Icons {
    pub fn new(ctx: &egui::Context) -> Icons {
        let queue: Arc<(Mutex<Queue>, Condvar)> = Arc::default();
        let (tx, done) = channel();
        for _ in 0..4 {
            let (q, tx, ctx): (_, Sender<_>, _) = (queue.clone(), tx.clone(), ctx.clone());
            on_shell_thread("pictures", move || {
                loop {
                    let job = {
                        let mut g = q.0.lock().unwrap();
                        loop {
                            // Newest first: that is what is on screen right now.
                            match g.jobs.pop_back() {
                                Some(j) => break j,
                                None => g = q.1.wait(g).unwrap(),
                            }
                        }
                    };
                    let px = job.1;
                    let r = match &job.0 {
                        Key::Thumb(p, _) => load(p, px, Want::Thumbnail),
                        Key::File(p) => load(p, px, Want::Icon),
                        Key::Ext(p) => load(p, px, Want::Icon),
                        Key::Stock(s) => stock(stock_id(*s), px),
                        _ => None,
                    };
                    if tx.send((job, r)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Icons { ctx: ctx.clone(), svg: Svg::default(), slots: HashMap::new(), waiting: HashSet::new(), queue, done, frame: 0 }
    }

    /// Call once per frame.
    pub fn tick(&mut self) {
        self.frame += 1;
        while let Ok((mut job, px)) = self.done.try_recv() {
            self.waiting.remove(&job);
            if let Key::Ext(p) = &job.0 {
                job.0 = Key::Ext(ext_of(p).to_ascii_lowercase());
                self.waiting.remove(&job);
            }
            let tex = px.map(|p| self.texture(&job, p.w, p.h, &p.rgba));
            self.slots.insert(job, Slot { tex, used: self.frame });
        }
        if self.slots.len() > KEEP && self.frame % 64 == 0 {
            let mut ages: Vec<u64> = self.slots.values().map(|s| s.used).collect();
            ages.sort_unstable();
            let cut = ages[self.slots.len() - KEEP * 3 / 4];
            let now = self.frame;
            self.slots.retain(|_, s| s.used >= cut || s.used + 2 >= now);
        }
    }

    pub fn loaded(&self) -> usize {
        self.slots.len()
    }

    fn texture(&self, job: &Job, w: usize, h: usize, rgba: &[u8]) -> TextureHandle {
        let img = ColorImage::from_rgba_premultiplied([w, h], rgba);
        self.ctx.load_texture(format!("{:?}", job.1), img, TextureOptions::LINEAR)
    }

    /// `sample` is a real file, needed to ask Windows for the icon of its type.
    fn get(&mut self, key: &Key, size: f32, sample: Option<&str>) -> Option<&TextureHandle> {
        let want = (size * self.ctx.pixels_per_point()).round() as u32;
        let ours = matches!(key, Key::Folder(..) | Key::Code(_) | Key::Archive | Key::Blank | Key::Linux);
        let px = if ours { want.clamp(8, 512) } else { SIZES.iter().copied().find(|&s| s >= want).unwrap_or(256) };
        let job = (key.clone(), px);
        if !self.slots.contains_key(&job) {
            if ours {
                let svg = match key {
                    Key::Folder(c, m) => folder_svg(*c, *m),
                    Key::Code(i) => code_svg(CODE[*i].1, CODE[*i].2, px),
                    Key::Archive => ARCHIVE.into(),
                    Key::Linux => LINUX.into(),
                    _ => BLANK.into(),
                };
                let tex = self.svg.render(&svg, px).map(|d| self.texture(&job, px as usize, px as usize, &d));
                self.slots.insert(job.clone(), Slot { tex, used: self.frame });
            } else if !self.waiting.contains(&job) {
                self.waiting.insert(job.clone());
                let mut send = job.clone();
                if let (Key::Ext(_), Some(s)) = (key, sample) {
                    send.0 = Key::Ext(s.to_string());
                    self.waiting.insert(send.clone());
                }
                let dropped = {
                    let mut g = self.queue.0.lock().unwrap();
                    g.jobs.push_back(send);
                    // Scrolled past long ago: forget it, it will be asked for again if needed.
                    if g.jobs.len() > 400 { g.jobs.pop_front() } else { None }
                };
                if let Some(d) = dropped {
                    self.waiting.remove(&d);
                    if let Key::Ext(p) = &d.0 {
                        self.waiting.remove(&(Key::Ext(ext_of(p).to_ascii_lowercase()), d.1));
                    }
                }
                self.queue.1.notify_one();
            }
        }
        let frame = self.frame;
        let s = self.slots.get_mut(&job)?;
        s.used = frame;
        s.tex.as_ref()
    }

    /// Draws the first of `keys` that is ready, fitted inside `r`. Returns where it landed.
    pub fn paint(&mut self, p: &egui::Painter, r: Rect, keys: &[Key], sample: Option<&str>, fade: f32) -> Rect {
        let tint = Color32::WHITE.gamma_multiply(fade);
        let ppp = self.ctx.pixels_per_point().max(1.0);
        for k in keys.iter().chain([&Key::Blank]) {
            if let Some(t) = self.get(k, r.width().max(r.height()), sample) {
                let z = t.resolution_vec2();
                let k2 = (r.width() / z.x).min(r.height() / z.y);
                // Never blow a tiny picture up into a blur.
                let k2 = if matches!(k, Key::Thumb(..)) { k2.min(1.5 / ppp).max(k2.min(1.0)) } else { k2 };
                let size: Vec2 = z * k2;
                let snap = |v: f32| (v * ppp).round() / ppp;
                let min: Pos2 = pos2(snap(r.center().x - size.x / 2.0), snap(r.center().y - size.y / 2.0));
                let out = Rect::from_min_size(min, size);
                p.image(t.id(), out, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                return out;
            }
        }
        r
    }
}

fn stock_id(s: Stock) -> SHSTOCKICONID {
    match s {
        Stock::Drive => SIID_DRIVEFIXED,
        Stock::Usb => SIID_DRIVEREMOVE,
        Stock::NetDrive => SIID_DRIVENET,
        Stock::Disc => SIID_DRIVECD,
        Stock::Bin => SIID_RECYCLER,
        Stock::BinFull => SIID_RECYCLERFULL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_draws() {
        let s = Svg::default();
        let solid = |svg: &str, px| s.render(svg, px).expect("valid drawing").chunks_exact(4).filter(|p| p[3] > 200).count();
        for m in [Mark::None, Mark::Download, Mark::Lines, Mark::Picture, Mark::Play, Mark::Screen, Mark::Code, Mark::Note, Mark::Game,
            Mark::Branch, Mark::Gear, Mark::Box, Mark::House, Mark::Camera, Mark::Person, Mark::Check, Mark::Bolt] {
            assert!(solid(&folder_svg([255, 196, 66], m), 48) > 1000, "{m:?}");
        }
        for (e, l, c) in CODE {
            assert!(solid(&code_svg(l, *c, 48), 48) > 900 && solid(&code_svg(l, *c, 20), 20) > 200, "{e}");
        }
        for x in [ARCHIVE, BLANK, LINUX, APP] {
            assert!(solid(x, 64) > 1500);
        }
    }
}
