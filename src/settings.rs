//! Everything the person can change, saved as readable JSON.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Rgb = [u8; 3];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Blur {
    None,
    Acrylic,
    Mica,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    Fill,
    Whole,
    Tile,
}

/// How the items in a folder look. Saved by name, or as a number for an icon size without one.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(from = "String", into = "String")]
pub enum View {
    /// The size of the icons.
    Icons(u16),
    List,
    Details,
    Tiles,
}

impl View {
    pub const LARGE: View = View::Icons(92);
    /// What the menu offers: how it is saved, what the menu calls it.
    pub const NAMED: [(View, &'static str, &'static str); 6] = [
        (View::Icons(192), "ExtraLarge", "Extra large icons"),
        (View::LARGE, "Large", "Large icons"),
        (View::Icons(52), "Medium", "Medium icons"),
        (View::List, "List", "List"),
        (View::Details, "Details", "Details"),
        (View::Tiles, "Tiles", "Tiles"),
    ];
    /// What Ctrl + wheel goes through.
    pub const STEPS: [View; 11] = [
        View::Icons(192), View::Icons(160), View::Icons(132), View::Icons(110), View::Icons(92), View::Icons(76), View::Icons(64), View::Icons(52),
        View::List, View::Details, View::Tiles,
    ];

    /// One step bigger or smaller. Stays where it is at either end.
    pub fn step(self, bigger: bool) -> View {
        let at = Self::STEPS.iter().position(|s| match (s, self) {
            (View::Icons(a), View::Icons(b)) => *a <= b,
            _ => *s == self,
        });
        let at = at.unwrap_or(0);
        Self::STEPS[if bigger { at.saturating_sub(1) } else { (at + 1).min(Self::STEPS.len() - 1) }]
    }

    /// The closest one the menu has a name for.
    pub fn nearest(self) -> View {
        match self {
            View::Icons(n) if n >= 142 => View::Icons(192),
            View::Icons(n) if n >= 72 => View::LARGE,
            View::Icons(_) => View::Icons(52),
            v => v,
        }
    }
}

impl From<String> for View {
    fn from(s: String) -> View {
        let named = View::NAMED.iter().find(|n| n.1 == s).map(|n| n.0);
        named.or_else(|| s.parse().ok().map(|n: u16| View::Icons(n.clamp(52, 192)))).unwrap_or(View::LARGE)
    }
}

impl From<View> for String {
    fn from(v: View) -> String {
        match (View::NAMED.iter().find(|n| n.0 == v), v) {
            (Some(n), _) => n.1.into(),
            (None, View::Icons(n)) => n.to_string(),
            (None, _) => unreachable!("every other view has a name"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum SortBy {
    Name,
    Date,
    Type,
    Size,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    /// `None` uses the theme's own colour.
    pub accent: Option<Rgb>,
    pub tint: Option<Rgb>,
    /// 1.0 is solid.
    pub opacity: f32,
    pub blur: Blur,
    pub picture: Option<String>,
    pub picture_dim: f32,
    pub picture_blur: f32,
    pub picture_fit: Fit,
    pub text_size: f32,
    pub compact: bool,

    pub folder_color: Rgb,
    /// By full path.
    pub folder_colors: BTreeMap<String, Rgb>,
    pub pins: Vec<String>,
    /// Drive letter to the name shown in the app only.
    pub nicknames: BTreeMap<String, String>,
    pub closed_groups: Vec<String>,

    /// For folders without a look of their own.
    pub view: View,
    /// Folders that were given their own look, by full path in small letters.
    pub folder_views: BTreeMap<String, View>,
    pub sort: SortBy,
    pub sort_down: bool,
    pub show_hidden: bool,
    pub show_ext: bool,
    pub details_pane: bool,
    pub sidebar: f32,
    pub columns: [f32; 4],
    pub search_everywhere: bool,

    /// Off unless asked for: the app starts in Home. (Version 0.1.0 had `reopen_tabs`, which was on for everyone.)
    pub keep_tabs: bool,
    pub tabs: Vec<String>,
    pub window: [f32; 2],
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "Windows dark".into(),
            accent: None,
            tint: None,
            opacity: 0.86,
            blur: Blur::Acrylic,
            picture: None,
            picture_dim: 0.55,
            picture_blur: 0.0,
            picture_fit: Fit::Fill,
            text_size: 1.0,
            compact: false,
            folder_color: [255, 196, 66],
            folder_colors: BTreeMap::new(),
            pins: vec![],
            nicknames: BTreeMap::new(),
            closed_groups: vec!["More".into()],
            view: View::LARGE,
            folder_views: BTreeMap::new(),
            sort: SortBy::Name,
            sort_down: false,
            show_hidden: false,
            show_ext: true,
            details_pane: false,
            sidebar: 216.0,
            columns: [150.0, 140.0, 90.0, 260.0],
            search_everywhere: false,
            keep_tabs: false,
            tabs: vec![],
            window: [1180.0, 760.0],
            maximized: false,
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("RUST_EXPLORER_DATA") {
        return d.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("RustExplorer")
}

impl Settings {
    pub fn load() -> Settings {
        let f = data_dir().join("settings.json");
        let Ok(text) = std::fs::read_to_string(&f) else { return Settings::default() };
        match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s.sane(),
            Err(_) => {
                // Keep the unreadable file so nothing is lost, and start fresh.
                let _ = std::fs::rename(&f, f.with_extension("broken.json"));
                Settings::default()
            }
        }
    }

    /// Keeps hand-edited values within limits that leave the window usable.
    pub fn sane(mut self) -> Settings {
        let fix = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.opacity = fix(self.opacity, 0.2, 1.0, 0.86);
        self.picture_dim = fix(self.picture_dim, 0.0, 0.95, 0.55);
        self.picture_blur = fix(self.picture_blur, 0.0, 40.0, 0.0);
        self.text_size = fix(self.text_size, 0.8, 1.5, 1.0);
        self.sidebar = fix(self.sidebar, 150.0, 420.0, 216.0);
        self.window = [fix(self.window[0], 640.0, 8000.0, 1180.0), fix(self.window[1], 420.0, 8000.0, 760.0)];
        for c in &mut self.columns {
            *c = fix(*c, 50.0, 1200.0, 140.0);
        }
        self
    }

    /// Colours, looks and pins stay with a folder that was renamed or moved, and with the folders inside it.
    pub fn follow(&mut self, from: &str, to: &str) {
        fn shift<T>(m: &mut BTreeMap<String, T>, from: &str, to: &str) {
            let inside = format!("{from}\\");
            let old: Vec<String> = m.keys().filter(|k| *k == from || k.starts_with(&inside)).cloned().collect();
            for k in old {
                if let Some(v) = m.remove(&k) {
                    m.insert(format!("{to}{}", &k[from.len()..]), v);
                }
            }
        }
        let (a, b) = (from.to_lowercase(), to.to_lowercase());
        shift(&mut self.folder_colors, &a, &b);
        shift(&mut self.folder_views, &a, &b);
        self.pins.iter_mut().filter(|p| p.to_lowercase() == a).for_each(|p| *p = to.to_string());
    }

    pub fn save(&self) {
        let d = data_dir();
        let _ = std::fs::create_dir_all(&d);
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let tmp = d.join("settings.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(tmp, d.join("settings.json"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_and_odd_files_still_load() {
        let s: Settings = serde_json::from_str(r#"{"theme":"Rust","opacity":0.0,"unknown":1}"#).unwrap();
        let s = s.sane();
        assert_eq!(s.theme, "Rust");
        assert_eq!(s.opacity, 0.2, "the window must never become invisible");
        assert_eq!(s.view, View::LARGE);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, again);
    }

    #[test]
    fn looks_are_saved_and_step_evenly() {
        let s: Settings = serde_json::from_str(r#"{"view":"Medium","folder_views":{"c:\\a":"110","c:\\b":"Tiles","c:\\c":"9999","c:\\d":"?"}}"#).unwrap();
        assert_eq!(s.view, View::Icons(52));
        assert_eq!(s.folder_views.values().copied().collect::<Vec<_>>(), [View::Icons(110), View::Tiles, View::Icons(192), View::LARGE]);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, again);
        let mut v = View::STEPS[0];
        for next in &View::STEPS[1..] {
            assert_eq!(v.step(false), *next);
            assert_eq!(next.step(true), v);
            v = *next;
        }
        assert_eq!((v.step(false), View::STEPS[0].step(true)), (v, View::STEPS[0]));
        assert!(View::NAMED.iter().all(|n| n.0.nearest() == n.0 && View::STEPS.contains(&n.0)));
    }

    #[test]
    fn looks_follow_a_renamed_folder() {
        let mut s = Settings { pins: vec!["C:\\Old".into()], ..Default::default() };
        for k in ["c:\\old", "c:\\old\\in", "c:\\older"] {
            s.folder_views.insert(k.into(), View::List);
        }
        s.follow("C:\\Old", "C:\\New");
        assert_eq!(s.folder_views.keys().collect::<Vec<_>>(), ["c:\\new", "c:\\new\\in", "c:\\older"]);
        assert_eq!(s.pins, ["C:\\New"]);
    }
}
