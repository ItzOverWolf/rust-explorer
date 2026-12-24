//! The Customize panel. Every change shows at once and is saved by itself.
use super::widgets::*;
use super::*;
use crate::settings::{Blur, Fit};
use crate::theme::{THEMES, g, rgb};
use egui::*;

impl App {
    pub fn customize_ui(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let mut u = area(ui, r, "custom");
        let head = rect(r.left(), r.top(), r.width(), 48.0);
        line(&u, head.left_center() + vec2(18.0, 2.0), Align2::LEFT_CENTER, "Customize", pal.bold(15.0), pal.text, 200.0);
        let x = Rect::from_center_size(head.right_center() - vec2(26.0, -2.0), Vec2::splat(30.0));
        if icon_button(&mut u, &pal, x, g::CLOSE, true, "Close").clicked() {
            self.acts.push(Act::Customize);
        }
        let body = Rect::from_min_max(pos2(r.left() + 18.0, head.bottom()), pos2(r.right() - 6.0, r.bottom()));
        let mut u = area(ui, body, "custom-body");
        ScrollArea::vertical().id_salt("custom").auto_shrink([false, false]).show(&mut u, |ui| {
            ui.set_width(body.width() - 14.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
            ui.spacing_mut().slider_width = 128.0;
            self.theme_part(ui);
            self.glass_part(ui);
            self.picture_part(ui);
            self.folder_part(ui);
            self.size_part(ui);
            self.windows_part(ui);
            ui.add_space(18.0);
            if ui.button("Reset looks to default").clicked() {
                let d = Settings::default();
                let s = &mut self.s;
                (s.theme, s.accent, s.tint, s.opacity, s.blur) = (d.theme, d.accent, d.tint, d.opacity, d.blur);
                (s.picture, s.picture_dim, s.picture_blur, s.picture_fit) = (None, d.picture_dim, d.picture_blur, d.picture_fit);
                (s.text_size, s.compact, s.folder_color) = (d.text_size, d.compact, d.folder_color);
                s.folder_colors.clear();
            }
            ui.label(RichText::new("Keeps your pins, nicknames and tabs.").font(pal.font(11.0)).color(pal.faint));
            ui.add_space(24.0);
        });
    }

    fn part(&self, ui: &mut Ui, name: &str) {
        ui.add_space(12.0);
        ui.label(RichText::new(name).font(self.pal.bold(12.5)));
    }

    fn row(pal: &Palette, ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(104.0, 24.0), Sense::hover());
            line(ui, r.left_center(), Align2::LEFT_CENTER, name, pal.font(12.0), pal.dim, 102.0);
            add(ui);
        });
    }

    fn percent(ui: &mut Ui, v: &mut f32, lo: f32, hi: f32) -> Response {
        let mut p = *v * 100.0;
        let r = ui.add(Slider::new(&mut p, lo * 100.0..=hi * 100.0).fixed_decimals(0).suffix("%"));
        if r.changed() {
            *v = p / 100.0;
        }
        r
    }

    fn theme_part(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        self.part(ui, "Theme");
        let w = (ui.available_width() - 8.0 * 3.0) / 4.0;
        for row in THEMES.chunks(4) {
            ui.horizontal(|ui| {
                for t in row {
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 60.0), Sense::click());
                    let on = self.s.theme == t.name;
                    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, t.name));
                    let c = Rect::from_min_size(r.min, vec2(w, 40.0));
                    let edge = if on { Stroke::new(2.0, pal.accent) } else { Stroke::new(1.0, pal.line) };
                    ui.painter().rect(c, 6, rgb(t.back), edge, StrokeKind::Inside);
                    let ink = if t.dark { Color32::from_white_alpha(170) } else { Color32::from_black_alpha(150) };
                    ui.painter().rect_filled(rect(c.left() + 9.0, c.top() + 11.0, w * 0.45, 4.0), 2, ink);
                    ui.painter().rect_filled(rect(c.left() + 9.0, c.top() + 20.0, w * 0.3, 4.0), 2, ink.gamma_multiply(0.6));
                    ui.painter().circle_filled(pos2(c.right() - 13.0, c.bottom() - 12.0), 5.5, rgb(t.accent));
                    let short = t.name.replace("Windows ", "").replace("Pure ", "");
                    let short = short[..1].to_uppercase() + &short[1..];
                    line(ui, pos2(r.center().x, r.bottom() - 8.0), Align2::CENTER_CENTER, &short, pal.font(11.0), if on { pal.text } else { pal.dim }, w);
                    if resp.clicked() {
                        self.s.theme = t.name.into();
                        self.s.accent = None;
                        self.s.tint = None;
                    }
                }
            });
        }
        let t = theme::current(&self.s);
        let (mut a, mut b) = (self.s.accent.unwrap_or(t.accent), self.s.tint.unwrap_or(t.back));
        Self::row(&pal, ui, "Accent color", |ui| {
            if ui.color_edit_button_srgb(&mut a).changed() {
                self.s.accent = Some(a);
            }
        });
        Self::row(&pal, ui, "Window color", |ui| {
            if ui.color_edit_button_srgb(&mut b).changed() {
                self.s.tint = Some(b);
            }
        });
    }

    fn glass_part(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        self.part(ui, "Transparency");
        let mut clear = 1.0 - self.s.opacity;
        Self::row(&pal, ui, "See-through", |ui| {
            if Self::percent(ui, &mut clear, 0.0, 0.8).changed() {
                self.s.opacity = 1.0 - clear;
            }
        });
        let mut b = self.s.blur;
        Self::row(&pal, ui, "Behind it", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, n, tip) in [
                (Blur::Acrylic, "Frosted", "Blurs whatever is behind the window"),
                (Blur::Mica, "Wallpaper", "A soft tint taken from your wallpaper"),
                (Blur::None, "Clear", "No blur at all"),
            ] {
                if ui.selectable_label(b == k, n).on_hover_text(tip).clicked() {
                    b = k;
                }
            }
        });
        self.s.blur = b;
    }

    fn picture_part(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        self.part(ui, "Background picture");
        ui.horizontal(|ui| {
            if ui.button(if self.s.picture.is_some() { "Change…" } else { "Choose a picture…" }).clicked() {
                self.acts.push(Act::PickPicture);
            }
            if self.s.picture.is_some() && ui.button("Remove").clicked() {
                self.s.picture = None;
            }
        });
        let Some(p) = &self.s.picture else { return };
        ui.add(Label::new(RichText::new(name_of(p)).font(pal.font(11.0)).color(pal.faint)).truncate());
        let mut s = (self.s.picture_dim, self.s.picture_blur, self.s.picture_fit);
        Self::row(&pal, ui, "Dim", |ui| {
            Self::percent(ui, &mut s.0, 0.0, 0.95);
        });
        Self::row(&pal, ui, "Blur", |ui| {
            ui.add(Slider::new(&mut s.1, 0.0..=40.0).fixed_decimals(0));
        });
        Self::row(&pal, ui, "Fit", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, n) in [(Fit::Fill, "Fill"), (Fit::Whole, "Whole"), (Fit::Tile, "Tile")] {
                if ui.selectable_label(s.2 == k, n).clicked() {
                    s.2 = k;
                }
            }
        });
        (self.s.picture_dim, self.s.picture_blur, self.s.picture_fit) = s;
    }

    fn folder_part(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        self.part(ui, "Folder colors");
        let mut all = self.s.folder_color;
        Self::row(&pal, ui, "Most folders", |ui| {
            ui.color_edit_button_srgb(&mut all);
        });
        self.s.folder_color = all;
        for (name, path) in self.known().map(|(n, p)| (n, p.to_string())) {
            let Icon::Folder(mut c, _) = self.folder_key(&path) else { continue };
            let before = c;
            Self::row(&pal, ui, name, |ui| {
                ui.color_edit_button_srgb(&mut c);
            });
            if c != before {
                self.s.folder_colors.insert(path.to_lowercase(), c);
            }
        }
        ui.label(RichText::new("Right-click any folder to give it its own color.").font(pal.font(11.0)).color(pal.faint));
    }

    fn windows_part(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        self.part(ui, "Windows");
        let mut on = self.opens_folders;
        if ui.checkbox(&mut on, "Open folders in Rust Explorer").changed() {
            self.acts.push(Act::TakeOver(on));
        }
        let note = "Folders, drives and Win+E open here instead of in File Explorer. Untick it to switch back.";
        ui.label(RichText::new(note).font(pal.font(11.0)).color(pal.faint));
    }

    fn size_part(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        self.part(ui, "Size and files");
        let mut t = self.s.text_size;
        Self::row(&pal, ui, "Text size", |ui| {
            Self::percent(ui, &mut t, 0.8, 1.5);
        });
        self.s.text_size = t;
        ui.checkbox(&mut self.s.compact, "Compact rows");
        ui.checkbox(&mut self.s.show_ext, "Show file name extensions");
        let mut h = self.s.show_hidden;
        if ui.checkbox(&mut h, "Show hidden items").changed() {
            self.acts.push(Act::Hidden);
        }
        ui.checkbox(&mut self.s.keep_tabs, "Reopen my tabs next time");
    }
}
