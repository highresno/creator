//! The two last rows of an Output: which file it makes, and the button that makes it.

use crate::export::state;
use app_commands::{ExportProgress, FileRequest};
use app_project::{Address, ItemId, Thing};
use app_ui_kit::buttons::{Button, Look, small_dropdown, tip, word_button};
use app_ui_kit::paint::{progress, text_in, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, vec2};

/// Its name; the whole path when he points at it. A click opens the system's window.
pub(super) fn file(ui: &Ui, desk: &mut Desk, output: ItemId, row: Rect) {
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let label = app_labels::text("export.place");
    text_in(ui.painter(), inside, Align2::LEFT_CENTER, label, Type::Label, tokens::TEXT_MUTED);
    let wide = app_ui_kit::paint::width(ui.painter(), label, Type::Label) + tokens::SPACE_2;
    if ui.rect_contains_pointer(row) {
        // Backspace gives it the name of the comp again.
        desk.app.session.pointed.value = Some(Address::new(Thing::Item(output), "file_name"));
    }
    let Some((path, _)) = desk.app.film_place(output) else { return };
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let place = inside.with_min_x(inside.left() + wide);
    let button = small_dropdown(ui, ui.scope_id().with(("film_place", output)), place, &name);
    if tip(button, &path.display().to_string(), None).clicked() {
        desk.app.file_requests.push(FileRequest::ChooseFilmPlace(output));
    }
}

/// The button, or how far the film has come with a cross that stops it. With several picked it is about all of them.
pub(super) fn export(ui: &mut Ui, desk: &mut Desk, output: ItemId, row: Rect) {
    let id = ui.scope_id().with(("film", output));
    let room = Rect::from_center_size(row.center(), vec2(row.width() - 2.0 * tokens::SPACE_2, tokens::CONTROL_SMALL));
    let small = room.with_min_x(room.right() - tokens::CONTROL_SMALL);
    let rest = room.with_max_x(small.left() - tokens::SPACE_1);
    let now = desk.app.films.of(output).map(|f| f.progress.clone()).unwrap_or_default();
    if now.is_working() {
        far(ui, rest, &now);
        let cross = Button::new("close").icon_size(tokens::ICON_CLOSE).show(ui, id.with("stop"), small);
        if tip(cross, app_labels::text("export.cancel"), None).clicked() {
            stop(desk, output);
        }
        return;
    }
    let is_done = matches!(now, ExportProgress::Done(_));
    if is_done {
        let folder = Button::new("command.render.show_file").look(Look::Tile).icon_size(tokens::ICON_SMALL).show(
            ui,
            id.with("show"),
            small,
        );
        if tip(folder, app_labels::text("export.show"), None).clicked() {
            desk.app.file_requests.push(FileRequest::ShowFilm(output));
        }
    }
    let mut room = room;
    if let Some(why) = desk.app.film_trouble(output) {
        let wide = width(ui.painter(), app_labels::text("export.start"), Type::LabelStrong) + 2.0 * tokens::SPACE_2;
        let (words, button) = room.split_left_right_at_x(room.right() - wide);
        text_in(ui.painter(), words, Align2::LEFT_CENTER, &why, Type::Label, tokens::DANGER);
        tip(ui.interact(words, id.with("why"), Sense::hover()), &why, None);
        room = button;
    }
    ui.scope(|ui| {
        if !desk.app.can_start_film(output) {
            ui.disable();
        }
        let button = if is_done { rest } else { room };
        if word_button(ui, id, button, app_labels::text("export.start"), !is_done).clicked() {
            let outputs = desk.app.outputs_with(output);
            desk.app.start_films(&outputs);
        }
    });
}

/// The words, over a line that fills up.
pub(super) fn far(ui: &Ui, room: Rect, now: &ExportProgress) {
    let (words, part) = state(now);
    match part {
        Some(part) => {
            let (above, bar) = room.split_top_bottom_at_y(room.bottom() - tokens::SPACE_1);
            text_in(ui.painter(), above, Align2::LEFT_CENTER, &words, Type::Number, tokens::TEXT);
            progress(ui.painter(), bar, part);
        }
        None => _ = text_in(ui.painter(), room, Align2::LEFT_CENTER, &words, Type::Label, tokens::TEXT_MUTED),
    }
}

pub(super) fn stop(desk: &mut Desk, output: ItemId) {
    let place = desk.app.films.all().iter().position(|f| f.output == output && f.progress.is_working());
    if let Some(place) = place {
        desk.app.stop_film(place);
    }
}
