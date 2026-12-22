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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum View {
    ExtraLarge,
    Large,
    Medium,
    List,
    Details,
    Tiles,
}

impl View {
    pub const ALL: [View; 6] = [View::ExtraLarge, View::Large, View::Medium, View::List, View::Details, View::Tiles];
    pub fn label(self) -> &'static str {
        match self {
            View::ExtraLarge => "Extra large icons",
            View::Large => "Large icons",
            View::Medium => "Medium icons",
            View::List => "List",
            View::Details => "Details",
            View::Tiles => "Tiles",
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

    pub view: View,
    pub sort: SortBy,
    pub sort_down: bool,
    pub show_hidden: bool,
    pub show_ext: bool,
    pub details_pane: bool,
    pub sidebar: f32,
    pub columns: [f32; 4],
    pub search_everywhere: bool,

    pub reopen_tabs: bool,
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
            view: View::Large,
            sort: SortBy::Name,
            sort_down: false,
            show_hidden: false,
            show_ext: true,
            details_pane: false,
            sidebar: 216.0,
            columns: [150.0, 140.0, 90.0, 260.0],
            search_everywhere: false,
            reopen_tabs: true,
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
        assert_eq!(s.view, View::Large);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, again);
    }
}
