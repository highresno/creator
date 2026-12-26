//! The rows at the bottom of an Output folder, and of a group with one in it: which film it makes, or how many, and the
//! button that makes them. And what a film is called after a Name.

use super::words::one_line;
use crate::export::state;
use app_commands::render::Planned;
use app_commands::{ExportProgress, FileRequest};
use app_project::ItemId;
use app_project::graph::FilmId;
use app_ui_kit::buttons::{Button, Look, tip, word_button};
use app_ui_kit::paint::{progress, text_in, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, vec2};

/// Its name, or how many there are; the whole paths when he points at it.
pub(super) fn file(ui: &Ui, desk: &Desk, node: ItemId, row: Rect) {
    let films: Vec<Planned> = desk.app.films_of(node).into_iter().filter(|f| f.facts.is_some()).collect();
    let path = |f: &Planned| f.path.display().to_string();
    let paths: Vec<String> = films.iter().map(path).collect();
    let (label, words) = match films.as_slice() {
        [] => ("export.place", String::new()),
        [one] => ("export.place", app_commands::file_names::file_name(&one.path)),
        many => ("export.files", many.len().to_string()),
    };
    one_line(ui, ("file", node), row, app_labels::text(label), (&words, &paths.join(&'\n'.to_string())));
}

/// What stands where a film is on its way.
struct Together {
    /// What is said about them all.
    now: ExportProgress,
    /// How many of them are ready, when there are several.
    of: Option<[usize; 2]>,
}

/// All films of a node as one: the one that is made speaks for them.
fn together(desk: &Desk, films: &[Planned]) -> Together {
    let states: Vec<_> = films.iter().filter_map(|f| desk.app.films.of(&f.film)).map(|f| &f.progress).collect();
    let ready = states.iter().filter(|s| matches!(s, ExportProgress::Done(_))).count();
    let making = states.iter().find(|s| s.is_working() && ***s != ExportProgress::Waiting);
    let waiting = states.iter().find(|s| s.is_working());
    let is_ready = ready == films.len();
    let now = making.or(waiting).or(states.first().filter(|_| is_ready));
    let of = (films.len() > 1 && now.is_some()).then_some([ready, films.len()]);
    Together { now: now.map(|s| (*s).clone()).unwrap_or_default(), of }
}

/// The button, or how far the films have come with a cross that stops them. With several nodes picked it is about all.
pub(super) fn export(ui: &mut Ui, desk: &mut Desk, node: ItemId, row: Rect) {
    let id = ui.scope_id().with(("film", node));
    let room = Rect::from_center_size(row.center(), vec2(row.width() - 2.0 * tokens::SPACE_2, tokens::CONTROL_SMALL));
    let small = room.with_min_x(room.right() - tokens::CONTROL_SMALL);
    let rest = room.with_max_x(small.left() - tokens::SPACE_1);
    let films: Vec<Planned> = desk.app.films_of(node).into_iter().filter(|f| f.is_on).collect();
    let Together { now, of } = together(desk, &films);
    if now.is_working() {
        let mut rest = rest;
        if let Some([ready, all]) = of {
            let words = format!("{ready} / {all}");
            let end = text_in(ui.painter(), rest, Align2::LEFT_CENTER, &words, Type::Number, tokens::TEXT_MUTED);
            rest.min.x = end.right() + tokens::SPACE_2;
        }
        far(ui, rest, &now);
        let cross = Button::new("close").icon_size(tokens::ICON_CLOSE).show(ui, id.with("stop"), small);
        if tip(cross, app_labels::text("export.cancel"), None).clicked() {
            films.iter().for_each(|f| stop(desk, &f.film));
        }
        return;
    }
    let is_done = matches!(now, ExportProgress::Done(_)) && !films.is_empty();
    if let (true, Some(first)) = (is_done, films.first()) {
        let button = Button::new("command.render.show_file").look(Look::Tile).icon_size(tokens::ICON_SMALL);
        if tip(button.show(ui, id.with("show"), small), app_labels::text("export.show"), None).clicked() {
            desk.app.file_requests.push(FileRequest::ShowFilm(first.film.clone()));
        }
    }
    let mut room = room;
    if let Some(why) = films.iter().find_map(|f| desk.app.film_trouble(f)) {
        let wide = width(ui.painter(), app_labels::text("export.start"), Type::LabelStrong) + 2.0 * tokens::SPACE_2;
        let (words, button) = room.split_left_right_at_x(room.right() - wide);
        text_in(ui.painter(), words, Align2::LEFT_CENTER, &why, Type::Label, tokens::DANGER);
        tip(ui.interact(words, id.with("why"), Sense::hover()), &why, None);
        room = button;
    }
    ui.scope(|ui| {
        if !films.iter().any(|f| desk.app.can_start_film(f)) {
            ui.disable();
        }
        let button = if is_done { rest } else { room };
        if word_button(ui, id, button, app_labels::text("export.start"), !is_done).clicked() {
            let films = desk.app.films_with(node);
            desk.app.start_films(&films);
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

fn stop(desk: &mut Desk, film: &FilmId) {
    let is_it = |f: &app_commands::render::Film| f.id == *film && !f.is_elsewhere() && f.progress.is_working();
    let place = desk.app.films.all().iter().position(is_it);
    if let Some(place) = place {
        desk.app.stop_film(place);
    }
}
