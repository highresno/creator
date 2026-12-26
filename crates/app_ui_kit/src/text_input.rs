//! The ONE field for typing: values, names, search.

use crate::board::on_screen;
use crate::tokens::{self, Type};
use crate::{keys, paint};
use egui::{Align, Context, FontSelection, Id, Rect, Response, TextEdit, Ui, UiBuilder};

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

/// The field on top of a list that he can search in. It has the keyboard as long as the list is open. `hint` stands
/// there until he writes. `true` = he wrote.
pub fn search(ui: &mut Ui, id: Id, rect: Rect, text: &mut String, hint: &str) -> bool {
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface());
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::accent());
    let inside = rect.shrink2(egui::vec2(tokens::SPACE_2, 0.0));
    if text.is_empty() {
        paint::text_in(ui.painter(), inside, egui::Align2::LEFT_CENTER, hint, Type::Menu, tokens::TEXT_MUTED);
    }
    let response = bare(ui, id, inside, text, Type::Menu, Align::LEFT);
    if !response.has_focus() {
        response.request_focus();
    }
    response.changed()
}

/// Opens over a value or a name: everything is marked, Enter keeps it, Esc drops it.
pub fn over(ui: &mut Ui, id: Id, rect: Rect, text: &mut String, look: Type, align: Align) -> Typing {
    let first = !ui.ctx().memory(|m| m.has_focus(id)) && !ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface());
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::accent());
    let response = bare(ui, id, rect.shrink2(egui::vec2(tokens::SPACE_1, 0.0)), text, look, align);
    if first {
        response.request_focus();
        mark_all(ui, id, text.chars().count());
        ui.ctx().data_mut(|d| d.insert_temp(id, true));
        return Typing::Going;
    }
    let place = on_screen(ui, rect);
    ui.ctx().data_mut(|d| d.insert_temp(typed_in(), place));
    // A press beside it ends it at once, before the press does something to what he types in.
    let beside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| place.contains(p)));
    if beside {
        response.surrender_focus();
    } else if !response.lost_focus() {
        return Typing::Going;
    }
    ui.ctx().data_mut(|d| d.remove::<bool>(id));
    ui.ctx().data_mut(|d| d.remove::<Rect>(typed_in()));
    if keys::escaped(ui.ctx()) { Typing::Dropped } else { Typing::Done }
}

/// One line of words that he can change where they stand: a press opens them. Gives the field while he does not type, and
/// what he has written when he is done and it is something else.
pub fn field(ui: &mut Ui, id: Id, rect: Rect, was: &str) -> (Option<Response>, Option<String>) {
    if let Some(mut typed) = ui.ctx().data(|d| d.get_temp::<String>(id)) {
        let how = over(ui, id.with("field"), rect, &mut typed, Type::Label, Align::LEFT);
        ui.ctx().data_mut(|d| match how {
            Typing::Going => _ = d.insert_temp(id, typed.clone()),
            Typing::Done | Typing::Dropped => d.remove::<String>(id),
        });
        return (None, Some(typed).filter(|t| matches!(how, Typing::Done) && t != was));
    }
    let response = ui.interact(rect, id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text);
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
    let edge = if response.hovered() { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL };
    paint::frame(ui.painter(), rect, tokens::RADIUS, edge);
    let inside = rect.shrink2(egui::vec2(tokens::SPACE_1, 0.0));
    paint::text_in(ui.painter(), inside, egui::Align2::LEFT_CENTER, was, Type::Label, tokens::TEXT);
    if response.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id, was.to_owned()));
    }
    (Some(response), None)
}

/// Letters came since the last picture, also when they make the same words again.
pub(crate) fn is_written(ui: &Ui) -> bool {
    ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Paste(_))))
}

/// He types in the picture and not in a field. The window then takes letters that are put together, and shows what there
/// is to choose from by the caret.
pub fn writing_at(ui: &Ui, caret: Rect) {
    let on_screen = on_screen(ui, caret);
    ui.ctx().output_mut(|o| {
        o.ime = Some(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Normal,
            rect: on_screen,
            cursor_rect: on_screen,
            should_interrupt_composition: false,
        });
    });
}

fn typed_in() -> Id {
    Id::unique("the_field_he_types_in")
}

/// Where the field is that he types in. The panel around it is drawn first, so that a press in another panel finds
/// what he wrote already kept.
pub fn place(ctx: &Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(typed_in())).filter(|_| ctx.text_edit_focused())
}

/// Ends typing from the inside, as when another field takes over.
pub(crate) fn leave(ui: &Ui, id: Id) {
    ui.ctx().memory_mut(|m| m.surrender_focus(id));
    ui.ctx().data_mut(|d| d.remove::<bool>(id));
}

/// What was pressed while he writes code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodeKeys {
    pub done: bool,
    pub dropped: bool,
    /// Tab: the word that is lit goes in.
    pub take: bool,
    pub step: i32,
}

/// Several lines of code. `marked` follows him: where what he marks begins, and the caret. `put` places it and gives the
/// field the keyboard. Did he click somewhere else, and does he press in the field?
pub(crate) fn code(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    text: &mut String,
    marked: &mut [usize; 2],
    put: bool,
) -> (bool, bool) {
    use egui::text::{CCursor, CCursorRange};
    if put {
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(marked[0]), CCursor::new(marked[1]))));
        TextEdit::store_state(ui.ctx(), id, state);
        ui.ctx().memory_mut(|m| m.request_focus(id));
    }
    let inside = rect.shrink2(egui::vec2(tokens::SPACE_2, tokens::SPACE_1));
    let field = TextEdit::multiline(text)
        .id(id)
        .font(FontSelection::FontId(Type::Code.font()))
        .text_color(tokens::TEXT)
        .frame(egui::Frame::NONE)
        .margin(0.0)
        .lock_focus(true)
        .desired_rows(1)
        .desired_width(inside.width());
    let mut place = ui.new_child(UiBuilder::new().max_rect(inside).id_salt(id));
    place.shrink_clip_rect(rect);
    let mut line_now = None;
    let shown = crate::scroll::list(&mut place, "code", inside.height(), |ui| {
        let shown = field.show(ui);
        if (put || shown.response.changed())
            && let Some(range) = shown.cursor_range
        {
            let line = shown.galley.pos_from_cursor(range.primary).translate(shown.galley_pos.to_vec2());
            ui.scroll_to_rect(line, None);
            line_now = Some(line);
        }
        shown
    });
    // The panel follows too, when the field is higher than what is left of it.
    if let Some(line) = line_now {
        let top = line.top().clamp(rect.top(), (rect.bottom() - line.height()).max(rect.top()));
        ui.scroll_to_rect(Rect::from_min_size(egui::pos2(rect.left(), top), line.size()), None);
    }
    if let Some(range) = shown.cursor_range {
        *marked = [range.secondary.index.into(), range.primary.index.into()];
    }
    let pressed_in = shown.response.is_pointer_button_down_on();
    (!put && shown.response.lost_focus(), pressed_in)
}

/// The first line of the same code when he does not write in it, with `…` when there is more. Gives how the letters lie,
/// and from where.
pub(crate) fn code_at_rest(ui: &Ui, rect: Rect, text: &str, on: bool) -> (std::sync::Arc<egui::Galley>, egui::Pos2) {
    let inside = rect.shrink2(egui::vec2(tokens::SPACE_2, tokens::SPACE_1));
    let color = if on { tokens::TEXT } else { tokens::TEXT_MUTED };
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), Type::Code.font(), color, inside.width());
    if !on {
        let line = paint::hairline(color);
        job.sections.iter_mut().for_each(|s| s.format.strikethrough = line);
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width(inside.width());
    let galley = ui.painter().layout_job(job);
    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).galley(inside.min, galley.clone(), color);
    (galley, inside.min)
}

/// All that stands in the field is chosen, so that what he writes takes its place.
pub fn mark_all(ui: &Ui, id: Id, letters: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(letters))));
    TextEdit::store_state(ui.ctx(), id, state);
}
