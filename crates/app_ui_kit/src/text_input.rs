//! The ONE field for typing: values, names, search.

use crate::tokens::{self, Type};
use crate::{keys, paint};
use egui::{Align, FontSelection, Id, Rect, Response, TextEdit, Ui, UiBuilder};

/// What came out of it this time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typing {
    Going,
    /// Enter, or he clicked somewhere else.
    Done,
    /// Esc.
    Dropped,
}

/// Draws the field with no edge of its own.
pub fn bare(ui: &mut Ui, id: Id, rect: Rect, text: &mut String, look: Type, align: Align) -> Response {
    let field = TextEdit::singleline(text)
        .id(id)
        .font(FontSelection::FontId(look.font()))
        .text_color(tokens::TEXT)
        .frame(egui::Frame::NONE)
        .margin(0.0)
        .align(egui::Align2([align, Align::Center]))
        .desired_width(rect.width());
    let mut inside = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(id));
    inside.add_sized(rect.size(), field)
}

/// Opens over a value or a name: everything is marked, Enter keeps it, Esc drops it.
pub fn over(ui: &mut Ui, id: Id, rect: Rect, text: &mut String, look: Type, align: Align) -> Typing {
    let first = !ui.ctx().memory(|m| m.has_focus(id)) && !ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::SURFACE);
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::ACCENT);
    let response = bare(ui, id, rect.shrink2(egui::vec2(tokens::SPACE_1, 0.0)), text, look, align);
    if first {
        response.request_focus();
        mark_all(ui, id, text.chars().count());
        ui.ctx().data_mut(|d| d.insert_temp(id, true));
        return Typing::Going;
    }
    if !response.lost_focus() {
        return Typing::Going;
    }
    ui.ctx().data_mut(|d| d.remove::<bool>(id));
    if keys::escaped(ui.ctx()) { Typing::Dropped } else { Typing::Done }
}

fn mark_all(ui: &Ui, id: Id, letters: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(letters))));
    TextEdit::store_state(ui.ctx(), id, state);
}
