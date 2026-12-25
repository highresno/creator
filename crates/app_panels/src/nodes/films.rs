//! Beside the canvas of Render: the Outputs of the open setup from the top down, what is still being made of others, and
//! the button that makes all.

use super::output::far;
use super::side::heading;
use app_commands::ExportProgress;
use app_project::ItemId;
use app_ui_kit::buttons::{Button, tip, word_button};
use app_ui_kit::paint::{bottom_line, standing_line, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, panel, pos2, scroll, vec2};

/// One film in the list. It may be of an Output that is not in the open setup.
struct Entry {
    name: String,
    /// In the open setup.
    output: Option<ItemId>,
    now: ExportProgress,
    /// Its place in the line.
    place: Option<usize>,
    is_off: bool,
}

pub(super) fn show(ui: &mut Ui, desk: &mut Desk, room: Rect) {
    ui.painter().rect_filled(room, tokens::SQUARE, tokens::surface());
    standing_line(ui.painter(), room.left(), room.top(), room.bottom(), tokens::border());
    heading(ui, room, "export.outputs");
    let foot = tokens::CONTROL + tokens::SPACE_2;
    let list = Rect::from_min_max(
        pos2(room.left() + tokens::HAIRLINE, room.top() + tokens::TILE),
        pos2(room.right(), room.bottom() - foot),
    );
    let all = entries(desk);
    panel::inside(ui, list, "films", |ui| {
        scroll::down(ui, "films", |ui| {
            for (n, entry) in all.iter().enumerate() {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(list.width(), tokens::CONTROL + tokens::SPACE_4), Sense::hover());
                row(ui, desk, entry, n, rect);
            }
        });
    });
    let button = Rect::from_min_max(pos2(room.left(), list.bottom()), room.max).shrink(tokens::SPACE_2);
    let button = Rect::from_center_size(button.center(), vec2(button.width(), tokens::CONTROL_SMALL));
    ui.scope(|ui| {
        if desk.why_not("render.start_all").is_some() {
            ui.disable();
        }
        let id = ui.scope_id().with("export_all");
        if word_button(ui, id, button, app_labels::text("export.start_all"), true).clicked() {
            desk.run("render.start_all");
        }
    });
}

fn entries(desk: &Desk) -> Vec<Entry> {
    let (project, films) = (desk.app.store.project(), &desk.app.films);
    let open = desk.app.outputs();
    let own = open.iter().map(|output| {
        let film = films.of(*output);
        let made = film.map(app_commands::render::Film::file_name);
        let planned = || {
            desk.app.film_place(*output).map(|(p, _)| p.file_name().unwrap_or_default().to_string_lossy().into_owned())
        };
        Entry {
            name: made
                .or_else(planned)
                .unwrap_or_else(|| app_labels::thing(project, app_project::Thing::Item(*output))),
            output: Some(*output),
            now: film.map(|f| f.progress.clone()).unwrap_or_default(),
            place: film.and_then(|f| films.all().iter().position(|g| std::ptr::eq(f, g))),
            is_off: !desk.app.can_start_film(*output) && film.is_none_or(|f| !f.progress.is_working())
                || project.item(*output).is_some_and(|i| !i.enabled),
        }
    });
    let is_own =
        |f: &app_commands::render::Film| open.iter().any(|o| films.of(*o).is_some_and(|own| std::ptr::eq(own, f)));
    let others = films.all().iter().enumerate().filter(|(_, f)| f.progress.is_working() && !is_own(f));
    let others = others.map(|(place, film)| Entry {
        name: film.file_name(),
        output: None,
        now: film.progress.clone(),
        place: Some(place),
        is_off: false,
    });
    own.chain(others).collect()
}

fn row(ui: &mut Ui, desk: &mut Desk, entry: &Entry, n: usize, rect: Rect) {
    let id = ui.scope_id().with(("film", n));
    let response = ui.interact(rect, id, Sense::click());
    let is_picked = entry.output.is_some_and(|o| desk.app.session.parts.contains(&o));
    if response.hovered() || is_picked {
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface_raised());
    }
    bottom_line(ui.painter(), rect, tokens::border());
    let inside = rect.shrink2(vec2(tokens::SPACE_2, tokens::SPACE_1));
    let small = Rect::from_center_size(
        pos2(inside.right() - tokens::CONTROL_SMALL / 2.0, inside.center().y),
        vec2(tokens::CONTROL_SMALL, tokens::CONTROL_SMALL),
    );
    let inside = inside.with_max_x(small.left() - tokens::SPACE_1);
    let (name, below) = inside.split_top_bottom_at_y(inside.center().y);
    let color = if is_picked { tokens::accent() } else { tokens::TEXT };
    let color = if entry.is_off { tokens::faded(color, tokens::DISABLED) } else { color };
    text_in(ui.painter(), name, Align2::LEFT_CENTER, &entry.name, Type::Label, color);
    far(ui, below, &entry.now);
    if let Some(why) = entry.output.and_then(|o| desk.app.film_trouble(o)) {
        tip(response.clone(), &why, None);
    }
    let button = |sign: &'static str, words: &str| {
        let button = Button::new(sign).icon_size(tokens::ICON_SMALL).show(ui, id.with(sign), small);
        tip(button, app_labels::text(words), None).clicked()
    };
    if entry.now.is_working() {
        if button("close", "export.cancel")
            && let Some(place) = entry.place
        {
            desk.app.stop_film(place);
        }
    } else if let (ExportProgress::Done(_), Some(output)) = (&entry.now, entry.output)
        && button("command.render.show_file", "export.show")
    {
        desk.app.file_requests.push(app_commands::FileRequest::ShowFilm(output));
    }
    if response.clicked()
        && let Some(output) = entry.output
    {
        let mut picked = if app_ui_kit::keys::adds_to_pick(ui.ctx()) { desk.app.picked_outputs() } else { Vec::new() };
        if picked.contains(&output) {
            picked.retain(|o| *o != output);
        } else {
            picked.push(output);
        }
        desk.app.pick_nodes(picked);
    }
}
