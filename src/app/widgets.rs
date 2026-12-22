//! Small drawing helpers shared by every part of the window.
use super::App;
use crate::theme::{Palette, g};
use egui::*;

pub fn area(ui: &mut Ui, r: Rect, salt: &str) -> Ui {
    let mut c = ui.new_child(UiBuilder::new().max_rect(r).id_salt(salt).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(r.intersect(ui.clip_rect()));
    c
}

/// One line of text, shortened with … if it doesn't fit.
pub fn line(ui: &Ui, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let mut job = text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = text::TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let gal = ui.painter().layout_job(job);
    let r = anchor.anchor_size(pos, gal.size());
    ui.painter().galley(r.min, gal, color);
    r
}

pub fn glyph(ui: &Ui, pal: &Palette, center: Pos2, s: &str, size: f32, color: Color32) {
    ui.painter().text(center, Align2::CENTER_CENTER, s, pal.glyphs(size), color);
}

pub fn wash(ui: &Ui, pal: &Palette, r: Rect, resp: &Response, radius: u8) {
    let c = if resp.is_pointer_button_down_on() {
        pal.press
    } else if resp.hovered() {
        pal.hover
    } else {
        return;
    };
    ui.painter().rect_filled(r, radius, c);
}

/// A square button with one symbol.
pub fn icon_button(ui: &mut Ui, pal: &Palette, r: Rect, s: &str, on: bool, tip: &str) -> Response {
    let resp = ui.interact(r, ui.scope_id().with(("ib", s, tip)), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, tip));
    if on {
        wash(ui, pal, r, &resp, 5);
    }
    glyph(ui, pal, r.center(), s, if s == g::CLOSE { 10.0 } else { 15.0 }, if on { pal.text } else { pal.faint.gamma_multiply(0.6) });
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// A toolbar button: symbol, optional words, optional arrow. Returns its response; `x` moves along.
#[allow(clippy::too_many_arguments)]
pub fn tool(ui: &mut Ui, pal: &Palette, x: &mut f32, mid: f32, s: &str, words: &str, arrow: bool, on: bool, lit: bool, tip: &str) -> Response {
    let gal = (!words.is_empty()).then(|| ui.painter().layout_no_wrap(words.to_string(), pal.font(12.5), pal.text));
    let w = 36.0 + gal.as_ref().map_or(0.0, |t| t.size().x + 8.0) + if arrow { 14.0 } else { 0.0 };
    let r = Rect::from_min_size(pos2(*x, mid - 17.0), vec2(w, 34.0));
    *x += w + 3.0;
    let resp = ui.interact(r, ui.scope_id().with(("tool", s, tip)), if on { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, tip));
    if lit {
        ui.painter().rect_filled(r, 5, pal.field);
    }
    if on {
        wash(ui, pal, r, &resp, 5);
    }
    let ink = if on { pal.text } else { pal.faint.gamma_multiply(0.7) };
    let mark = if on && matches!(s, g::CUT | g::COPY | g::PASTE | g::RENAME | g::SHARE | g::NEW | g::SORT | g::PANE | g::PALETTE) || lit { pal.accent } else { ink };
    glyph(ui, pal, pos2(r.left() + 18.0, mid), s, 16.0, mark);
    let mut at = r.left() + 34.0;
    if let Some(t) = gal {
        let z = t.size();
        ui.painter().galley_with_override_text_color(pos2(at, mid - z.y / 2.0), t, ink);
        at += z.x + 9.0;
    }
    if arrow {
        glyph(ui, pal, pos2(at + 2.0, mid + 1.0), g::DOWN, 8.0, if on { pal.dim } else { ink });
    }
    resp.on_hover_text(tip)
}

pub fn separator(ui: &Ui, pal: &Palette, x: &mut f32, mid: f32) {
    ui.painter().vline(*x + 5.0, (mid - 14.0)..=(mid + 14.0), Stroke::new(1.0, pal.line));
    *x += 12.0;
}

impl App {
    /// A text box that knows how to share the keyboard with the rest of the app.
    pub fn edit(&mut self, ui: &mut Ui, r: Rect, id: Id, text: &mut String, hint: &str, size: f32) -> Response {
        let hint = RichText::new(hint).color(self.pal.dim);
        let t = TextEdit::singleline(text)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .font(self.pal.font(size))
            .hint_text(hint)
            .desired_width(r.width())
            .align(Align2::LEFT_CENTER);
        let resp = ui.place(r, t);
        self.typing |= resp.has_focus();
        resp
    }
}
