//! The Home page: your folders and drives, and nothing else.
use super::tab::Place;
use super::widgets::*;
use super::*;
use crate::theme::alpha;
use egui::*;

impl App {
    pub fn home(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let mut u = area(ui, r, "home");
        let bg = u.interact(r, Id::unique("home-bg"), Sense::click());
        if bg.clicked() {
            self.home_sel = None;
        }
        ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(&mut u, |ui| {
            ui.set_clip_rect(r);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let folders: Vec<(String, String)> = self
                .known()
                .map(|(n, p)| (n.to_string(), p.to_string()))
                .into_iter()
                .chain(self.s.pins.iter().map(|p| (self.title(&Place::Folder(p.clone())), p.clone())))
                .collect();
            let drives = self.drives.clone();
            let w = r.width() - 40.0;
            for (title, count, min, h) in [("Folders", folders.len(), 220.0 * pal.scale, 66.0 * pal.scale.max(1.0)), ("Drives", drives.len(), 270.0 * pal.scale, 78.0 * pal.scale.max(1.0))] {
                let (head, _) = ui.allocate_exact_size(vec2(r.width(), 50.0), Sense::hover());
                line(ui, head.left_bottom() + vec2(24.0, -18.0), Align2::LEFT_CENTER, title, pal.bold(14.0), pal.text, w);
                let cols = ((w / min).floor() as usize).max(1);
                let cw = (w / cols as f32).min(min * 1.5);
                let (all, _) = ui.allocate_exact_size(vec2(r.width(), count.div_ceil(cols) as f32 * h), Sense::hover());
                for i in 0..count {
                    let c = rect(all.left() + 20.0 + (i % cols) as f32 * cw, all.top() + (i / cols) as f32 * h, cw, h).shrink(3.0);
                    if title == "Drives" {
                        self.drive_card(ui, c, &drives[i]);
                    } else {
                        self.folder_card(ui, c, &folders[i].0, &folders[i].1);
                    }
                }
            }
            ui.add_space(20.0);
        });
    }

    fn card(&mut self, ui: &mut Ui, r: Rect, path: &str, name: &str) {
        let pal = self.pal;
        let resp = ui.interact(r, Id::unique(("card", path)), Sense::click());
        let on = self.home_sel.as_deref() == Some(path);
        resp.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, on, name));
        if on {
            ui.painter().rect_filled(r, 6, pal.select);
        }
        wash(ui, &pal, r, &resp, 6);
        self.drop_here(ui, r, Target::Folder(path.to_string()), 6);
        let place = Place::Folder(path.to_string());
        if resp.clicked() {
            self.home_sel = Some(path.to_string());
        }
        if resp.double_clicked() {
            self.home_sel = None;
            self.acts.push(Act::Go(place.clone()));
        }
        if resp.middle_clicked() {
            self.acts.push(Act::GoTab(place, false));
        }
        if resp.secondary_clicked() {
            self.home_sel = Some(path.to_string());
            let p = path.to_string();
            self.open_menu(if is_root(path) { MenuKind::Drive(p) } else { MenuKind::Place(p) }, None);
        }
    }

    fn folder_card(&mut self, ui: &mut Ui, r: Rect, name: &str, path: &str) {
        let pal = self.pal;
        self.card(ui, r, path, name);
        let key = self.folder_key(path);
        let i = Rect::from_center_size(pos2(r.left() + 34.0, r.center().y), Vec2::splat(46.0));
        self.icons.paint(ui.painter(), i, &[key], None, 1.0);
        let x = i.right() + 12.0;
        let w = r.right() - x - 8.0;
        let under = dir_of(path);
        if tidy(&under).eq_ignore_ascii_case(&tidy(&self.places.home)) {
            line(ui, pos2(x, r.center().y), Align2::LEFT_CENTER, name, pal.font(13.0), pal.text, w);
            return;
        }
        // Two folders can share a name, so say where the others are.
        let under = self.title(&Place::Folder(tidy(&under)));
        line(ui, pos2(x, r.center().y - 9.0), Align2::LEFT_CENTER, name, pal.font(13.0), pal.text, w);
        line(ui, pos2(x, r.center().y + 10.0), Align2::LEFT_CENTER, &under, pal.font(11.5), pal.dim, w);
    }

    fn drive_card(&mut self, ui: &mut Ui, r: Rect, d: &DriveInfo) {
        let pal = self.pal;
        let name = self.drive_name(&d.root);
        self.card(ui, r, &d.root, &name);
        let key = self.place_key(&Place::Folder(d.root.clone()));
        let i = Rect::from_center_size(pos2(r.left() + 34.0, r.center().y), Vec2::splat(48.0));
        self.icons.paint(ui.painter(), i, &[key], None, 1.0);
        let x = i.right() + 12.0;
        let w = (r.right() - x - 14.0).max(40.0);
        line(ui, pos2(x, r.center().y - 21.0 * pal.scale), Align2::LEFT_CENTER, &name, pal.font(13.0), pal.text, w);
        if d.total > 0 {
            let used = 1.0 - d.free as f32 / d.total as f32;
            let bar = rect(x, r.center().y - 7.0, w, 8.0);
            ui.painter().rect_filled(bar, 4, pal.field);
            let c = if used > 0.9 { pal.danger } else { pal.accent };
            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((w * used).max(8.0), 8.0)), 4, alpha(c, 0.9));
            let t = format!("{} free of {}", fmt::size(d.free), fmt::size(d.total));
            line(ui, pos2(x, r.center().y + 15.0 * pal.scale), Align2::LEFT_CENTER, &t, pal.font(11.5), pal.dim, w);
        }
    }
}
