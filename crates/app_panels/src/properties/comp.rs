//! The comp itself, when no layer is picked.

use app_commands::frame_rates;
use app_project::schema::ParamSpec;
use app_project::{Comp, Thing};
use app_ui_kit::buttons::dropdown;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::paint::{bottom_line, frame, rounded_picture, text, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Id, Rect, Ui, pos2, small_pictures, vec2};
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
    super::head::name(ui, desk, Thing::Comp(comp.id), words);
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
    let (inside, name_end) = label(ui, row, "param.comp_size", 2.0 * tokens::CONTROL + tokens::SPACE_1);
    // In a narrow panel the space between them goes first, and then they are narrower.
    let room = (inside.right() - name_end - tokens::SPACE_2).max(0.0);
    let gap = (room - 2.0 * tokens::FIELD_WIDTH).clamp(tokens::SPACE_1, 2.0 * tokens::SPACE_4);
    let (spec, wide) = (side(), tokens::FIELD_WIDTH.min((room - gap).max(0.0) / 2.0));
    let id = ui.scope_id().with(("comp_size", comp.id));
    let right = inside.with_min_x(inside.right() - wide);
    let between = right.left() - gap;
    let left = Rect::from_min_max(pos2(between - wide, inside.top()), pos2(between, inside.bottom()));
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
