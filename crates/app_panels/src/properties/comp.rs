//! The comp itself, when no layer is picked.

use app_commands::frame_rates;
use app_project::schema::ParamSpec;
use app_project::{Comp, CompInput, SOURCE_FILE, Thing, Value};
use app_ui_kit::buttons::dropdown;
use app_ui_kit::fields::{Columns, link_between};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::paint::{bottom_line, frame, rounded_picture, text, text_in, width};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Color32, Desk, Id, Rect, Sense, Ui, keys, panel, pos2, rename, rows, scroll, small_pictures, vec2,
};
use std::sync::Arc;

/// Smaller or larger than this no picture can be made.
fn side() -> ParamSpec {
    ParamSpec::number("comp_size", 1920.0).range(16.0, 16384.0).feel(1.0, 10.0, 0).not_keyable()
}

pub fn settings(ui: &mut Ui, desk: &mut Desk, body: Rect) {
    let Some(comp) = desk.app.comp().map(Arc::clone) else { return };
    let place = body.shrink2(vec2(tokens::SPACE_2, 0.0));
    let head = body.with_max_y(body.top() + tokens::COMP_HEAD);
    what(ui, desk, &comp, head);
    let row = |i: f32| {
        let top = head.bottom() + tokens::SPACE_2 + tokens::TILE * i;
        Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), tokens::TILE))
    };
    bottom_line(ui.painter(), row(0.0), tokens::border());
    size(ui, desk, &comp, row(0.0));
    rate(ui, desk, &comp, row(1.0));
    exposed(ui, desk, &comp, body.with_min_y(row(1.0).bottom() + tokens::SPACE_2));
}

/// What those who show the comp set themselves: the names and the order they see, and what they start with.
fn exposed(ui: &mut Ui, desk: &mut Desk, comp: &Comp, room: Rect) {
    if comp.inputs.is_empty() || room.height() <= tokens::TILE {
        return;
    }
    let (heading, list) = room.split_top_bottom_at_y(room.top() + tokens::TILE);
    let list = list.with_min_x(list.left() + tokens::SPACE_3).with_max_x(list.right() - tokens::SPACE_2);
    let line = heading.with_max_y(heading.top() + tokens::HAIRLINE);
    ui.painter().rect_filled(line, tokens::SQUARE, tokens::border());
    let words = heading.shrink2(vec2(tokens::SPACE_3, 0.0));
    let title = app_labels::text("section.exposed");
    text_in(ui.painter(), words, Align2::LEFT_CENTER, title, Type::LabelStrong, tokens::TEXT);
    panel::inside(ui, list, "exposed", |ui| scroll::down(ui, "exposed", |ui| lines_of(ui, desk, comp, list)));
}

fn lines_of(ui: &mut Ui, desk: &mut Desk, comp: &Comp, list: Rect) {
    let project = Arc::clone(desk.app.store.project());
    // The value itself, under the name that is seen from outside.
    let own = |input: &CompInput| {
        let name = Some(input.name.clone());
        let spec = project.input_spec_of(input)?;
        Some(project.spec(&input.of).map_or(spec, |s| ParamSpec { name, ..s.into_owned() }))
    };
    let all: Vec<_> = comp.inputs.iter().filter_map(|i| Some((i, own(i)?))).collect();
    let names = all.iter().map(|(_, s)| width(ui.painter(), &rows::name_of(s), Type::Label)).fold(0.0, f32::max);
    let mut top = ui.cursor().top();
    let start = top;
    let places = all.iter().map(|(input, spec)| {
        let high = rows::height_of_one(ui, desk, (&input.of, spec), list.width(), tokens::TILE);
        top += high;
        Rect::from_min_size(pos2(list.left(), top - high), vec2(list.width(), high))
    });
    let places: Vec<_> = places.collect();
    let id = Id::unique(("exposed_of", comp.id));
    let order = reorder::run(ui, id, Along::Y, &places);
    let plain = (0..all.len()).filter(|n| !order.carried.contains(n));
    for n in plain.chain(order.carried.iter().copied()) {
        let (Some((input, spec)), Some(place)) = (all.get(n), order.places.get(n)) else { continue };
        if order.carried.contains(&n) {
            ui.painter().rect_filled(*place, tokens::SQUARE, tokens::surface_raised());
        }
        let draw = |ui: &mut Ui, desk: &mut Desk, room: Rect, words: &str| {
            let hold = Rect::from_min_max(place.min, room.max);
            let response = ui.interact(hold, id.with(("hold", input.key.as_str())), Sense::drag());
            reorder::grab(id, &response, n, &[]);
            let what = id.with(input.key.as_str());
            if let Some(typed) = rename::word(ui, what, words, room, Type::Label, tokens::TEXT_MUTED) {
                let done = desk.app.name_exposed(comp.id, &input.key, &typed);
                desk.check(done);
            }
        };
        if input.of.param.as_str() == SOURCE_FILE {
            file(ui, desk, (comp, input), *place, draw);
        } else {
            rows::one(ui, desk, (&input.of, spec, names), *place, draw);
        }
    }
    if let Some(new) = order.dropped {
        let done = desk.app.sort_exposed(comp.id, &new);
        desk.check(done);
    }
    let _ = ui.allocate_space(vec2(1.0, top - start + tokens::SPACE_4));
}

/// A file is not a value inside the comp, so what stands there is only which one it is.
fn file(
    ui: &mut Ui,
    desk: &mut Desk,
    (comp, input): (&Comp, &CompInput),
    row: Rect,
    draw_name: impl FnOnce(&mut Ui, &mut Desk, Rect, &str),
) {
    let id = Id::unique(("exposed_file", comp.id, input.key.as_str()));
    let response = ui.interact(row, id, Sense::click());
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let half = inside.center().x;
    let project = Arc::clone(desk.app.store.project());
    if let Some(Value::Ref(Some(shown))) = project.start_of(&input.of) {
        let words = app_labels::thing(&project, shown);
        let place = inside.with_min_x(half + tokens::SPACE_1);
        text_in(ui.painter(), place, Align2::RIGHT_CENTER, &words, Type::Label, tokens::TEXT);
    }
    draw_name(ui, desk, inside.with_max_x(half - tokens::SPACE_1), &app_labels::name(&input.name, None));
    if let Some(at) = keys::menu_wanted(&response) {
        menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
    }
    menu::show(ui.ctx(), id, |m| {
        let words = app_labels::text("command.value.unexpose");
        if m.row(&Row { words, ..Row::default() }) == Pointed::Chosen {
            let done = desk.app.remove_exposed(comp.id, &input.key);
            desk.check(done);
        }
    });
}

/// Its picture, its name and how many layers it has.
fn what(ui: &mut Ui, desk: &mut Desk, comp: &Arc<Comp>, head: Rect) {
    let (small, words) = super::head::frame_of(ui, head);
    ui.painter().rect_filled(small, tokens::RADIUS, tokens::surface_raised());
    let thumb = if stands_still(ui, desk) {
        desk.thumbs.comp(comp.id, desk.app.session.frame)
    } else {
        desk.thumbs.last_of_comp(comp.id)
    };
    if let Some(thumb) = thumb {
        let part = small_pictures::covering(thumb.picture.resolution_vec2(), small.size());
        rounded_picture(ui.painter(), small, thumb.picture.id(), part);
    }
    frame(ui.painter(), small, tokens::RADIUS, tokens::border());
    let first = words.with_max_y(words.top() + super::head::LINE);
    let right = crate::linked::show(ui, desk, first, Thing::Comp(comp.id));
    super::head::name(ui, desk, Thing::Comp(comp.id), words, right);
    let row = super::head::row(words, 0);
    let label = app_labels::text("comp.layers");
    text(ui.painter(), row.left_center(), Align2::LEFT_CENTER, label, Type::Label, tokens::TEXT_MUTED);
    let count = comp.layers().count();
    text(ui.painter(), row.right_center(), Align2::RIGHT_CENTER, count, Type::Number, tokens::TEXT_MUTED);
}

/// The whole comp is drawn once more for a picture this small. That waits until he has found his frame.
fn stands_still(ui: &Ui, desk: &Desk) -> bool {
    let (now, frame) = (ui.input(|i| i.time), desk.app.session.frame);
    let known = Id::unique("comp_picture_frame");
    let (last, since) = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(known, || (frame, f64::MIN)));
    if last != frame {
        ui.data_mut(|d| d.insert_temp(known, (frame, now)));
    }
    let left = if last == frame { since + STANDS_AFTER - now } else { STANDS_AFTER };
    if left > 0.0 && !desk.app.session.playing {
        ui.ctx().request_repaint_after_secs(left as f32);
    }
    left <= 0.0 && !desk.app.session.playing
}

/// In seconds: longer than between two steps when a key is held.
const STANDS_AFTER: f64 = 0.25;

/// The name of a row, and how much stands beside it whatever the name is. Gives the room in the row, and where the name ends.
fn label(ui: &Ui, row: Rect, key: &str, beside: f32) -> (Rect, f32) {
    let inside = Rect::from_min_max(row.min + vec2(tokens::SPACE_3, 1.5), row.max - vec2(tokens::SPACE_2, 2.5));
    let words = app_labels::text(key);
    let place = inside.with_max_x(inside.right() - beside - tokens::SPACE_2);
    let name = text_in(ui.painter(), place, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
    (inside, name.right())
}

fn size(ui: &mut Ui, desk: &mut Desk, comp: &Comp, row: Rect) {
    let columns = Columns::of(row.width(), true);
    let (inside, _) = label(ui, row, "param.comp_size", columns.width().unwrap_or(0.0));
    let [left, between, right] = columns.pair(inside);
    let (spec, id) = (side(), ui.scope_id().with(("comp_size", comp.id)));
    if link_between(ui, id, between, comp.size_linked) {
        let done = desk.app.link_comp_size(comp.id, !comp.size_linked);
        desk.check(done);
    }
    for (axis, rect) in [left, right].into_iter().enumerate() {
        let shown = comp.size.get(axis).copied().map_or(0.0, f64::from);
        let ground = |hover: bool, plain: Color32| if hover { tokens::surface_overlay() } else { plain };
        let (_, change) = NumberBox { shown, spec: &spec, unit: "", slider: false, read: None, ink: None }.show(
            ui,
            id.with(axis),
            rect,
            ground,
        );
        let done = match change {
            Change::Nothing | Change::Code(_) => Ok(()),
            Change::Dragged(by) => desk.app.drag_comp_size(comp.id, axis, by),
            Change::LetGo if desk.app.store.is_dragging() => desk.app.store.end_drag(),
            Change::Cancelled if desk.app.store.is_dragging() => desk.app.store.cancel_drag(),
            Change::LetGo | Change::Cancelled => Ok(()),
            Change::Typed(to) => desk.app.set_comp_size(comp.id, axis, to),
            Change::Nonsense => {
                desk.say("message.not_a_number");
                Ok(())
            }
        };
        desk.check(done);
    }
}

fn rate(ui: &Ui, desk: &mut Desk, comp: &Comp, row: Rect) {
    let (inside, name_end) = label(ui, row, "param.fps", 2.0 * tokens::CONTROL);
    let id = ui.scope_id().with(("comp_fps", comp.id));
    let button = inside.with_min_x(name_end + tokens::SPACE_2);
    if dropdown(ui, id, button, &app_labels::media::rate(comp.fps)).clicked() {
        menu::open_below(ui, id, button);
    }
    menu::show(ui.ctx(), id, |m| {
        for fps in frame_rates() {
            let words = app_labels::media::rate(fps);
            let row = Row { words: &words, current: fps == comp.fps, to_the_right: true, code: true, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                let done = desk.app.set_frame_rate(comp.id, fps);
                desk.check(done);
            }
        }
    });
}
