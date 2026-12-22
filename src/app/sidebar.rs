//! The sidebar: places, your pins, drives. Everything appears exactly once.
use super::tab::Place;
use super::widgets::*;
use super::*;
use crate::theme::{alpha, g};
use egui::*;

impl App {
    pub fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        let mut u = area(ui, r, "side");
        let bottom = 40.0;
        let list = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - bottom));
        ScrollArea::vertical().id_salt("side").max_height(list.height()).auto_shrink([false, false]).show(&mut u, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.set_clip_rect(list);
            ui.add_space(8.0);
            self.side_row(ui, Place::Home, "Home", None);
            if self.group(ui, "Places") {
                for (name, path) in self.known().map(|(n, p)| (n, p.to_string())) {
                    self.side_row(ui, Place::Folder(path), name, None);
                }
            }
            let top = ui.cursor().top();
            if self.group(ui, "Pinned") {
                let pins = self.s.pins.clone();
                for p in &pins {
                    let name = self.title(&Place::Folder(p.clone()));
                    self.side_row(ui, Place::Folder(p.clone()), &name, None);
                }
                if pins.is_empty() || self.drag.is_some() {
                    let (h, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                    line(ui, h.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, "Drag folders here", self.pal.font(12.0), self.pal.faint, h.width() - 24.0);
                    let zone = Rect::from_min_max(pos2(h.left() + 6.0, top + 14.0), h.right_bottom() - vec2(6.0, 0.0));
                    // A folder row inside the zone still wins: it is checked first.
                    if self.drag.as_ref().is_some_and(|d| d.target.is_none()) {
                        self.drop_here(ui, zone, Target::Pins, 6);
                    }
                }
            }
            if self.group(ui, "Drives") {
                for d in self.drives.clone() {
                    let name = self.drive_name(&d.root);
                    self.side_row(ui, Place::Folder(d.root.clone()), &name, Some(&d));
                }
            }
            if self.group(ui, "More") {
                if !self.distros.is_empty() {
                    self.side_row(ui, Place::Linux, "Linux", None);
                }
                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                let b = row.shrink2(vec2(6.0, 1.0));
                wash(ui, &self.pal, b, &resp, 5);
                glyph(ui, &self.pal, pos2(b.left() + 21.0, b.center().y), g::NETWORK, 15.0, self.pal.accent);
                line(ui, pos2(b.left() + 40.0, b.center().y), Align2::LEFT_CENTER, "Network", self.pal.font(12.5), self.pal.text, b.width() - 46.0);
                if resp.on_hover_text("Opens in Windows File Explorer").clicked() {
                    self.acts.push(Act::Network);
                }
            }
            ui.add_space(10.0);
        });
        ui.painter().hline((r.left() + 12.0)..=(r.right() - 12.0), r.bottom() - bottom, Stroke::new(1.0, self.pal.line));
        let mut u = area(ui, rect(r.left(), r.bottom() - bottom + 4.0, r.width(), 34.0), "side-bin");
        self.side_row(&mut u, Place::Bin, "Recycle Bin", None);
    }

    /// A heading that folds its group away. Returns whether the group is open.
    fn group(&mut self, ui: &mut Ui, name: &str) -> bool {
        ui.add_space(9.0);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0 * self.pal.scale.max(1.0)), Sense::click());
        let shut = self.s.closed_groups.iter().any(|g| g == name);
        resp.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, true, !shut, name));
        let ink = if resp.hovered() { self.pal.text } else { self.pal.dim };
        line(ui, r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, name, self.pal.bold(11.5), ink, r.width() - 50.0);
        if resp.hovered() || shut {
            glyph(ui, &self.pal, r.right_center() - vec2(20.0, 0.0), if shut { g::RIGHT } else { g::DOWN }, 8.5, ink);
        }
        if resp.clicked() {
            if shut { self.s.closed_groups.retain(|g| g != name) } else { self.s.closed_groups.push(name.into()) }
        }
        !shut
    }

    fn side_row(&mut self, ui: &mut Ui, place: Place, name: &str, drive: Option<&DriveInfo>) {
        let pal = self.pal;
        let k = pal.scale.max(1.0);
        let h = if drive.is_some() { 42.0 } else if self.s.compact { 28.0 } else { 32.0 } * k;
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let b = row.shrink2(vec2(6.0, 1.0));
        let here = self.tab().place == place;
        resp.widget_info(|| WidgetInfo::selected(Role::TreeItem, true, here, name));
        if here {
            ui.painter().rect_filled(b, 5, pal.field);
            ui.painter().rect_filled(Rect::from_center_size(pos2(b.left() + 1.5, b.center().y), vec2(3.0, 16.0)), 2, pal.accent);
        }
        wash(ui, &pal, b, &resp, 5);
        let key = self.place_key(&place);
        let mid = if drive.is_some() { b.top() + 14.0 * k } else { b.center().y };
        let icon = Rect::from_center_size(pos2(b.left() + 21.0, if drive.is_some() { b.center().y } else { mid }), Vec2::splat(20.0));
        self.icons.paint(ui.painter(), icon, &[key], None, 1.0);
        let x = b.left() + 40.0;
        line(ui, pos2(x, mid), Align2::LEFT_CENTER, name, pal.font(12.5), pal.text, b.right() - x - 6.0);
        if let Some(d) = drive.filter(|d| d.total > 0) {
            let bar = rect(x, b.top() + 26.0 * k, (b.right() - x - 72.0 * k).max(20.0), 4.0);
            let used = 1.0 - d.free as f32 / d.total as f32;
            ui.painter().rect_filled(bar, 2, pal.field);
            let c = if used > 0.9 { pal.danger } else { pal.accent };
            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * used, 4.0)), 2, alpha(c, 0.85));
            line(ui, pos2(b.right() - 6.0, b.top() + 28.0 * k), Align2::RIGHT_CENTER, &format!("{} free", fmt::size(d.free)), pal.font(10.5), pal.dim, 66.0 * k);
        }
        match &place {
            Place::Folder(p) => {
                self.drop_here(ui, b, Target::Folder(p.clone()), 5);
            }
            Place::Bin => {
                self.drop_here(ui, b, Target::Bin, 5);
            }
            _ => {}
        }
        if resp.clicked() {
            self.acts.push(Act::Go(place.clone()));
        }
        if resp.middle_clicked() {
            self.acts.push(Act::GoTab(place.clone(), false));
        }
        if resp.secondary_clicked() {
            match &place {
                Place::Folder(p) if is_root(p) => self.open_menu(MenuKind::Drive(p.clone()), None),
                Place::Folder(p) => self.open_menu(MenuKind::Place(p.clone()), None),
                Place::Bin => self.open_menu(MenuKind::Bin, None),
                _ => {}
            }
        }
        // Pins can be put in a different order by dragging.
        if resp.dragged()
            && let Place::Folder(p) = &place
            && let Some(m) = resp.interact_pointer_pos()
            && let Some(i) = self.s.pins.iter().position(|x| x == p)
        {
            let step = ((m.y - row.center().y) / h).round() as i32;
            let to = (i as i32 + step).clamp(0, self.s.pins.len() as i32 - 1) as usize;
            if to != i {
                let x = self.s.pins.remove(i);
                self.s.pins.insert(to, x);
            }
        }
    }
}
