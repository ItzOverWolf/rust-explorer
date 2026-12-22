//! The details pane on the right.
use super::files::type_name;
use super::widgets::*;
use super::*;
use egui::*;

impl App {
    pub fn details_ui(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let sel = self.tab().selected();
        let mut u = area(ui, r.shrink2(vec2(18.0, 0.0)), "pane");
        let u = &mut u;
        if sel.len() != 1 {
            let (a, b) = if sel.is_empty() {
                (self.title(&self.tab().place), "Select a file to see its details.".to_string())
            } else {
                let size: u64 = sel.iter().map(|e| e.size).sum();
                (format!("{} selected", fmt::items(sel.len())), if size > 0 { format!("{} in files", fmt::size(size)) } else { String::new() })
            };
            u.add_space(22.0);
            u.label(RichText::new(a).font(pal.bold(15.0)));
            u.add_space(6.0);
            u.label(RichText::new(b).font(pal.font(12.5)).color(pal.dim));
            return;
        }
        let e = &sel[0];
        self.load_preview(e);
        ScrollArea::vertical().id_salt("pane").auto_shrink([false, false]).show(u, |u| {
            u.add_space(18.0);
            let w = u.available_width();
            let peek = self.preview.as_ref().filter(|p| p.0 == e.path).map(|p| p.1.clone()).unwrap_or_default();
            if let Some(t) = &peek.text {
                Frame::new().fill(pal.field).corner_radius(6).inner_margin(10).show(u, |u| {
                    u.set_width(w - 20.0);
                    u.set_height(210.0);
                    u.set_clip_rect(u.max_rect());
                    for l in t.lines().take(15) {
                        u.add(Label::new(RichText::new(l).font(FontId::monospace(10.5)).color(pal.dim)).truncate());
                    }
                });
            } else {
                let (b, _) = u.allocate_exact_size(vec2(w, 200.0), Sense::hover());
                let keys = self.entry_keys(e, 200.0);
                let small = !matches!(keys[0], Icon::Thumb(..));
                let b = if small { Rect::from_center_size(b.center(), Vec2::splat(112.0)) } else { b };
                self.icons.paint(u.painter(), b, &keys, Some(&e.path), 1.0);
            }
            u.add_space(16.0);
            u.add(Label::new(RichText::new(&e.name).font(pal.bold(14.0))).wrap());
            u.add_space(10.0);
            let mut rows = vec![("Type", type_name(e))];
            if let Some(n) = peek.inside {
                rows.push(("Contains", fmt::items(n)));
            }
            if !e.is_dir {
                rows.push(("Size", fmt::size(e.size)));
            }
            let bin = self.tab().place == Place::Bin;
            rows.push((if bin { "Deleted" } else { "Modified" }, fmt::date(e.modified)));
            rows.push(("Created", fmt::date(e.created)));
            rows.push(("Folder", if e.from.is_empty() { dir_of(&e.path) } else { e.from.clone() }));
            for (k, v) in rows.into_iter().filter(|r| !r.1.is_empty()) {
                u.label(RichText::new(k).font(pal.font(11.0)).color(pal.faint));
                u.add(Label::new(RichText::new(v).font(pal.font(12.5))).wrap());
                u.add_space(7.0);
            }
            u.add_space(16.0);
        });
    }

    /// Reads the start of a text file, or counts a folder's items, in the background.
    fn load_preview(&mut self, e: &Entry) {
        if self.preview.as_ref().is_some_and(|p| p.0 == e.path) {
            return;
        }
        self.preview = Some((e.path.clone(), Preview::default()));
        let ext = kinds::ext_of(&e.name).to_ascii_lowercase();
        let text = e.size > 0 && e.size < 64 << 20 && (e.kind == Kind::Code || matches!(ext.as_str(), "txt" | "md" | "log" | "csv"));
        if !text && !e.is_dir {
            return;
        }
        let (path, dir, tx, ctx) = (e.path.clone(), e.is_dir, self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let mut p = Preview::default();
            if dir {
                p.inside = list_folder(&path).ok().map(|l| l.len());
            } else {
                use std::io::Read;
                let mut b = vec![];
                if let Ok(f) = std::fs::File::open(win::long_path(&path)) {
                    let _ = f.take(4096).read_to_end(&mut b);
                }
                if !b.contains(&0) {
                    p.text = Some(String::from_utf8_lossy(&b).replace('\t', "    "));
                }
            }
            let _ = tx.send(Msg::Preview(path, p));
            ctx.request_repaint();
        });
    }
}
