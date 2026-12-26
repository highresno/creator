//! Beside the canvas of Render: every film of the open setup from the top down, what is still being made of others, and
//! the button that makes all.

use super::output::far;
use super::side::heading;
use app_commands::ExportProgress;
use app_commands::file_names::file_name;
use app_commands::render::{Film, Planned};
use app_project::ItemId;
use app_project::graph::FilmId;
use app_ui_kit::buttons::{Button, tip, word_button};
use app_ui_kit::paint::{bottom_line, standing_line, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, panel, pos2, scroll, vec2};
use std::path::PathBuf;

/// One film in the list. It may be of an Output folder that is not in the open setup.
struct Entry {
    name: String,
    /// The folders below the one he has chosen.
    below: String,
    path: PathBuf,
    /// In the open setup.
    planned: Option<Planned>,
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

fn entries(desk: &mut Desk) -> Vec<Entry> {
    desk.app.look_at_places();
    let plan = desk.app.planned();
    let films = &desk.app.films;
    let own = plan.iter().map(|planned| {
        let place = films.all().iter().position(|f| f.id == planned.film && !f.is_elsewhere());
        let film = place.and_then(|n| films.get(n));
        let is_working = film.is_some_and(|f| f.progress.is_working());
        // What it is called once he has asked for it, else what it would be called now.
        let (path, name) = match film.filter(|f| f.progress.is_working()) {
            Some(film) => (&film.path, film.file_name()),
            None => (&planned.path, file_name(&planned.path)),
        };
        let below = planned.shown.parent().map(|f| f.display().to_string()).unwrap_or_default();
        Entry {
            name,
            below,
            path: path.clone(),
            planned: Some(planned.clone()),
            now: film.map(|f| f.progress.clone()).unwrap_or_default(),
            place,
            is_off: !is_working && !(planned.is_on && desk.app.can_start_film(planned)),
        }
    });
    let is_own = |f: &Film| !f.is_elsewhere() && plan.iter().any(|p| p.film == f.id);
    let others = films.all().iter().enumerate().filter(|(_, f)| f.progress.is_working() && !is_own(f));
    let others = others.map(|(place, film)| Entry {
        name: film.file_name(),
        below: String::new(),
        path: film.path.clone(),
        planned: None,
        now: film.progress.clone(),
        place: Some(place),
        is_off: false,
    });
    own.chain(others).collect()
}

/// What he picks when he presses on a film: the node in the open graph that makes it.
fn node_of(desk: &Desk, film: &FilmId) -> Option<ItemId> {
    let shown = desk.app.shown_graph()?;
    let inside = film.output.path.strip_prefix(shown.path.as_slice())?;
    Some(inside.first().copied().unwrap_or(film.output.node))
}

fn row(ui: &mut Ui, desk: &mut Desk, entry: &Entry, n: usize, rect: Rect) {
    let id = ui.scope_id().with(("film", n));
    let response = ui.interact(rect, id, Sense::click());
    let node = entry.planned.as_ref().and_then(|p| node_of(desk, &p.film));
    let is_picked = node.is_some_and(|node| desk.app.session.parts.contains(&node));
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
    let why = entry.planned.as_ref().and_then(|p| desk.app.film_trouble(p));
    match &why {
        Some(why) if !entry.now.is_working() => {
            _ = text_in(ui.painter(), below, Align2::LEFT_CENTER, why, Type::Label, tokens::DANGER);
        }
        None if entry.now == ExportProgress::None => {
            _ = text_in(ui.painter(), below, Align2::LEFT_CENTER, &entry.below, Type::Label, tokens::TEXT_MUTED);
        }
        _ => far(ui, below, &entry.now),
    }
    let whole = why.unwrap_or_else(|| entry.path.display().to_string());
    if !whole.is_empty() {
        tip(response.clone(), &whole, None);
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
    } else if let (ExportProgress::Done(_), Some(planned)) = (&entry.now, &entry.planned)
        && button("command.render.show_file", "export.show")
    {
        desk.app.file_requests.push(app_commands::FileRequest::ShowFilm(planned.film.clone()));
    }
    if response.clicked()
        && let Some(node) = node
    {
        let adds = app_ui_kit::keys::adds_to_pick(ui.ctx());
        let mut picked: Vec<ItemId> =
            if adds { desk.app.picked_nodes().iter().map(|n| n.id).collect() } else { Vec::new() };
        if picked.contains(&node) {
            picked.retain(|o| *o != node);
        } else {
            picked.push(node);
        }
        desk.app.pick_nodes(picked);
    }
}
