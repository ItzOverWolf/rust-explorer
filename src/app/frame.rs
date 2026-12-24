//! The window: background, tabs, address bar, toolbar, status bar and keyboard.
use super::tab::{Load, Place};
use super::widgets::*;
use super::*;
use crate::settings::Fit;
use crate::theme::{alpha, g};
use egui::*;

const TITLE: f32 = 40.0;
const NAV: f32 = 46.0;
const TOOLS: f32 = 46.0;
const STATUS: f32 = 26.0;

impl App {
    pub fn draw(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let max = self.ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        self.background(ui, full);
        let resizing = !max && self.edges(full);
        let was_typing = std::mem::take(&mut self.typing);

        self.title_bar(ui, rect(full.left(), full.top(), full.width(), TITLE), max, resizing);
        self.nav_bar(ui, rect(full.left(), full.top() + TITLE, full.width(), NAV));
        self.toolbar(ui, rect(full.left(), full.top() + TITLE + NAV, full.width(), TOOLS));
        let top = full.top() + TITLE + NAV + TOOLS;
        let bottom = full.bottom() - STATUS;
        let line = Stroke::new(1.0, self.pal.line);
        ui.painter().hline(full.x_range(), top, line);

        let side_w = self.s.sidebar.min(full.width() * 0.45);
        let side = Rect::from_min_max(pos2(full.left(), top + 1.0), pos2(full.left() + side_w, bottom));
        self.sidebar(ui, side);
        ui.painter().vline(side.right(), side.y_range(), line);
        self.split(ui, side.right(), side.y_range());

        let pane = if self.customizing { 330.0 } else if self.s.details_pane { 290.0 } else { 0.0 };
        let pane = if full.width() - side_w - pane < 260.0 { 0.0 } else { pane };
        let main = Rect::from_min_max(pos2(side.right() + 1.0, top + 1.0), pos2(full.right() - pane, bottom));
        self.pane_rect = Rect::from_min_max(pos2(main.right(), top + 1.0), pos2(full.right(), bottom));
        self.main(ui, main);
        if pane > 0.0 {
            ui.painter().vline(self.pane_rect.left(), self.pane_rect.y_range(), line);
            if self.customizing { self.customize_ui(ui, self.pane_rect) } else { self.details_ui(ui, self.pane_rect) }
        }
        self.status_bar(ui, rect(full.left(), bottom, full.width(), STATUS));
        self.menu_ui(full);
        self.nickname_ui(full);
        self.toast_ui(full);
        self.drag_ui(full);
        // Shortcuts with Alt come first: egui would also count Alt+Right as a plain Right.
        self.keys_anywhere();
        if !was_typing && !self.typing {
            self.keys();
        }
    }

    fn background(&mut self, ui: &Ui, full: Rect) {
        let p = ui.painter();
        let o = self.s.opacity;
        if let Some((_, Some(t))) = &self.picture {
            let z = t.resolution_vec2();
            let tint = Color32::WHITE.gamma_multiply(o);
            let unit = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            match self.s.picture_fit {
                Fit::Fill => {
                    let k = (full.width() / z.x).max(full.height() / z.y);
                    let part = vec2(full.width() / (z.x * k), full.height() / (z.y * k));
                    p.image(t.id(), full, Rect::from_center_size(pos2(0.5, 0.5), part), tint);
                }
                Fit::Whole => {
                    p.rect_filled(full, 0, alpha(self.pal.back, o));
                    let k = (full.width() / z.x).min(full.height() / z.y);
                    p.image(t.id(), Rect::from_center_size(full.center(), z * k), unit, tint);
                }
                Fit::Tile => {
                    let ppp = self.ctx.pixels_per_point();
                    p.image(t.id(), full, Rect::from_min_size(pos2(0.0, 0.0), full.size() * ppp / z), tint);
                }
            }
            p.rect_filled(full, 0, alpha(self.pal.back, self.s.picture_dim * o));
        } else {
            p.rect_filled(full, 0, alpha(self.pal.back, o));
        }
    }

    /// Lets the window be resized from its edges. Returns whether the mouse is on one.
    fn edges(&self, full: Rect) -> bool {
        use ResizeDirection as D;
        let Some(m) = self.ctx.input(|i| i.pointer.hover_pos()) else { return false };
        let (l, r) = (m.x < full.left() + 5.0, m.x > full.right() - 5.0);
        let (t, b) = (m.y < full.top() + 4.0, m.y > full.bottom() - 5.0);
        let (d, c) = match (l, r, t, b) {
            (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (D::NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (D::SouthWest, CursorIcon::ResizeNeSw),
            (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
            (true, ..) => (D::West, CursorIcon::ResizeHorizontal),
            (_, true, ..) => (D::East, CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (D::North, CursorIcon::ResizeVertical),
            (_, _, _, true) => (D::South, CursorIcon::ResizeVertical),
            _ => return false,
        };
        if self.drag.is_some() || self.tab().band.is_some() {
            return false;
        }
        self.ctx.set_cursor_icon(c);
        if self.ctx.input(|i| i.pointer.primary_pressed()) {
            self.ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
        true
    }

    fn split(&mut self, ui: &mut Ui, x: f32, y: Rangef) {
        let r = Rect::from_x_y_ranges((x - 3.0)..=(x + 4.0), y);
        let resp = ui.interact(r, Id::unique("split"), Sense::click_and_drag()).on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.s.sidebar = p.x.clamp(150.0, 420.0);
        }
        if resp.double_clicked() {
            self.s.sidebar = 216.0;
        }
        if resp.hovered() || resp.dragged() {
            ui.painter().vline(x, y, Stroke::new(2.0, alpha(self.pal.accent, 0.7)));
        }
    }

    // ---- Tabs --------------------------------------------------------------------------------

    fn title_bar(&mut self, ui: &mut Ui, r: Rect, max: bool, resizing: bool) {
        let pal = self.pal;
        ui.painter().rect_filled(r, 0, pal.strip);
        let empty = ui.interact(r, Id::unique("title"), Sense::click_and_drag());
        if empty.drag_started() && !resizing {
            self.ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if empty.double_clicked() {
            self.ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }

        let caption = 46.0 * 3.0;
        let room = r.width() - caption - 64.0;
        let n = self.tabs.len() as f32;
        let w = ((room - 8.0) / n).clamp(44.0, 232.0);
        let mut close = None;
        for i in 0..self.tabs.len() {
            let t = rect(r.left() + 8.0 + i as f32 * w, r.top() + 7.0, w - 3.0, r.height() - 7.0);
            let on = i == self.cur;
            let resp = ui.interact(t, Id::unique(("tab", self.tabs[i].id)), Sense::click_and_drag());
            let title = self.title(&self.tabs[i].place);
            resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, &title));
            let round = CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
            if on {
                // Cancels the strip's shade so the tab joins the toolbar below it.
                ui.painter().rect_filled(t, round, if pal.dark { Color32::from_white_alpha(20) } else { Color32::from_white_alpha(150) });
            } else if resp.hovered() {
                ui.painter().rect_filled(t, round, pal.hover);
            }
            let key = self.place_key(&self.tabs[i].place);
            let mid = t.center().y;
            let icon = Rect::from_center_size(pos2(t.left() + 19.0, mid), vec2(17.0, 17.0));
            self.icons.paint(ui.painter(), icon, &[key], None, 1.0);
            let show_close = w > 84.0 || on;
            if w > 70.0 {
                let ink = if on { pal.text } else { pal.dim };
                line(ui, pos2(t.left() + 35.0, mid), Align2::LEFT_CENTER, &title, pal.font(12.5), ink, w - 72.0);
            }
            if show_close {
                let c = Rect::from_center_size(pos2(t.right() - 17.0, mid), vec2(24.0, 24.0));
                let cr = ui.interact(c, Id::unique(("close", self.tabs[i].id)), Sense::click());
                cr.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Close {title}")));
                wash(ui, &pal, c, &cr, 5);
                glyph(ui, &pal, c.center(), g::CLOSE, 9.0, if on || cr.hovered() { pal.text } else { pal.dim });
                if cr.clicked() {
                    close = Some(i);
                }
            }
            if resp.middle_clicked() {
                close = Some(i);
            }
            if resp.is_pointer_button_down_on() && self.ctx.input(|i| i.pointer.primary_pressed()) && !on {
                self.acts.push(Act::SwitchTab(i));
            }
            if resp.secondary_clicked() {
                self.open_menu(MenuKind::Tab(i), None);
            }
            if resp.dragged()
                && let Some(p) = resp.interact_pointer_pos()
            {
                let to = (((p.x - r.left() - 8.0) / w).floor().max(0.0) as usize).min(self.tabs.len() - 1);
                if to != i {
                    self.acts.push(Act::MoveTab(i, to));
                }
            }
            // Holding files over a tab opens it, so they can be dropped inside.
            if let Some(d) = &mut self.drag
                && !on
                && self.ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| t.contains(p))
            {
                match d.tab_hover {
                    Some((k, at)) if k == i => {
                        if at.elapsed() > Duration::from_millis(550) {
                            d.tab_hover = None;
                            self.acts.push(Act::SwitchTab(i));
                        }
                    }
                    _ => d.tab_hover = Some((i, Instant::now())),
                }
                self.ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        if let Some(i) = close {
            self.acts.push(Act::CloseTab(i));
        }
        let plus = Rect::from_center_size(pos2(r.left() + 8.0 + n * w + 18.0, r.top() + 23.0), vec2(30.0, 30.0));
        if icon_button(ui, &pal, plus, g::PLUS, true, "New tab (Ctrl+T)").clicked() {
            self.acts.push(Act::NewTab);
        }

        let names = [(g::MINIMIZE, "Minimize"), (if max { g::RESTORE } else { g::MAXIMIZE }, if max { "Restore" } else { "Maximize" }), (g::CLOSE, "Close")];
        for (k, (s, name)) in names.iter().enumerate() {
            let b = rect(r.right() - caption + 46.0 * k as f32, r.top(), 46.0, 32.0);
            let resp = ui.interact(b, Id::unique(("cap", k)), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, *name));
            if k == 1 {
                let z = self.ctx.pixels_per_point();
                window::place_max_button([b.left(), b.top() + 5.0, b.right(), b.bottom()].map(|v| (v * z).round() as i32));
            }
            let hot = (resp.hovered() || k == 1 && window::max_button_hot()) && !resizing;
            if hot {
                let c = if k == 2 { Color32::from_rgb(196, 43, 28) } else { pal.hover };
                ui.painter().rect_filled(b, 0, c);
            }
            glyph(ui, &pal, b.center(), s, 10.0, if hot && k == 2 { Color32::WHITE } else { pal.text });
            if resp.clicked() && !resizing {
                self.ctx.send_viewport_cmd(match k {
                    0 => ViewportCommand::Minimized(true),
                    1 => ViewportCommand::Maximized(!max),
                    _ => ViewportCommand::Close,
                });
            }
        }
    }

    // ---- Address and search ------------------------------------------------------------------

    fn nav_bar(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let mid = r.center().y;
        let mut x = r.left() + 8.0;
        let t = self.tab();
        let (b, f, u) = (!t.back.is_empty() || t.searching(), !t.fwd.is_empty(), t.place.parent().is_some());
        for (s, on, tip, act) in [
            (g::BACK, b, "Back (Alt+Left)", Act::Back),
            (g::FORWARD, f, "Forward (Alt+Right)", Act::Forward),
            (g::UP, u, "Up one folder (Alt+Up)", Act::Up),
            (g::REFRESH, true, "Refresh (F5)", Act::Refresh),
        ] {
            if icon_button(ui, &pal, rect(x, mid - 17.0, 36.0, 34.0), s, on, tip).clicked() {
                self.acts.push(act);
            }
            x += 39.0;
        }
        let search_w = (r.width() * 0.26).clamp(150.0, 330.0);
        let addr = Rect::from_min_max(pos2(x + 5.0, mid - 17.0), pos2(r.right() - search_w - 18.0, mid + 17.0));
        let find = rect(r.right() - search_w - 10.0, mid - 17.0, search_w, 34.0);
        self.address_bar(ui, addr);
        self.search_box(ui, find);
    }

    fn crumbs(&self) -> Vec<(String, Place)> {
        let mut v = vec![];
        let mut p = Some(self.tab().place.clone());
        while let Some(q) = p {
            if q == Place::Home {
                break;
            }
            v.push((self.title(&q), q.clone()));
            // "Pictures › Holiday" reads better than the whole path from the drive down.
            if let Place::Folder(f) = &q
                && self.known().iter().any(|k| k.1.eq_ignore_ascii_case(f))
            {
                break;
            }
            p = q.parent();
        }
        v.reverse();
        v
    }

    fn address_bar(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        ui.painter().rect_filled(r, 5, pal.field);
        let id = Id::unique("address");
        if let Some((mut text, fresh)) = self.address.take() {
            let resp = self.edit(ui, r.shrink2(vec2(12.0, 5.0)), id, &mut text, "Type a folder, like C:\\Games or %APPDATA%", 13.0);
            if fresh {
                resp.request_focus();
                let mut st = TextEdit::load_state(&self.ctx, id).unwrap_or_default();
                st.cursor.set_char_range(Some(text::CCursorRange::select_all_str(&text)));
                TextEdit::store_state(&self.ctx, id, st);
                self.typing = true;
            }
            ui.painter().hline((r.left() + 4.0)..=(r.right() - 4.0), r.bottom() - 1.0, Stroke::new(2.0, pal.accent));
            if self.ctx.input(|i| i.key_pressed(Key::Enter)) && !fresh {
                match Place::parse(&text) {
                    Some(p) => self.acts.push(Act::Go(p)),
                    None if std::path::Path::new(text.trim_matches('"')).is_file() => self.acts.push(Act::Reveal(text.trim_matches('"').into())),
                    None => {
                        self.say("That folder doesn't exist.", true);
                        self.address = Some((text, true));
                    }
                }
            } else if fresh || resp.has_focus() {
                self.address = Some((text, false));
            }
            return;
        }
        let whole = ui.interact(r, id.with("bar"), Sense::click());
        if whole.clicked() {
            self.acts.push(Act::EditAddress);
        }
        let mid = r.center().y;
        let mut x = r.left() + 4.0;
        let home = rect(x, r.top() + 3.0, 32.0, 28.0);
        if icon_button(ui, &pal, home, g::HOME, true, "Home").clicked() {
            self.acts.push(Act::Go(Place::Home));
        }
        x += 34.0;
        let all = self.crumbs();
        let widths: Vec<f32> = all.iter().map(|c| {
            ui.painter().layout_no_wrap(c.0.clone(), pal.font(13.0), pal.text).size().x.min(220.0) + 16.0
        }).collect();
        // Long paths lose their beginning, never the folder you are in.
        let room = r.right() - x - 30.0;
        let mut first = 0;
        while first + 1 < all.len() && widths[first..].iter().map(|w| w + 18.0).sum::<f32>() > room {
            first += 1;
        }
        if all.is_empty() {
            glyph(ui, &pal, pos2(x + 6.0, mid), g::RIGHT, 9.0, pal.dim);
            line(ui, pos2(x + 24.0, mid), Align2::LEFT_CENTER, "Home", pal.font(13.0), pal.text, 200.0);
        }
        for (i, (name, place)) in all.into_iter().enumerate().skip(first) {
            glyph(ui, &pal, pos2(x + 7.0, mid), if i == first && first > 0 { "\u{E712}" } else { g::RIGHT }, 9.0, pal.dim);
            x += 16.0;
            let w = widths[i].min(r.right() - x - 4.0);
            let c = rect(x, r.top() + 3.0, w, 28.0);
            let resp = ui.interact(c, id.with(("crumb", i)), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            wash(ui, &pal, c, &resp, 4);
            line(ui, pos2(x + 8.0, mid), Align2::LEFT_CENTER, &name, pal.font(13.0), pal.text, w - 14.0);
            if resp.clicked() {
                self.acts.push(Act::Go(place.clone()));
            }
            if resp.middle_clicked() {
                self.acts.push(Act::GoTab(place.clone(), false));
            }
            if let Some(f) = place.folder() {
                self.drop_here(ui, c, Target::Folder(f.to_string()), 4);
            }
            x += w + 2.0;
        }
    }

    fn search_box(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        ui.painter().rect_filled(r, 5, pal.field);
        let id = Id::unique("search");
        let hint = match &self.tab().place {
            Place::Folder(_) if !self.s.search_everywhere => format!("Search {}", self.title(&self.tab().place)),
            _ => "Search everything".into(),
        };
        let mut text = std::mem::take(&mut self.tab_mut().search);
        let resp = self.edit(ui, Rect::from_min_max(r.min + vec2(12.0, 5.0), r.max - vec2(34.0, 5.0)), id, &mut text, &hint, 13.0);
        self.tab_mut().search = text;
        if std::mem::take(&mut self.want_search) {
            resp.request_focus();
            self.typing = true;
        }
        if resp.changed() {
            self.start_search();
        }
        if resp.has_focus() {
            ui.painter().hline((r.left() + 4.0)..=(r.right() - 4.0), r.bottom() - 1.0, Stroke::new(2.0, pal.accent));
        }
        let b = rect(r.right() - 32.0, r.top() + 3.0, 28.0, 28.0);
        if self.tab().search.is_empty() {
            glyph(ui, &pal, b.center(), g::SEARCH, 13.0, pal.dim);
        } else if icon_button(ui, &pal, b, g::CLOSE, true, "Clear search (Esc)").clicked() {
            self.clear_search();
        }
        // Down or Enter moves from the box into the results.
        let (esc, go) = self.ctx.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::Enter)));
        if resp.lost_focus() && esc {
            self.clear_search();
        } else if (resp.has_focus() || resp.lost_focus()) && go && self.tab().searching() {
            resp.surrender_focus();
            let t = self.tab_mut();
            let l = t.shown();
            if let Some(p) = t.order.first().map(|&i| l[i as usize].path.clone())
                && t.sel.is_empty()
            {
                t.select_only(&p);
            }
        }
    }

    pub fn clear_search(&mut self) {
        self.tab_mut().search.clear();
        self.start_search();
    }

    // ---- Toolbar -----------------------------------------------------------------------------

    fn toolbar(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let mid = r.center().y - 1.0;
        let mut x = r.left() + 8.0;
        let t = self.tab();
        let (folder, bin) = (t.place.folder().is_some(), t.place == Place::Bin);
        let n = t.sel.len();
        let some = n > 0 && !bin && t.place != Place::Home;
        let wide = r.width() > 860.0;
        let word = |w: &'static str| if wide { w } else { "" };
        let mut menu = None;

        let b = tool(ui, &pal, &mut x, mid, g::NEW, "New", true, folder, false, "Create a new folder or file");
        if b.clicked() {
            menu = Some((MenuKind::New, b.rect));
        }
        separator(ui, &pal, &mut x, mid);
        for (s, on, tip, act) in [
            (g::CUT, some, "Cut (Ctrl+X)", Act::Cut),
            (g::COPY, some, "Copy (Ctrl+C)", Act::Copy),
            (g::PASTE, folder && self.can_paste, "Paste (Ctrl+V)", Act::Paste(None)),
            (g::RENAME, some && n == 1, "Rename (F2)", Act::StartRename),
            (g::SHARE, some, "Share", Act::Share),
            (g::DELETE, some, "Delete to Recycle Bin (Del)", Act::Delete),
        ] {
            if tool(ui, &pal, &mut x, mid, s, "", false, on, false, tip).clicked() {
                self.acts.push(act);
            }
        }
        if bin {
            separator(ui, &pal, &mut x, mid);
            if tool(ui, &pal, &mut x, mid, g::RESTORE_ITEM, "Restore", false, n > 0, false, "Put back where it came from").clicked() {
                self.acts.push(Act::Restore);
            }
            if tool(ui, &pal, &mut x, mid, g::DELETE, "Empty Recycle Bin", false, self.bin_count > 0, false, "Erase everything in the Recycle Bin").clicked() {
                self.acts.push(Act::EmptyBin);
            }
        }
        separator(ui, &pal, &mut x, mid);
        let list = self.tab().place != Place::Home || self.tab().searching();
        let filtered = !self.tab().only.is_empty();
        for (s, w, kind, tip, on, lit) in [
            (g::SORT, "Sort", MenuKind::Sort, "Change the order", list, false),
            (g::VIEW, "View", MenuKind::View, "Change how items look", list && !bin && !self.tab().searching(), false),
            (g::FILTER, "Filter", MenuKind::Filter, "Show only some kinds of files", list, filtered),
        ] {
            let b = tool(ui, &pal, &mut x, mid, s, word(w), true, on, lit, tip);
            if b.clicked() {
                menu = Some((kind, b.rect));
            }
        }
        separator(ui, &pal, &mut x, mid);
        let b = tool(ui, &pal, &mut x, mid, g::MORE, "", false, true, false, "More");
        if b.clicked() {
            menu = Some((MenuKind::More, b.rect));
        }

        let dw = if wide { 36.0 + 8.0 + ui.painter().layout_no_wrap("Details".into(), pal.font(12.5), pal.text).size().x } else { 36.0 };
        let mut x2 = r.right() - dw - 10.0;
        if tool(ui, &pal, &mut x2, mid, g::PANE, word("Details"), false, true, self.s.details_pane && !self.customizing, "Show details of the selected item").clicked() {
            self.acts.push(Act::DetailsPane);
        }
        let mut x3 = r.right() - dw - 52.0;
        if x3 > x && tool(ui, &pal, &mut x3, mid, g::PALETTE, "", false, true, self.customizing, "Customize colors, transparency and background").clicked() {
            self.acts.push(Act::Customize);
        }
        if let Some((k, b)) = menu {
            self.open_menu(k, Some(b.left_bottom() + vec2(0.0, 4.0)));
        }
    }

    // ---- Status bar --------------------------------------------------------------------------

    fn status_bar(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, pal.line));
        let mid = r.center().y;
        let t = self.tab();
        let mut left = match (&t.place, t.searching()) {
            (Place::Home, false) => format!("{} drives", self.drives.len()),
            _ => fmt::items(t.order.len()),
        };
        if !t.sel.is_empty() {
            let sel = t.selected();
            let size: u64 = sel.iter().map(|e| e.size).sum();
            left += &format!("     {} selected", fmt::items(sel.len()));
            if size > 0 && !sel.iter().any(|e| e.is_dir) {
                left += &format!("     {}", fmt::size(size));
            }
        }
        line(ui, pos2(r.left() + 14.0, mid), Align2::LEFT_CENTER, &left, pal.font(11.5), pal.dim, r.width() * 0.6);
        let mut x = r.right() - 8.0;
        let (now, can) = (self.view().nearest(), self.look_of().is_some());
        for (v, s, tip) in [(View::LARGE, g::VIEW, "Large icons"), (View::Details, "\u{E8FD}", "Details list")] {
            let b = rect(x - 26.0, r.top() + 2.0, 26.0, 22.0);
            x -= 29.0;
            if !can {
                continue;
            }
            if now == v {
                ui.painter().rect_filled(b, 4, pal.field);
            }
            let resp = ui.interact(b, Id::unique(("quick", tip)), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip));
            wash(ui, &pal, b, &resp, 4);
            glyph(ui, &pal, b.center(), s, 12.0, if now == v { pal.accent } else { pal.dim });
            if resp.on_hover_text(tip).clicked() {
                self.acts.push(Act::SetView(v));
            }
        }
        let (n, st) = self.engine.status();
        let text = match st {
            index::State::Ready => format!("Search ready: {} items", fmt::count(n)),
            index::State::Refreshing => format!("Search ready: {} items, checking for changes", fmt::count(n)),
            _ => format!("Getting search ready: {} items so far", fmt::count(n)),
        };
        if st != index::State::Ready {
            self.ctx.request_repaint_after(Duration::from_millis(250));
        }
        if r.width() > 700.0 {
            line(ui, pos2(x - 10.0, mid), Align2::RIGHT_CENTER, &text, pal.font(11.5), pal.faint, r.width() * 0.5);
        }
    }

    // ---- Messages and dragging ---------------------------------------------------------------

    fn toast_ui(&mut self, full: Rect) {
        let Some(t) = &self.toast else { return };
        let left = t.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.toast = None;
            return;
        }
        self.ctx.request_repaint_after(left);
        let (text, bad, undo) = (t.text.clone(), t.bad, t.undo);
        let pal = self.pal;
        let mut done = false;
        Area::new(Id::unique("toast")).order(Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -STATUS - 14.0)).show(&self.ctx.clone(), |ui| {
            Frame::new().fill(pal.popup).stroke(Stroke::new(1.0, pal.line)).corner_radius(8).inner_margin(Margin::symmetric(14, 9)).shadow(ui.visuals().popup_shadow).show(ui, |ui| {
                ui.set_max_width(full.width() * 0.7);
                ui.horizontal(|ui| {
                    if bad {
                        ui.label(RichText::new(g::ERROR).font(pal.glyphs(15.0)).color(pal.danger));
                    }
                    ui.label(RichText::new(text).font(pal.font(12.5)));
                    if undo && ui.add(Button::new(RichText::new("Undo").font(pal.bold(12.5)).color(pal.accent)).frame(false)).clicked() {
                        done = true;
                    }
                });
            });
        });
        if done {
            self.acts.push(Act::Undo);
        }
    }

    /// Marks a spot where dragged files can be let go.
    pub fn drop_here(&mut self, ui: &Ui, r: Rect, to: Target, round: u8) -> bool {
        let Some(d) = &mut self.drag else { return false };
        let Some(m) = self.ctx.input(|i| i.pointer.latest_pos()) else { return false };
        if !r.contains(m) || !ui.clip_rect().contains(m) {
            return false;
        }
        if let Target::Folder(f) = &to
            && d.paths.iter().any(|p| p.eq_ignore_ascii_case(f))
        {
            return false;
        }
        d.target = Some(to);
        ui.painter().rect(r, round, self.pal.select, Stroke::new(1.0, self.pal.accent), StrokeKind::Inside);
        true
    }

    fn drag_ui(&mut self, full: Rect) {
        let (m, up, esc, mods) = self.ctx.input(|i| (i.pointer.latest_pos(), !i.pointer.primary_down(), i.key_pressed(Key::Escape), i.modifiers));
        let copy = if mods.ctrl { Some(true) } else if mods.shift { Some(false) } else { None };
        // Files dropped in from another program.
        let dropped: Vec<String> = self.ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_string_lossy().into_owned()).filter(|p| !p.is_empty()).collect());
        if !dropped.is_empty() {
            let ours = self.dragged_out.take().filter(|d| d.1.elapsed() < Duration::from_secs(3)).is_some_and(|d| d.0 == dropped);
            let (x, y) = window::mouse_in(self.hwnd);
            let k = self.ctx.pixels_per_point();
            let to = self.folder_at(pos2(x as f32 / k, y as f32 / k)).or_else(|| self.tab().place.folder().map(String::from));
            match to {
                // From outside we always copy, so nothing disappears from where it was.
                Some(to) => self.acts.push(Act::Drop { paths: dropped, to: Target::Folder(to), copy: if ours { copy } else { Some(copy != Some(false)) } }),
                None => self.say("Open a folder first, then drop files into it.", false),
            }
        }
        let Some(d) = &mut self.drag else { return };
        if esc {
            self.drag = None;
            return;
        }
        let target = d.target.take();
        if up {
            let paths = std::mem::take(&mut d.paths);
            self.drag = None;
            if let Some(to) = target {
                self.acts.push(Act::Drop { paths, to, copy });
            }
            return;
        }
        let Some(m) = m else { return };
        if !full.expand(2.0).contains(m) {
            // Left the window: Windows takes over so other programs can receive the files.
            let paths = std::mem::take(&mut d.paths);
            self.drag = None;
            shell::drag::drag_out(&paths, self.hwnd);
            self.dragged_out = Some((paths, Instant::now()));
            // The button was let go while Windows was in charge; make sure we know that too.
            self.ctx.input_mut(|i| i.raw.events.push(Event::PointerGone));
            self.acts.push(Act::Refresh);
            return;
        }
        let n = d.paths.len();
        let first = d.paths[0].clone();
        let verb = match &target {
            Some(Target::Bin) => "Delete".to_string(),
            Some(Target::Pins) => "Pin to sidebar".into(),
            Some(Target::Folder(f)) => {
                let other = first.get(..2).map(str::to_ascii_lowercase) != f.get(..2).map(str::to_ascii_lowercase);
                format!("{} to {}", if copy.unwrap_or(other) { "Copy" } else { "Move" }, self.title(&Place::Folder(f.clone())))
            }
            None => String::new(),
        };
        let p = self.ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("ghost")));
        let pal = self.pal;
        let text = if n == 1 { name_of(&first).to_string() } else { fmt::items(n) };
        let gal = p.layout_no_wrap(if verb.is_empty() { text } else { format!("{text}   {verb}") }, pal.font(12.5), pal.text);
        let r = Rect::from_min_size(m + vec2(14.0, 14.0), gal.size() + vec2(22.0, 14.0));
        let r = r.translate(vec2((full.right() - 6.0 - r.right()).min(0.0), (full.bottom() - 6.0 - r.bottom()).min(0.0)));
        p.rect(r, 7, pal.popup, Stroke::new(1.0, if target.is_some() { pal.accent } else { pal.line }), StrokeKind::Inside);
        p.galley(r.min + vec2(11.0, 7.0), gal, pal.text);
        self.ctx.request_repaint();
    }

    // ---- Keyboard ----------------------------------------------------------------------------

    fn keys_anywhere(&mut self) {
        let c = self.ctx.clone();
        let hit = |m: Modifiers, k: Key| c.input_mut(|i| i.consume_key(m, k));
        let (ctrl, none) = (Modifiers::CTRL, Modifiers::NONE);
        if hit(ctrl | Modifiers::SHIFT, Key::Tab) {
            self.acts.push(Act::SwitchTab((self.cur + self.tabs.len() - 1) % self.tabs.len()));
        }
        if hit(ctrl, Key::Tab) {
            self.acts.push(Act::SwitchTab((self.cur + 1) % self.tabs.len()));
        }
        if hit(ctrl, Key::T) {
            self.acts.push(Act::NewTab);
        }
        if hit(ctrl, Key::W) {
            self.acts.push(Act::CloseTab(self.cur));
        }
        if hit(ctrl, Key::L) || hit(Modifiers::ALT, Key::D) {
            self.acts.push(Act::EditAddress);
        }
        if hit(ctrl, Key::F) || hit(ctrl, Key::E) || hit(none, Key::F3) {
            self.acts.push(Act::FocusSearch);
        }
        if hit(none, Key::F5) || hit(ctrl, Key::R) {
            self.acts.push(Act::Refresh);
        }
        if hit(ctrl, Key::Comma) {
            self.acts.push(Act::Customize);
        }
        for (k, a) in [(Key::ArrowLeft, Act::Back), (Key::ArrowRight, Act::Forward), (Key::ArrowUp, Act::Up)] {
            if hit(Modifiers::ALT, k) {
                self.acts.push(a);
            }
        }
        let (b, f) = c.input(|i| (i.pointer.button_pressed(PointerButton::Extra1), i.pointer.button_pressed(PointerButton::Extra2)));
        if b {
            self.acts.push(Act::Back);
        }
        if f {
            self.acts.push(Act::Forward);
        }
    }

    fn keys(&mut self) {
        if self.menu.is_some() || self.nickname.is_some() || self.rename.is_some() {
            return;
        }
        let c = self.ctx.clone();
        let hit = |m: Modifiers, k: Key| c.input_mut(|i| i.consume_key(m, k));
        let (ctrl, none, shift) = (Modifiers::CTRL, Modifiers::NONE, Modifiers::SHIFT);
        if hit(ctrl | shift, Key::N) {
            self.acts.push(Act::NewFolder);
        }
        if hit(ctrl | shift, Key::C) {
            self.acts.push(Act::CopyPath);
        }
        let ctrl_keys = [(Key::C, Act::Copy), (Key::X, Act::Cut), (Key::V, Act::Paste(None)), (Key::Z, Act::Undo), (Key::A, Act::SelectAll), (Key::D, Act::Delete)];
        for (k, a) in ctrl_keys {
            if hit(ctrl, k) {
                self.acts.push(a);
            }
        }
        if hit(none, Key::F2) {
            self.acts.push(Act::StartRename);
        }
        if hit(none, Key::Delete) {
            self.acts.push(Act::Delete);
        }
        if hit(none, Key::Backspace) {
            self.acts.push(Act::Back);
        }
        if hit(ctrl, Key::Enter) {
            self.acts.push(Act::OpenSelected(true));
        }
        if hit(Modifiers::ALT, Key::Enter) {
            self.acts.push(Act::Properties(self.tab().selected().into_iter().map(|e| e.path).collect()));
        }
        if hit(none, Key::Enter) {
            self.acts.push(Act::OpenSelected(false));
        }
        if hit(none, Key::Escape) {
            if self.tab().searching() { self.clear_search() } else { self.acts.push(Act::SelectNone) }
        }
        if matches!(self.tab().load, Load::Failed(_)) {
            return;
        }
        self.arrow_keys();
        self.type_ahead();
    }

    /// Typing letters jumps to the first name that starts with them.
    fn type_ahead(&mut self) {
        let typed: String = self.ctx.input(|i| {
            if i.modifiers.ctrl || i.modifiers.alt {
                return String::new();
            }
            i.events.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect()
        });
        if typed.trim().is_empty() && !(typed == " " && self.tab().typed.1.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let t = self.tab_mut();
        if t.typed.1.elapsed() > Duration::from_secs(1) {
            t.typed.0.clear();
        }
        t.typed = (std::mem::take(&mut t.typed.0) + &typed.to_lowercase(), Instant::now());
        let word = t.typed.0.clone();
        let l = t.shown();
        let n = t.order.len();
        if n == 0 {
            return;
        }
        // The same letter again steps through every name that starts with it.
        let same = word.chars().all(|c| Some(c) == word.chars().next());
        let (key, skip) = if same { (word.chars().next().unwrap().to_string(), 1) } else { (word, 0) };
        let at = t.focus.as_ref().and_then(|f| t.index_of(f)).map_or(0, |i| i + skip);
        let next = (0..n).map(|k| (at + k) % n).find(|&k| l[t.order[k] as usize].name.to_lowercase().starts_with(&key));
        if let Some(k) = next {
            let p = l[t.order[k] as usize].path.clone();
            t.select_only(&p);
            t.reveal = Some(p);
        }
    }
}
