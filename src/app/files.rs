//! The file list. Only what is on screen gets drawn, so huge folders stay as quick as small ones.
use super::tab::{Load, Place};
use super::widgets::*;
use super::*;
use crate::theme::g;
use egui::*;

/// Where each item goes for the current view.
#[derive(Clone, Copy)]
pub struct Grid {
    pub cols: usize,
    pub cell: Vec2,
    pub icon: f32,
    pub pad: Vec2,
    pub n: usize,
}

impl Grid {
    pub fn new(view: View, width: f32, n: usize, scale: f32, compact: bool) -> Grid {
        let text = 17.0 * scale;
        let (icon, w, h) = match view {
            View::Icons(n) => {
                let n = n as f32;
                // Small icons need more room beside them, so that names still fit.
                (n, (n + 14.0 + 2000.0 / n).round(), n + 18.0 + text * 2.0)
            }
            View::List => (18.0, 250.0 * scale, if compact { 25.0 } else { 30.0 } * scale.max(1.0)),
            View::Details => (18.0, f32::INFINITY, if compact { 25.0 } else { 31.0 } * scale.max(1.0)),
            View::Tiles => (44.0, 270.0 * scale, 62.0 * scale.max(1.0)),
        };
        let pad = if view == View::Details { vec2(6.0, 2.0) } else { vec2(10.0, 8.0) };
        let room = (width - pad.x * 2.0).max(60.0);
        let cols = ((room / w).floor() as usize).max(1);
        // Spread the leftover space so rows line up with both edges.
        let cw = (room / cols as f32).min(if w.is_finite() { w * 1.35 } else { room });
        Grid { cols, cell: vec2(cw, h), icon, pad, n }
    }

    pub fn rows(&self) -> usize {
        self.n.div_ceil(self.cols)
    }
    pub fn height(&self) -> f32 {
        self.rows() as f32 * self.cell.y + self.pad.y * 2.0 + 24.0
    }
    pub fn at(&self, i: usize) -> Rect {
        let (r, c) = (i / self.cols, i % self.cols);
        Rect::from_min_size(pos2(self.pad.x + c as f32 * self.cell.x, self.pad.y + r as f32 * self.cell.y), self.cell).shrink(1.0)
    }
    pub fn visible(&self, top: f32, bottom: f32) -> std::ops::Range<usize> {
        let a = (((top - self.pad.y) / self.cell.y).floor().max(0.0) as usize).min(self.rows());
        let b = (((bottom - self.pad.y) / self.cell.y).ceil().max(0.0) as usize).min(self.rows());
        (a * self.cols).min(self.n)..(b * self.cols).min(self.n)
    }
}

/// The columns of the details view for each kind of place.
#[derive(Clone, Copy, PartialEq)]
enum Col {
    From(&'static str),
    Date(&'static str),
    Type,
    Size,
}

impl Col {
    fn width_slot(self) -> usize {
        match self {
            Col::Date(_) => 0,
            Col::Type => 1,
            Col::Size => 2,
            Col::From(_) => 3,
        }
    }
}

pub fn type_name(e: &Entry) -> String {
    if e.is_dir {
        return if is_root(&e.path) { "Drive".into() } else { "Folder".into() };
    }
    let ext = kinds::ext_of(&e.name).to_uppercase();
    if ext.is_empty() {
        return "File".into();
    }
    let what = match e.kind {
        Kind::Image => "image",
        Kind::Video => "video",
        Kind::Audio => "audio",
        Kind::Document => "document",
        Kind::Code => "code",
        Kind::Archive => "archive",
        Kind::App if ext == "LNK" => return "Shortcut".into(),
        Kind::App if ext == "EXE" => return "Program".into(),
        Kind::Font => "font",
        Kind::Model => "3D model",
        _ => "file",
    };
    format!("{ext} {what}")
}

/// How much egui zooms for one notch of the wheel.
const NOTCH: f32 = 0.2;

impl App {
    /// The folder on screen, if its look can be changed. Home is a page of its own,
    /// and results need their folder and date to make sense, so those always use the list.
    pub fn look_of(&self) -> Option<String> {
        let t = self.tab();
        (!t.searching() && !matches!(t.place, Place::Home | Place::Bin)).then(|| t.place.save().to_lowercase())
    }

    pub fn view(&self) -> View {
        self.look_of().map_or(View::Details, |f| self.s.folder_views.get(&f).copied().unwrap_or(self.s.view))
    }

    /// Ctrl + wheel: one small step for each notch. A notch arrives spread over several frames, so they are added up.
    fn zoom(&mut self) {
        let z = self.ctx.input(|i| i.zoom_delta()).ln() / NOTCH;
        if z == 0.0 || !z.is_finite() {
            return;
        }
        let (so_far, last) = self.zoomed;
        let mut sum = z + if last.elapsed() < Duration::from_millis(300) { so_far } else { 0.0 };
        let mut v = self.view();
        while sum.abs() > 0.6 {
            v = v.step(sum > 0.0);
            sum -= sum.signum();
        }
        self.zoomed = (sum, Instant::now());
        if v != self.view() {
            self.acts.push(Act::SetView(v));
        }
    }

    pub fn main(&mut self, ui: &mut Ui, r: Rect) {
        let mut u = area(ui, r, "main");
        let ui = &mut u;
        if self.tab().searching() {
            let head = rect(r.left(), r.top(), r.width(), 42.0);
            self.search_head(ui, head);
            self.files(ui, Rect::from_min_max(pos2(r.left(), head.bottom()), r.max));
        } else if self.tab().place == Place::Home {
            self.home(ui, r);
        } else {
            self.files(ui, r);
        }
    }

    fn search_head(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let mid = r.center().y;
        let mut x = r.left() + 14.0;
        let here = self.tab().place.folder().is_some();
        if here {
            let name = self.title(&self.tab().place);
            for (all, label) in [(false, format!("In {name}")), (true, "Everywhere".to_string())] {
                let gal = ui.painter().layout_no_wrap(label.clone(), pal.font(12.0), pal.text);
                let b = Rect::from_min_size(pos2(x, mid - 14.0), vec2(gal.size().x + 24.0, 28.0));
                let on = self.s.search_everywhere == all;
                let resp = ui.interact(b, Id::unique(("scope", all)), Sense::click());
                resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, &label));
                ui.painter().rect_filled(b, 14, if on { pal.accent } else { pal.field });
                if !on {
                    wash(ui, &pal, b, &resp, 14);
                }
                ui.painter().galley_with_override_text_color(b.center() - gal.size() / 2.0, gal, if on { pal.on_accent } else { pal.text });
                if resp.clicked() && !on {
                    self.acts.push(Act::Everywhere(all));
                }
                x = b.right() + 6.0;
            }
            x += 8.0;
        }
        let text = match &self.tab().found {
            Some(f) if f.total > f.list.len() => format!("{} found, showing the best {}", fmt::count(f.total as u64), fmt::count(f.list.len() as u64)),
            Some(f) => format!("{} found", fmt::count(f.total as u64)),
            None => "Searching…".into(),
        };
        line(ui, pos2(x, mid), Align2::LEFT_CENTER, &text, pal.font(12.0), pal.dim, r.right() - x - 10.0);
        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, pal.line));
    }

    fn columns(&self, width: f32) -> Vec<(Col, f32)> {
        let v = if self.tab().searching() {
            vec![Col::From("Folder"), Col::Date("Date modified"), Col::Size]
        } else if self.tab().place == Place::Bin {
            vec![Col::From("Original folder"), Col::Date("Date deleted"), Col::Size]
        } else {
            vec![Col::Date("Date modified"), Col::Type, Col::Size]
        };
        let mut out: Vec<_> = v.into_iter().map(|c| (c, self.s.columns[c.width_slot()] * self.pal.scale)).collect();
        // Not enough room: the name matters most, so columns on the right give way.
        while !out.is_empty() && out.iter().map(|c| c.1).sum::<f32>() > width - 190.0 {
            out.pop();
        }
        out
    }

    fn header(&mut self, ui: &mut Ui, r: Rect, cols: &[(Col, f32)]) {
        let pal = self.pal;
        let sorting = self.sorting();
        let mut x = r.right() - 16.0 - cols.iter().map(|c| c.1).sum::<f32>();
        let names = |c: Col| match c {
            Col::From(s) => (s, None),
            Col::Date(s) => (s, Some(SortBy::Date)),
            Col::Type => ("Type", Some(SortBy::Type)),
            Col::Size => ("Size", Some(SortBy::Size)),
        };
        let mut all = vec![(Rect::from_min_max(pos2(r.left() + 6.0, r.top()), pos2(x, r.bottom())), "Name", Some(SortBy::Name), None)];
        for &(c, w) in cols {
            let (n, s) = names(c);
            all.push((rect(x, r.top(), w, r.height()), n, s, Some(c)));
            x += w;
        }
        for (c, name, sort, col) in all {
            let on = sort.is_some();
            let resp = ui.interact(c, Id::unique(("head", name)), if on { Sense::click() } else { Sense::hover() });
            if on {
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Sort by {name}")));
                wash(ui, &pal, c.shrink2(vec2(1.0, 3.0)), &resp, 4);
            }
            let left = c.left() + if col.is_none() { 10.0 } else { 8.0 };
            // Numbers line up on the right, so their heading does too.
            let size = col == Some(Col::Size);
            let (at, side) = if size { (c.right() - 12.0, Align2::RIGHT_CENTER) } else { (left, Align2::LEFT_CENTER) };
            let t = line(ui, pos2(at, c.center().y), side, name, pal.font(12.0), pal.dim, c.width() - 26.0);
            if let Some((by, down)) = sorting
                && sort == Some(by)
            {
                glyph(ui, &pal, pos2(if size { t.left() - 11.0 } else { t.right() + 11.0 }, c.center().y), if down { g::DOWN } else { g::ARROW_UP }, 8.0, pal.accent);
            }
            if resp.clicked()
                && let Some(s) = sort
            {
                self.acts.push(Act::Sort(s));
            }
            if let Some(k) = col {
                let grip = Rect::from_center_size(pos2(c.left(), c.center().y), vec2(9.0, c.height()));
                let g = ui.interact(grip, Id::unique(("grip", name)), Sense::drag()).on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
                ui.painter().vline(c.left(), (c.top() + 8.0)..=(c.bottom() - 8.0), Stroke::new(1.0, if g.hovered() || g.dragged() { pal.accent } else { pal.line }));
                if g.dragged() {
                    let w = &mut self.s.columns[k.width_slot()];
                    *w = (*w - g.drag_delta().x / pal.scale).clamp(60.0, 700.0);
                }
            }
        }
        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, pal.line));
    }

    fn files(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let view = self.view();
        let mut body = r;
        let cols = if view == View::Details { self.columns(r.width()) } else { vec![] };
        if view == View::Details {
            let h = rect(r.left(), r.top(), r.width(), 30.0);
            self.header(ui, h, &cols);
            body.min.y = h.bottom() + 1.0;
        }
        let t = self.tab();
        let (list, order) = (t.shown(), t.order.clone());
        let grid = Grid::new(view, body.width(), order.len(), pal.scale, self.s.compact);
        let id = t.id;
        let mut scroll = ScrollArea::vertical()
            .id_salt(("files", id, self.tab().searching()))
            .auto_shrink([false, false])
            .scroll_source(scroll_area::ScrollSource { drag: scroll_area::DragScroll::OnTouch, ..Default::default() });
        if let Some(y) = self.tab_mut().set_scroll.take() {
            scroll = scroll.vertical_scroll_offset(y);
        }
        let mut u = area(ui, body, "files");
        let mut ev = Events::default();
        let out = scroll.show_viewport(&mut u, |ui, vp| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            let (all, _) = ui.allocate_exact_size(vec2(body.width(), grid.height().max(body.height() - 1.0)), Sense::hover());
            let origin = all.min.to_vec2();
            let bg = ui.interact(body, Id::unique(("bg", id)), Sense::click_and_drag());
            if let Some(p) = self.tab_mut().reveal.take()
                && let Some(i) = order.iter().position(|&k| list[k as usize].path == p)
            {
                ui.scroll_to_rect(grid.at(i).translate(origin).expand2(vec2(0.0, 6.0)), None);
            }
            self.band(ui, &bg, &grid, origin, &list, &order);
            for i in grid.visible(vp.top(), vp.bottom()) {
                let e = &list[order[i] as usize];
                self.item(ui, grid.at(i).translate(origin), e, view, &grid, &cols, &mut ev);
            }
            if bg.clicked() && !self.ctx.input(|i| i.modifiers.ctrl || i.modifiers.shift) {
                self.acts.push(Act::SelectNone);
            }
            if bg.secondary_clicked() {
                self.tab_mut().sel.clear();
                self.open_menu(MenuKind::Blank, None);
            }
        });
        self.tab_mut().scroll = out.state.clamped_offset().y;
        self.empty_note(ui, body, order.len());
        self.apply(ev, &list, &order);
        if ui.rect_contains_pointer(body) {
            self.zoom();
        }
    }

    fn empty_note(&mut self, ui: &mut Ui, r: Rect, n: usize) {
        let pal = self.pal;
        let t = self.tab();
        let slow = |s: &Instant| s.elapsed() > Duration::from_millis(180);
        let (mark, text, more) = match &t.load {
            Load::Failed(e) => (g::ERROR, e.clone(), None),
            _ if n > 0 => return,
            _ if t.searching() => match &t.found {
                Some(f) if !f.busy => {
                    let more = (t.place.folder().is_some() && !self.s.search_everywhere).then_some("Search everywhere instead");
                    (g::SEARCH, format!("Nothing found for \u{201C}{}\u{201D}", t.search.trim()), more)
                }
                _ => return,
            },
            Load::Busy(s) if slow(s) => (g::REFRESH, "Opening…".into(), None),
            Load::Busy(_) => {
                self.ctx.request_repaint_after(Duration::from_millis(190));
                return;
            }
            Load::Ready if !t.only.is_empty() => (g::FILTER, "Nothing here matches the filter".into(), Some("Clear filter")),
            Load::Ready => match t.place {
                Place::Bin => (g::DELETE, "The Recycle Bin is empty".into(), None),
                _ if !t.list.is_empty() => (g::FOLDER, "Everything in this folder is hidden".into(), Some("Show hidden items")),
                _ => (g::FOLDER, "This folder is empty".into(), None),
            },
        };
        let c = r.center() - vec2(0.0, 30.0);
        glyph(ui, &pal, c - vec2(0.0, 26.0), mark, 34.0, pal.faint);
        let gal = ui.painter().layout(text, pal.font(13.5), pal.dim, r.width() * 0.7);
        ui.painter().galley(pos2(c.x - gal.size().x / 2.0, c.y + 8.0), gal, pal.dim);
        if let Some(m) = more {
            let gal = ui.painter().layout_no_wrap(m.into(), pal.bold(12.5), pal.on_accent);
            let b = Rect::from_center_size(c + vec2(0.0, 58.0), gal.size() + vec2(30.0, 14.0));
            let resp = ui.interact(b, Id::unique("note"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, m));
            ui.painter().rect_filled(b, 6, pal.accent.gamma_multiply(if resp.hovered() { 0.88 } else { 1.0 }));
            ui.painter().galley(b.center() - gal.size() / 2.0, gal, pal.on_accent);
            if resp.clicked() {
                self.acts.push(match m {
                    "Clear filter" => Act::OnlyClear,
                    "Show hidden items" => Act::Hidden,
                    _ => Act::Everywhere(true),
                });
            }
        }
    }

    /// Dragging a box around items.
    fn band(&mut self, ui: &mut Ui, bg: &Response, grid: &Grid, origin: Vec2, list: &[Entry], order: &[u32]) {
        if bg.drag_started_by(PointerButton::Primary)
            && let Some(p) = self.ctx.input(|i| i.pointer.press_origin())
        {
            let keep = self.ctx.input(|i| i.modifiers.ctrl || i.modifiers.shift);
            let base = if keep { self.tab().sel.clone() } else { HashSet::new() };
            self.tab_mut().band = Some((p - origin, base));
        }
        let Some((start, base)) = self.tab().band.clone() else { return };
        if !bg.dragged() {
            self.tab_mut().band = None;
            return;
        }
        let Some(m) = self.ctx.input(|i| i.pointer.latest_pos()) else { return };
        let r = Rect::from_two_pos(start, m - origin);
        let mut sel = base;
        for i in grid.visible(r.top(), r.bottom()) {
            if grid.at(i).shrink(3.0).intersects(r) {
                sel.insert(list[order[i] as usize].path.clone());
            }
        }
        self.tab_mut().sel = sel;
        let clip = ui.clip_rect();
        let push = if m.y < clip.top() + 14.0 { 14.0 } else if m.y > clip.bottom() - 14.0 { -14.0 } else { 0.0 };
        if push != 0.0 {
            ui.scroll_with_delta(vec2(0.0, push));
            self.ctx.request_repaint();
        }
        let p = self.ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("band"))).with_clip_rect(clip);
        p.rect(r.translate(origin), 2, self.pal.select.gamma_multiply(0.7), Stroke::new(1.0, self.pal.accent), StrokeKind::Inside);
    }

    #[allow(clippy::too_many_arguments)]
    fn item(&mut self, ui: &mut Ui, r: Rect, e: &Entry, view: View, grid: &Grid, cols: &[(Col, f32)], ev: &mut Events) {
        let pal = self.pal;
        let resp = ui.interact(r, Id::unique((self.tab().id, "item", &e.path)), Sense::click_and_drag());
        let on = self.tab().sel.contains(&e.path);
        let name = self.label(e);
        resp.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, on, &name));
        let renaming = self.rename.as_ref().is_some_and(|n| n.path == e.path);
        let hover = resp.hovered() && self.drag.is_none() && self.tab().band.is_none();
        let fill = match (on, hover) {
            (true, true) => pal.select_hover,
            (true, false) => pal.select,
            (false, true) => pal.hover,
            _ => Color32::TRANSPARENT,
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(r, 5, fill);
        }
        if self.tab().focus.as_ref() == Some(&e.path) && !on {
            ui.painter().rect_stroke(r, 5, Stroke::new(1.0, pal.line), StrokeKind::Inside);
        }
        let mut fade: f32 = if e.hidden { 0.55 } else { 1.0 };
        if self.clip_cut.contains(&e.path) {
            fade = 0.4;
        }
        let ink = pal.text.gamma_multiply(fade.max(0.6));
        let keys: Vec<Icon> = self.entry_keys(e, grid.icon);

        let mut edit_at = None;
        match view {
            View::Icons(_) => {
                let i = Rect::from_center_size(pos2(r.center().x, r.top() + 6.0 + grid.icon / 2.0), Vec2::splat(grid.icon));
                self.icons.paint(ui.painter(), i, &keys, Some(&e.path), fade);
                let top = i.bottom() + 5.0;
                if renaming {
                    edit_at = Some(Rect::from_min_max(pos2(r.left() + 3.0, top - 1.0), pos2(r.right() - 3.0, top + 21.0)));
                } else {
                    let mut job = text::LayoutJob::simple(name, pal.font(12.5), ink, r.width() - 10.0);
                    job.halign = Align::Center;
                    job.wrap.max_rows = 2;
                    job.wrap.overflow_character = Some('…');
                    let gal = ui.painter().layout_job(job);
                    ui.painter().galley(pos2(r.center().x, top), gal, ink);
                }
            }
            View::List | View::Details => {
                let mid = r.center().y;
                let i = Rect::from_center_size(pos2(r.left() + 18.0, mid), Vec2::splat(grid.icon));
                self.icons.paint(ui.painter(), i, &keys, Some(&e.path), fade);
                let wide: f32 = cols.iter().map(|c| c.1).sum();
                let left = r.left() + 34.0;
                let mut x = r.right() - 9.0 - wide;
                let end = if cols.is_empty() { r.right() - 6.0 } else { x - 8.0 };
                if renaming {
                    edit_at = Some(Rect::from_min_max(pos2(left - 4.0, mid - 12.0), pos2(end.min(left + 420.0), mid + 12.0)));
                } else {
                    line(ui, pos2(left, mid), Align2::LEFT_CENTER, &name, pal.font(12.5), ink, end - left);
                }
                for &(c, w) in cols {
                    let text = match c {
                        Col::From(_) => e.from.clone(),
                        Col::Date(_) => fmt::date(e.modified),
                        Col::Type => type_name(e),
                        Col::Size if e.is_dir => String::new(),
                        Col::Size => fmt::size(e.size),
                    };
                    let ink = pal.dim.gamma_multiply(fade.max(0.7));
                    if c == Col::Size {
                        line(ui, pos2(x + w - 12.0, mid), Align2::RIGHT_CENTER, &text, pal.font(12.0), ink, w - 16.0);
                    } else {
                        line(ui, pos2(x + 8.0, mid), Align2::LEFT_CENTER, &text, pal.font(12.0), ink, w - 18.0);
                    }
                    x += w;
                }
            }
            View::Tiles => {
                let i = Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), Vec2::splat(grid.icon));
                self.icons.paint(ui.painter(), i, &keys, Some(&e.path), fade);
                let left = i.right() + 10.0;
                let w = r.right() - left - 6.0;
                if renaming {
                    edit_at = Some(Rect::from_min_max(pos2(left - 4.0, r.top() + 6.0), pos2(r.right() - 4.0, r.top() + 29.0)));
                } else {
                    line(ui, pos2(left, r.center().y - 10.0 * pal.scale), Align2::LEFT_CENTER, &name, pal.font(12.5), ink, w);
                }
                line(ui, pos2(left, r.center().y + 10.0 * pal.scale), Align2::LEFT_CENTER, &type_name(e), pal.font(11.5), pal.dim, w);
            }
        }
        if let Some(b) = edit_at {
            self.rename_box(ui, b);
            return;
        }
        if e.is_dir && self.tab().place != Place::Bin && self.drop_here(ui, r, Target::Folder(e.path.clone()), 5) {
            return;
        }

        let (down, mods) = self.ctx.input(|i| (i.pointer.primary_pressed() || i.pointer.secondary_pressed(), i.modifiers));
        if resp.is_pointer_button_down_on() && down {
            ev.press = Some((e.path.clone(), mods));
        }
        if resp.clicked() && !mods.ctrl && !mods.shift {
            ev.click = Some(e.path.clone());
        }
        if resp.double_clicked() && !mods.ctrl && !mods.shift {
            ev.open = true;
        }
        if resp.middle_clicked() && e.is_dir {
            self.acts.push(Act::GoTab(Place::Folder(e.path.clone()), false));
        }
        if resp.secondary_clicked() {
            ev.menu = Some(e.path.clone());
        }
        if resp.drag_started_by(PointerButton::Primary) {
            ev.drag = true;
        }
        if view != View::Details && resp.hovered() && self.menu.is_none() {
            let tip = if e.is_dir { type_name(e) } else { format!("{}\n{}\n{}", type_name(e), fmt::size(e.size), fmt::date(e.modified)) };
            resp.on_hover_text_at_pointer(format!("{}\n{tip}", e.name));
        } else if self.tab().searching() && resp.hovered() && self.menu.is_none() {
            resp.on_hover_text_at_pointer(&e.path);
        }
    }

    fn rename_box(&mut self, ui: &mut Ui, r: Rect) {
        let Some(mut n) = self.rename.take() else { return };
        let pal = self.pal;
        ui.painter().rect(r, 4, pal.popup, Stroke::new(1.5, pal.accent), StrokeKind::Inside);
        let id = Id::unique("rename");
        let resp = self.edit(ui, r.shrink2(vec2(6.0, 2.0)), id, &mut n.text, "", 12.5);
        if n.fresh {
            n.fresh = false;
            resp.request_focus();
            // Select the name but not the extension, so typing keeps the file type.
            let dir = self.tab().list.iter().any(|e| e.path == n.path && e.is_dir);
            let ext = if dir { 0 } else { kinds::ext_of(&n.text).chars().count() };
            let len = n.text.chars().count();
            let end = if ext > 0 { len - ext - 1 } else { len };
            let mut st = TextEdit::load_state(&self.ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(end))));
            TextEdit::store_state(&self.ctx, id, st);
            self.typing = true;
            self.rename = Some(n);
        } else if self.ctx.input(|i| i.key_pressed(Key::Escape)) {
            // Cancelled: the old name stays.
        } else if self.ctx.input(|i| i.key_pressed(Key::Enter)) || !resp.has_focus() {
            self.acts.push(Act::Rename(n.path, n.text));
        } else {
            self.rename = Some(n);
        }
    }

    fn apply(&mut self, ev: Events, list: &[Entry], order: &[u32]) {
        let menu_open = self.menu.is_some();
        if let Some((p, m)) = ev.press
            && !menu_open
        {
            let t = self.tab_mut();
            if m.shift {
                let at = |q: &str| order.iter().position(|&i| list[i as usize].path == q);
                let a = t.anchor.as_deref().and_then(at).unwrap_or(0);
                let b = at(&p).unwrap_or(0);
                if !m.ctrl {
                    t.sel.clear();
                }
                t.sel.extend(order[a.min(b)..=a.max(b)].iter().map(|&i| list[i as usize].path.clone()));
                t.focus = Some(p);
            } else if m.ctrl {
                if !t.sel.remove(&p) {
                    t.sel.insert(p.clone());
                }
                t.focus = Some(p.clone());
                t.anchor = Some(p);
            } else if !t.sel.contains(&p) {
                t.select_only(&p);
            }
        }
        // Clicking one of several selected items picks just that one, but only on release,
        // so the whole group can still be dragged.
        if let Some(p) = ev.click
            && !menu_open
        {
            self.tab_mut().select_only(&p);
        }
        if ev.open {
            self.acts.push(Act::OpenSelected(false));
        }
        if let Some(p) = ev.menu {
            if !self.tab().sel.contains(&p) {
                self.tab_mut().select_only(&p);
            }
            self.open_menu(if self.tab().place == Place::Bin { MenuKind::Bin } else { MenuKind::Files }, None);
        }
        if ev.drag && self.tab().place != Place::Bin && self.tab().place != Place::Linux {
            let paths: Vec<String> = self.tab().selected().into_iter().map(|e| e.path).collect();
            if !paths.is_empty() {
                self.drag = Some(Drag { paths, target: None, tab_hover: None });
            }
        }
    }

    pub fn arrow_keys(&mut self) {
        let view = self.view();
        let t = self.tab();
        let n = t.order.len();
        if n == 0 || (t.place == Place::Home && !t.searching()) || self.ctx.input(|i| i.modifiers.alt || i.modifiers.ctrl) {
            return;
        }
        let w = self.pane_rect.left() - self.s.sidebar;
        let grid = Grid::new(view, w, n, self.pal.scale, self.s.compact);
        let page = ((self.pane_rect.height() / grid.cell.y) as usize).max(1) * grid.cols;
        let c = self.ctx.clone();
        let hit = |k: Key| c.input_mut(|i| i.consume_key(Modifiers::NONE, k) || i.consume_key(Modifiers::SHIFT, k));
        let shift = c.input(|i| i.modifiers.shift);
        let at = t.focus.as_ref().and_then(|f| t.index_of(f));
        let now = at.unwrap_or(0) as i64;
        let cols = grid.cols as i64;
        let mut to = None;
        for (k, d) in [
            (Key::ArrowDown, cols),
            (Key::ArrowUp, -cols),
            (Key::ArrowRight, if cols > 1 { 1 } else { 0 }),
            (Key::ArrowLeft, if cols > 1 { -1 } else { 0 }),
            (Key::PageDown, page as i64),
            (Key::PageUp, -(page as i64)),
            (Key::Home, i64::MIN / 2),
            (Key::End, i64::MAX / 2),
        ] {
            if hit(k) {
                // The first press picks the first item rather than jumping past it.
                to = Some(if at.is_none() && d.abs() < 1000 { 0 } else { now.saturating_add(d) });
            }
        }
        let Some(to) = to else { return };
        let to = if to < 0 && to > -1000 && cols > 1 { now } else { to.clamp(0, n as i64 - 1) } as usize;
        let l = t.shown();
        let order = t.order.clone();
        let path = |i: usize| l[order[i] as usize].path.clone();
        let p = path(to);
        let t = self.tab_mut();
        if shift {
            let a = t.anchor.as_deref().and_then(|q| order.iter().position(|&i| l[i as usize].path == q)).unwrap_or(to);
            t.sel = (a.min(to)..=a.max(to)).map(path).collect();
            t.focus = Some(p.clone());
            t.anchor.get_or_insert(p.clone());
        } else {
            t.select_only(&p);
        }
        t.reveal = Some(p);
    }

    /// The folder shown at a spot in the window, for files dropped from other programs.
    pub fn folder_at(&self, p: Pos2) -> Option<String> {
        let t = self.tab();
        if t.searching() || t.place == Place::Home || p.x < self.s.sidebar || p.x > self.pane_rect.left() {
            return None;
        }
        let view = self.view();
        let top = self.pane_rect.top() + if view == View::Details { 31.0 } else { 0.0 };
        if p.y < top || p.y > self.pane_rect.bottom() {
            return None;
        }
        let grid = Grid::new(view, self.pane_rect.left() - self.s.sidebar - 1.0, t.order.len(), self.pal.scale, self.s.compact);
        let q = pos2(p.x - self.s.sidebar - 1.0, p.y - top + t.scroll);
        let l = t.shown();
        grid.visible(q.y, q.y + 1.0).find(|&i| grid.at(i).contains(q)).map(|i| &l[t.order[i] as usize]).filter(|e| e.is_dir).map(|e| e.path.clone())
    }
}

#[derive(Default)]
struct Events {
    press: Option<(String, Modifiers)>,
    click: Option<String>,
    open: bool,
    menu: Option<String>,
    drag: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_covers_everything_once() {
        for view in View::STEPS {
            for n in [0usize, 1, 7, 1000] {
                let g = Grid::new(view, 900.0, n, 1.0, false);
                assert_eq!(g.visible(-50.0, g.height() + 50.0), 0..n, "{view:?}");
                for i in 0..n.min(60) {
                    let r = g.at(i);
                    assert!(r.left() >= 0.0 && r.right() <= 901.0, "{view:?} {i} {r:?}");
                    assert!(g.visible(r.top() + 2.0, r.bottom() - 2.0).contains(&i), "{view:?} {i}");
                    if i > 0 {
                        assert!(!g.at(i - 1).intersects(r), "{view:?} items overlap");
                    }
                }
            }
        }
    }

    #[test]
    fn only_draws_what_is_visible() {
        let g = Grid::new(View::Details, 900.0, 100_000, 1.0, false);
        assert!(g.visible(50_000.0, 50_700.0).len() < 30);
    }
}
