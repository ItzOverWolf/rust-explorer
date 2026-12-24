//! Drop-down and right-click menus, and the small nickname window.
use super::tab::Place;
use super::widgets::*;
use super::*;
use crate::theme::{g, rgb};
use egui::*;

/// Folder colours offered in the right-click menu.
pub const SWATCHES: [Rgb; 9] = [
    [255, 196, 66], [247, 134, 58], [226, 78, 72], [232, 110, 168], [150, 110, 235], [48, 128, 220], [42, 170, 210], [40, 168, 120], [130, 142, 158],
];

struct M<'a> {
    pal: &'a Palette,
    picked: bool,
}

impl M<'_> {
    fn item(&mut self, ui: &mut Ui, mark: &str, text: &str, keys: &str, on: bool) -> bool {
        let pal = self.pal;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), if on { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, text));
        if on {
            wash(ui, pal, r.shrink2(vec2(0.0, 1.0)), &resp, 5);
        }
        let ink = if on { pal.text } else { pal.faint };
        if !mark.is_empty() {
            glyph(ui, pal, pos2(r.left() + 18.0, r.center().y), mark, 14.0, if mark == g::CHECK || mark == g::DOT { pal.accent } else { ink });
        }
        line(ui, pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, text, pal.font(12.5), ink, r.width() - 46.0);
        if !keys.is_empty() {
            line(ui, pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, keys, pal.font(11.5), pal.faint, 110.0);
        }
        self.picked |= resp.clicked();
        resp.clicked()
    }

    fn gap(&self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
        ui.painter().hline((r.left() + 4.0)..=(r.right() - 4.0), r.center().y, Stroke::new(1.0, self.pal.line));
    }

    /// The row of quick buttons at the top of the right-click menu.
    fn quick(&mut self, ui: &mut Ui, list: &[(&str, &str, bool, Act)], acts: &mut Vec<Act>) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        let w = r.width() / list.len() as f32;
        for (i, (s, tip, on, a)) in list.iter().enumerate() {
            let b = rect(r.left() + i as f32 * w, r.top(), w, 38.0).shrink(2.0);
            if icon_button(ui, self.pal, b, s, *on, tip).clicked() {
                acts.push(a.clone());
                self.picked = true;
            }
        }
    }

    fn colors(&mut self, ui: &mut Ui, path: &str, now: Option<Rgb>, acts: &mut Vec<Act>) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        line(ui, r.left_top() + vec2(12.0, 11.0), Align2::LEFT_CENTER, "Folder color", self.pal.font(11.5), self.pal.dim, 120.0);
        let step = (r.width() - 20.0) / (SWATCHES.len() + 1) as f32;
        for i in 0..=SWATCHES.len() {
            let c = pos2(r.left() + 10.0 + step * (i as f32 + 0.5), r.top() + 34.0);
            let b = Rect::from_center_size(c, Vec2::splat(step.min(23.0)));
            let resp = ui.interact(b, ui.scope_id().with(("swatch", i)), Sense::click());
            let color = SWATCHES.get(i).copied();
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, if color.is_some() { format!("Color {}", i + 1) } else { "Default color".into() }));
            let grow = if resp.hovered() { 9.5 } else { 8.0 };
            match color {
                Some(k) => {
                    ui.painter().circle_filled(c, grow, rgb(k));
                    if now == color {
                        ui.painter().circle_stroke(c, 11.0, Stroke::new(1.5, self.pal.text));
                    }
                }
                None => glyph(ui, self.pal, c, g::UNDO, 12.0, if resp.hovered() { self.pal.text } else { self.pal.dim }),
            }
            if resp.clicked() {
                acts.push(Act::Paint(path.to_string(), color));
                self.picked = true;
            }
            if color.is_none() {
                resp.on_hover_text("Back to the default color");
            }
        }
    }
}

impl App {
    /// Opens at the mouse unless told otherwise.
    pub fn open_menu(&mut self, kind: MenuKind, at: Option<Pos2>) {
        // Pressing the same button again closes its menu.
        if at.is_some() && self.menu.as_ref().is_some_and(|m| m.kind == kind) {
            self.menu = None;
            return;
        }
        let at = at.or_else(|| self.ctx.input(|i| i.pointer.latest_pos())).unwrap_or_default();
        self.menu = Some(Menu { kind, at, born: self.frame, size: Vec2::ZERO });
    }

    pub fn menu_ui(&mut self, full: Rect) {
        let Some(mut menu) = self.menu.take() else { return };
        let pal = self.pal;
        let mut acts = vec![];
        let mut m = M { pal: &pal, picked: false };
        let width = match menu.kind {
            MenuKind::Files | MenuKind::Place(_) | MenuKind::Blank | MenuKind::Drive(_) => 286.0,
            _ => 232.0,
        } * pal.scale;
        // Flip or shift so the menu always stays inside the window.
        let mut at = menu.at;
        if menu.size.y > 0.0 {
            at.x = at.x.min(full.right() - menu.size.x - 6.0).max(6.0);
            at.y = at.y.min(full.bottom() - menu.size.y - 6.0).max(6.0);
        }
        let ctx = self.ctx.clone();
        let out = Area::new(Id::unique("menu")).order(Order::Foreground).fixed_pos(at).constrain(false).show(&ctx, |ui| {
            if menu.size.y == 0.0 {
                // First frame: measure only, so it never flashes in the wrong spot.
                ui.set_invisible();
                ctx.request_repaint();
            }
            Frame::new().fill(pal.popup).stroke(Stroke::new(1.0, pal.line)).corner_radius(8).inner_margin(5).shadow(ui.visuals().popup_shadow).show(ui, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ScrollArea::vertical().max_height(full.height() - 40.0).show(ui, |ui| self.menu_body(ui, &menu.kind, &mut m, &mut acts));
            });
        });
        let r = out.response.rect;
        let old = self.frame > menu.born;
        let (pressed, pos, esc) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.key_pressed(Key::Escape)));
        let away = old && pressed && !pos.is_some_and(|p| r.contains(p));
        let picked = m.picked;
        menu.size = r.size();
        self.acts.extend(acts);
        if !(picked || away || esc || ctx.input(|i| i.viewport().focused == Some(false) && self.frame > menu.born + 3)) {
            self.menu = Some(menu);
        }
    }

    fn menu_body(&mut self, ui: &mut Ui, kind: &MenuKind, m: &mut M, acts: &mut Vec<Act>) {
        let mut add = |hit: bool, a: Act| {
            if hit {
                acts.push(a);
            }
        };
        match kind {
            MenuKind::New => {
                add(m.item(ui, g::FOLDER, "Folder", "Ctrl+Shift+N", true), Act::NewFolder);
                m.gap(ui);
                for (mark, text, base, ext) in [
                    (g::FILE, "Text document", "New text document", "txt"),
                    ("\u{E943}", "Rust file", "main", "rs"),
                    ("\u{E943}", "Markdown file", "README", "md"),
                    (g::PLUS, "Empty file", "New file", ""),
                ] {
                    add(m.item(ui, mark, text, "", true), Act::NewFile(base, ext));
                }
            }
            MenuKind::Sort => {
                let now = self.sorting();
                if self.tab().searching() {
                    add(m.item(ui, if now.is_none() { g::DOT } else { "" }, "Best match", "", true), Act::BestMatch);
                }
                for (by, text) in [(SortBy::Name, "Name"), (SortBy::Date, "Date modified"), (SortBy::Type, "Type"), (SortBy::Size, "Size")] {
                    let on = now.map(|n| n.0) == Some(by);
                    let hit = m.item(ui, if on { g::DOT } else { "" }, text, "", true);
                    add(hit && !on, Act::Sort(by));
                }
                m.gap(ui);
                for (down, text) in [(false, "Ascending"), (true, "Descending")] {
                    add(m.item(ui, if now.map(|n| n.1) == Some(down) { g::DOT } else { "" }, text, "", now.is_some()), Act::SortDown(down));
                }
            }
            MenuKind::View => {
                let now = self.view();
                for (v, _, text) in View::NAMED {
                    add(m.item(ui, if now.nearest() == v { g::DOT } else { "" }, text, "", true), Act::SetView(v));
                }
                m.gap(ui);
                add(m.item(ui, "", "Make this the default", "", now != self.s.view), Act::DefaultView);
                m.gap(ui);
                let tick = |on: bool| if on { g::CHECK } else { "" };
                let hit = m.item(ui, tick(self.s.compact), "Compact rows", "", true);
                if hit {
                    self.s.compact = !self.s.compact;
                }
                add(m.item(ui, tick(self.s.details_pane), "Details pane", "", true), Act::DetailsPane);
                add(m.item(ui, tick(self.s.show_ext), "File name extensions", "", true), Act::Extensions);
                add(m.item(ui, tick(self.s.show_hidden), "Hidden items", "", true), Act::Hidden);
            }
            MenuKind::Filter => {
                let only = self.tab().only.clone();
                add(m.item(ui, if only.is_empty() { g::DOT } else { "" }, "Show everything", "", true), Act::OnlyClear);
                m.gap(ui);
                for (k, text) in [
                    (Kind::Folder, "Folders"), (Kind::Image, "Images"), (Kind::Video, "Videos"), (Kind::Audio, "Audio"), (Kind::Document, "Documents"),
                    (Kind::Code, "Code"), (Kind::Archive, "Zips and archives"), (Kind::App, "Programs and shortcuts"), (Kind::Model, "3D models"), (Kind::Font, "Fonts"),
                ] {
                    let hit = m.item(ui, if only.contains(&k) { g::CHECK } else { "" }, text, "", true);
                    add(hit, Act::Only(k));
                    if hit {
                        // Stay open so several kinds can be ticked in one go.
                        m.picked = false;
                    }
                }
            }
            MenuKind::More => {
                let folder = self.tab().place.folder().map(String::from);
                add(m.item(ui, g::UNDO, "Undo", "Ctrl+Z", !self.undo.is_empty()), Act::Undo);
                m.gap(ui);
                add(m.item(ui, g::SELECT_ALL, "Select all", "Ctrl+A", true), Act::SelectAll);
                add(m.item(ui, "", "Select none", "Esc", true), Act::SelectNone);
                add(m.item(ui, "", "Invert selection", "", true), Act::Invert);
                m.gap(ui);
                add(m.item(ui, g::LINK, "Copy path", "Ctrl+Shift+C", folder.is_some()), Act::CopyPath);
                if let Some(f) = &folder {
                    let pinned = self.s.pins.iter().any(|p| p.eq_ignore_ascii_case(f));
                    let known = self.known().iter().any(|k| k.1.eq_ignore_ascii_case(f)) || is_root(f);
                    if !known {
                        let a = if pinned { Act::Unpin(f.clone()) } else { Act::Pin(f.clone()) };
                        add(m.item(ui, if pinned { g::UNPIN } else { g::PIN }, if pinned { "Unpin this folder" } else { "Pin this folder" }, "", true), a);
                    }
                    add(m.item(ui, g::TERMINAL, "Open in Terminal", "", true), Act::Terminal(f.clone()));
                    add(m.item(ui, g::INFO, "Properties", "", true), Act::Properties(vec![f.clone()]));
                }
                m.gap(ui);
                add(m.item(ui, g::PALETTE, "Customize…", "Ctrl+,", true), Act::Customize);
            }
            MenuKind::Files => {
                let sel = self.tab().selected();
                let one = sel.len() == 1;
                let Some(e) = sel.first() else { return };
                m.quick(ui, &[
                    (g::CUT, "Cut (Ctrl+X)", true, Act::Cut),
                    (g::COPY, "Copy (Ctrl+C)", true, Act::Copy),
                    (g::RENAME, "Rename (F2)", one, Act::StartRename),
                    (g::SHARE, "Share", true, Act::Share),
                    (g::DELETE, "Delete to Recycle Bin (Del)", true, Act::Delete),
                ], acts);
                let mut add = |hit: bool, a: Act| {
                    if hit {
                        acts.push(a);
                    }
                };
                m.gap(ui);
                add(m.item(ui, g::OPEN, "Open", "Enter", true), Act::OpenSelected(false));
                if sel.iter().all(|e| e.is_dir) {
                    add(m.item(ui, g::NEW_TAB, "Open in new tab", "Ctrl+Enter", true), Act::OpenSelected(true));
                } else if one {
                    add(m.item(ui, "\u{E7AC}", "Open with…", "", true), Act::OpenWith);
                    if matches!(kinds::ext_of(&e.name).to_ascii_lowercase().as_str(), "exe" | "bat" | "cmd" | "msi") {
                        add(m.item(ui, "\u{E7EF}", "Run as administrator", "", true), Act::RunAsAdmin);
                    }
                }
                if self.tab().searching() && one {
                    add(m.item(ui, g::FOLDER, "Show in its folder", "", true), Act::Reveal(e.path.clone()));
                }
                add(m.item(ui, g::LINK, "Copy path", "Ctrl+Shift+C", true), Act::CopyPath);
                if one && e.is_dir && !is_root(&e.path) {
                    add(m.item(ui, g::PASTE, "Paste into this folder", "", self.can_paste), Act::Paste(Some(e.path.clone())));
                    let pinned = self.s.pins.iter().any(|p| p.eq_ignore_ascii_case(&e.path));
                    let a = if pinned { Act::Unpin(e.path.clone()) } else { Act::Pin(e.path.clone()) };
                    add(m.item(ui, if pinned { g::UNPIN } else { g::PIN }, if pinned { "Unpin from sidebar" } else { "Pin to sidebar" }, "", true), a);
                    add(m.item(ui, g::TERMINAL, "Open in Terminal", "", true), Act::Terminal(e.path.clone()));
                }
                if one && let Icon::Thumb(p, _) = &self.entry_keys(e, 64.0)[0] && e.kind == Kind::Image {
                    let hit = m.item(ui, g::PICTURE, "Use as app background", "", true);
                    if hit {
                        self.s.picture = Some(p.clone());
                    }
                }
                if one && e.is_dir && !is_root(&e.path) {
                    m.gap(ui);
                    let now = self.s.folder_colors.get(&e.path.to_lowercase()).copied();
                    m.colors(ui, &e.path, now, acts);
                }
                m.gap(ui);
                let all: Vec<String> = sel.iter().map(|e| e.path.clone()).collect();
                let mut add = |hit: bool, a: Act| {
                    if hit {
                        acts.push(a);
                    }
                };
                add(m.item(ui, g::INFO, "Properties", "Alt+Enter", true), Act::Properties(all.clone()));
                add(m.item(ui, g::MORE, "More options from Windows", "", true), Act::WindowsMenu(all));
            }
            MenuKind::Blank => {
                let f = self.tab().place.folder().map(String::from);
                let some = f.is_some();
                add(m.item(ui, g::FOLDER, "New folder", "Ctrl+Shift+N", some), Act::NewFolder);
                add(m.item(ui, g::FILE, "New text document", "", some), Act::NewFile("New text document", "txt"));
                add(m.item(ui, g::PASTE, "Paste", "Ctrl+V", some && self.can_paste), Act::Paste(None));
                add(m.item(ui, g::UNDO, "Undo", "Ctrl+Z", !self.undo.is_empty()), Act::Undo);
                m.gap(ui);
                add(m.item(ui, g::SELECT_ALL, "Select all", "Ctrl+A", true), Act::SelectAll);
                add(m.item(ui, g::REFRESH, "Refresh", "F5", true), Act::Refresh);
                if let Some(f) = f {
                    m.gap(ui);
                    add(m.item(ui, g::LINK, "Copy path", "Ctrl+Shift+C", true), Act::CopyPath);
                    add(m.item(ui, g::TERMINAL, "Open in Terminal", "", true), Act::Terminal(f.clone()));
                    add(m.item(ui, g::INFO, "Properties", "", true), Act::Properties(vec![f]));
                    add(m.item(ui, g::MORE, "More options from Windows", "", true), Act::WindowsMenu(vec![]));
                }
            }
            MenuKind::Place(p) => {
                add(m.item(ui, g::OPEN, "Open", "", true), Act::Go(Place::Folder(p.clone())));
                add(m.item(ui, g::NEW_TAB, "Open in new tab", "", true), Act::GoTab(Place::Folder(p.clone()), true));
                if self.s.pins.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                    add(m.item(ui, g::UNPIN, "Unpin from sidebar", "", true), Act::Unpin(p.clone()));
                }
                add(m.item(ui, g::TERMINAL, "Open in Terminal", "", true), Act::Terminal(p.clone()));
                m.gap(ui);
                let now = self.s.folder_colors.get(&p.to_lowercase()).copied();
                m.colors(ui, p, now, acts);
                m.gap(ui);
                if m.item(ui, g::INFO, "Properties", "", true) {
                    acts.push(Act::Properties(vec![p.clone()]));
                }
            }
            MenuKind::Drive(p) => {
                add(m.item(ui, g::OPEN, "Open", "", true), Act::Go(Place::Folder(p.clone())));
                add(m.item(ui, g::NEW_TAB, "Open in new tab", "", true), Act::GoTab(Place::Folder(p.clone()), true));
                add(m.item(ui, g::RENAME, "Nickname…", "", true), Act::AskNickname(p.clone()));
                m.gap(ui);
                add(m.item(ui, g::INFO, "Properties", "", true), Act::Properties(vec![p.clone()]));
                add(m.item(ui, g::MORE, "More options from Windows", "", true), Act::WindowsMenu(vec![p.clone()]));
            }
            MenuKind::Tab(i) => {
                add(m.item(ui, g::PLUS, "New tab", "Ctrl+T", true), Act::NewTab);
                let p = self.tabs.get(*i).map(|t| t.place.clone()).unwrap_or(Place::Home);
                add(m.item(ui, g::COPY, "Duplicate tab", "", true), Act::GoTab(p, true));
                m.gap(ui);
                add(m.item(ui, g::CLOSE, "Close tab", "Ctrl+W", true), Act::CloseTab(*i));
                add(m.item(ui, "", "Close other tabs", "", self.tabs.len() > 1), Act::CloseOthers(*i));
            }
            MenuKind::Bin => {
                let n = if self.tab().place == Place::Bin { self.tab().sel.len() } else { 0 };
                if self.tab().place == Place::Bin {
                    add(m.item(ui, g::RESTORE_ITEM, "Restore", "", n > 0), Act::Restore);
                } else {
                    add(m.item(ui, g::OPEN, "Open", "", true), Act::Go(Place::Bin));
                }
                add(m.item(ui, g::DELETE, "Empty Recycle Bin…", "", self.bin_count > 0), Act::EmptyBin);
            }
        }
    }

    pub fn nickname_ui(&mut self, full: Rect) {
        let Some((root, mut text, fresh)) = self.nickname.take() else { return };
        let pal = self.pal;
        let ctx = self.ctx.clone();
        let mut close = false;
        let mut keep = false;
        let r = Area::new(Id::unique("nick")).order(Order::Foreground).fixed_pos(full.center() - vec2(180.0, 100.0)).show(&ctx, |ui| {
            Frame::new().fill(pal.popup).stroke(Stroke::new(1.0, pal.line)).corner_radius(10).inner_margin(20).shadow(ui.visuals().popup_shadow).show(ui, |ui| {
                ui.set_width(320.0);
                ui.label(RichText::new(format!("Nickname for {}", root.trim_end_matches('\\'))).font(pal.bold(15.0)));
                ui.add_space(4.0);
                ui.label(RichText::new("Only changes the name shown in Rust Explorer.").font(pal.font(12.0)).color(pal.dim));
                ui.add_space(12.0);
                let (b, _) = ui.allocate_exact_size(vec2(320.0, 34.0), Sense::hover());
                ui.painter().rect(b, 5, pal.field, Stroke::new(1.0, pal.accent), StrokeKind::Inside);
                let e = self.edit(ui, b.shrink2(vec2(10.0, 5.0)), Id::unique("nick-text"), &mut text, "Games, Backup, Photos…", 13.0);
                if fresh {
                    e.request_focus();
                }
                self.typing = true;
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().button_padding = vec2(16.0, 7.0);
                    if ui.add(Button::new(RichText::new("Save").font(pal.bold(12.5)).color(pal.on_accent)).fill(pal.accent)).clicked() {
                        keep = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        });
        let (enter, esc, press, at) = ctx.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape), i.pointer.any_pressed(), i.pointer.interact_pos()));
        close |= esc || (!fresh && press && !at.is_some_and(|p| r.response.rect.contains(p)));
        if keep || enter {
            let k = root.to_ascii_uppercase();
            if text.trim().is_empty() { self.s.nicknames.remove(&k) } else { self.s.nicknames.insert(k, text.trim().to_string()) };
        } else if !close {
            self.nickname = Some((root, text, false));
        }
    }
}
