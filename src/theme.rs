//! Colours and fonts.
use crate::settings::{Rgb, Settings};
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke};
use std::sync::Arc;

pub struct Theme {
    pub name: &'static str,
    pub dark: bool,
    pub back: Rgb,
    pub accent: Rgb,
}

pub const THEMES: [Theme; 8] = [
    Theme { name: "Windows dark", dark: true, back: [25, 25, 25], accent: [76, 194, 255] },
    Theme { name: "Windows light", dark: false, back: [247, 247, 247], accent: [0, 95, 184] },
    Theme { name: "Rust", dark: true, back: [31, 22, 17], accent: [247, 134, 58] },
    Theme { name: "Midnight", dark: true, back: [14, 18, 33], accent: [129, 152, 255] },
    Theme { name: "Evergreen", dark: true, back: [14, 26, 21], accent: [74, 208, 140] },
    Theme { name: "Rosewood", dark: true, back: [31, 17, 24], accent: [255, 122, 162] },
    Theme { name: "Pure black", dark: true, back: [0, 0, 0], accent: [76, 194, 255] },
    Theme { name: "Sand", dark: false, back: [246, 240, 230], accent: [178, 92, 26] },
];

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub back: Color32,
    pub popup: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub line: Color32,
    pub hover: Color32,
    pub press: Color32,
    pub field: Color32,
    pub strip: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub select: Color32,
    pub select_hover: Color32,
    pub danger: Color32,
    pub scale: f32,
}

pub fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// How bright a colour looks, 0 to 1.
pub fn luma(c: Rgb) -> f32 {
    (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) / 255.0
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn current(s: &Settings) -> &'static Theme {
    THEMES.iter().find(|t| t.name == s.theme).unwrap_or(&THEMES[0])
}

impl Palette {
    pub fn new(s: &Settings) -> Palette {
        let t = current(s);
        let back = s.tint.unwrap_or(t.back);
        let accent = s.accent.unwrap_or(t.accent);
        // A custom window colour decides for itself whether text should be light or dark.
        let dark = if s.tint.is_some() { luma(back) < 0.5 } else { t.dark };
        let ink = if dark { [255; 3] } else { [0; 3] };
        let over = |a: f32| alpha(rgb(ink), a);
        // Keep text readable when a picture or the desktop shows through.
        let see = if s.picture.is_some() || s.opacity < 0.7 { 0.12 } else { 0.0 };
        Palette {
            dark,
            back: rgb(back),
            popup: rgb(mix(back, ink, if dark { 0.09 } else { 0.0 })),
            text: over(if dark { 1.0 } else { 0.9 }),
            dim: over(0.66 + see),
            faint: over(0.42 + see),
            line: over(0.09),
            hover: over(if dark { 0.065 } else { 0.05 }),
            press: over(0.035),
            field: over(if dark { 0.075 } else { 0.06 }),
            strip: if dark { alpha(Color32::BLACK, 0.28) } else { alpha(Color32::BLACK, 0.055) },
            accent: rgb(accent),
            on_accent: if luma(accent) > 0.55 { Color32::from_rgb(12, 12, 12) } else { Color32::WHITE },
            select: alpha(rgb(accent), if dark { 0.24 } else { 0.2 }),
            select_hover: alpha(rgb(accent), if dark { 0.34 } else { 0.28 }),
            danger: if dark { Color32::from_rgb(255, 128, 120) } else { Color32::from_rgb(190, 30, 30) },
            scale: s.text_size,
        }
    }

    pub fn font(&self, size: f32) -> FontId {
        FontId::proportional(size * self.scale)
    }
    pub fn bold(&self, size: f32) -> FontId {
        FontId::new(size * self.scale, FontFamily::Name("bold".into()))
    }
    pub fn glyphs(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("icons".into()))
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut v = if self.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.override_text_color = Some(self.text);
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = self.popup;
        v.window_stroke = Stroke::new(1.0, self.line);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(8);
        v.popup_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(90) };
        v.selection.bg_fill = alpha(self.accent, 0.45);
        v.selection.stroke = Stroke::new(1.0, self.text);
        v.hyperlink_color = self.accent;
        v.extreme_bg_color = self.field;
        v.text_edit_bg_color = Some(self.field);
        v.slider_trailing_fill = true;
        for (w, fill) in [
            (&mut v.widgets.inactive, self.field),
            (&mut v.widgets.hovered, self.hover),
            (&mut v.widgets.active, self.press),
            (&mut v.widgets.open, self.hover),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, self.line);
            w.fg_stroke = Stroke::new(1.0, self.text);
            w.corner_radius = CornerRadius::same(5);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.line);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
        let scale = self.scale;
        ctx.all_styles_mut(|s| {
            s.visuals = v.clone();
            s.interaction.selectable_labels = false;
            s.interaction.tooltip_delay = 0.55;
            s.animation_time = 0.1;
            s.spacing.scroll.floating = true;
            s.spacing.scroll.bar_width = 9.0;
            s.spacing.scroll.floating_width = 3.0;
            s.text_styles = [
                (egui::TextStyle::Small, 11.0),
                (egui::TextStyle::Body, 13.0),
                (egui::TextStyle::Button, 13.0),
                (egui::TextStyle::Heading, 18.0),
            ]
            .into_iter()
            .map(|(k, z)| (k, FontId::proportional(z * scale)))
            .chain([(egui::TextStyle::Monospace, FontId::monospace(12.0 * scale))])
            .collect();
        });
    }
}

/// Uses the fonts Windows itself uses, including the one its toolbar icons come from.
pub fn install_fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let mut add = |name: &str, files: &[&str]| -> bool {
        for file in files {
            if let Ok(b) = std::fs::read(format!("{dir}{file}")) {
                f.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
                return true;
            }
        }
        false
    };
    let ui = add("ui", &["segoeui.ttf", "tahoma.ttf"]);
    let semi = add("semi", &["seguisb.ttf", "segoeuib.ttf", "tahomabd.ttf"]);
    let icons = add("fluent", &["SegoeIcons.ttf", "segmdl2.ttf"]);
    let mono = add("mono", &["CascadiaMono.ttf", "consola.ttf"]);
    let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: Option<&str>, second: Option<&str>| -> Vec<String> {
        first.into_iter().chain(second).map(String::from).chain(base.iter().cloned()).collect()
    };
    let ui = ui.then_some("ui");
    f.families.insert(FontFamily::Name("bold".into()), with(semi.then_some("semi"), ui));
    f.families.insert(FontFamily::Name("icons".into()), with(icons.then_some("fluent"), ui));
    f.families.insert(FontFamily::Proportional, with(ui, None));
    if mono {
        f.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    }
    ctx.set_fonts(f);
}

/// Letters in Windows' icon font.
pub mod g {
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const UP: &str = "\u{E74A}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const SEARCH: &str = "\u{E721}";
    pub const HOME: &str = "\u{E80F}";
    pub const RIGHT: &str = "\u{E76C}";
    pub const DOWN: &str = "\u{E70D}";
    pub const ARROW_UP: &str = "\u{E70E}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const MINIMIZE: &str = "\u{E921}";
    pub const MAXIMIZE: &str = "\u{E922}";
    pub const RESTORE: &str = "\u{E923}";
    pub const PLUS: &str = "\u{E710}";
    pub const NEW: &str = "\u{ECC8}";
    pub const CUT: &str = "\u{E8C6}";
    pub const COPY: &str = "\u{E8C8}";
    pub const PASTE: &str = "\u{E77F}";
    pub const RENAME: &str = "\u{E8AC}";
    pub const SHARE: &str = "\u{E72D}";
    pub const DELETE: &str = "\u{E74D}";
    pub const SORT: &str = "\u{E8CB}";
    pub const VIEW: &str = "\u{E8A9}";
    pub const FILTER: &str = "\u{E71C}";
    pub const MORE: &str = "\u{E712}";
    pub const PANE: &str = "\u{E90D}";
    pub const PALETTE: &str = "\u{E790}";
    pub const PIN: &str = "\u{E718}";
    pub const UNPIN: &str = "\u{E77A}";
    pub const CHECK: &str = "\u{E73E}";
    pub const DOT: &str = "\u{E915}";
    pub const OPEN: &str = "\u{E8E5}";
    pub const NEW_TAB: &str = "\u{E8A7}";
    pub const TERMINAL: &str = "\u{E756}";
    pub const INFO: &str = "\u{E946}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const FILE: &str = "\u{E8A5}";
    pub const NETWORK: &str = "\u{E968}";
    pub const LINK: &str = "\u{E71B}";
    pub const RESTORE_ITEM: &str = "\u{E845}";
    pub const SELECT_ALL: &str = "\u{E8B3}";
    pub const PICTURE: &str = "\u{E8B9}";
    pub const ERROR: &str = "\u{E783}";
}
