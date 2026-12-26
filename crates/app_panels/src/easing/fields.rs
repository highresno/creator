//! The easing as numbers: the four of a curve, or how far and how many times it swings.

use app_project::schema::ParamSpec;
use app_project::{Ease, Swing, SwingKind};
use app_ui_kit::number_box::{Change, NumberBox};
use app_ui_kit::{Color32, Desk, Id, Rect, Ui, buttons, paint, rows, tokens, vec2};

/// How far past the values a handle can be typed.
const FAR: f64 = 12.0;

const CURVE: [&str; 4] =
    ["easing.leaving_time", "easing.leaving_value", "easing.arriving_time", "easing.arriving_value"];

pub fn show(ui: &mut Ui, desk: &mut Desk, room: Rect, now: Option<(Ease, [bool; 2])>) {
    match now {
        Some((Ease::Curve(numbers), sides)) => curve(ui, desk, room, numbers, sides),
        Some((Ease::Swing(swing), _)) => swings(ui, desk, room, swing),
        Some((Ease::Hold, _)) | None => {}
    }
}

/// Side by side, or in a narrow panel the way out over the way in.
fn curve(ui: &mut Ui, desk: &mut Desk, room: Rect, numbers: [f64; 4], sides: [bool; 2]) {
    let in_a_row = if room.height() > tokens::CONTROL { 2 } else { 4 };
    let wide = (room.width() - tokens::SPACE_1 * (in_a_row - 1) as f32) / in_a_row as f32;
    for (i, (label, shown)) in CURVE.iter().zip(numbers).enumerate() {
        let step = vec2((i % in_a_row) as f32, (i / in_a_row) as f32) * vec2(wide, tokens::CONTROL)
            + vec2((i % in_a_row) as f32, (i / in_a_row) as f32) * tokens::SPACE_1;
        let rect = Rect::from_min_size(room.min + step, vec2(wide, tokens::CONTROL));
        let has_side = sides.get(i / 2).copied().unwrap_or(false);
        let (least, most) = if i % 2 == 0 { (0.0, 1.0) } else { (-FAR, 1.0 + FAR) };
        let spec = ParamSpec::number("part_of_a_way", 0.0).range(least, most).feel(0.005, 0.05, 2).not_keyable();
        let id = ui.scope_id().with(*label);
        ui.add_enabled_ui(has_side, |ui| {
            let to = number(ui, desk, id, rect, (shown, &spec, "", false), label);
            if let Some((to, goes_on)) = to {
                let done = desk.app.set_ease_number(i, to, goes_on);
                desk.check(done);
            }
        });
    }
}

fn swings(ui: &mut Ui, desk: &mut Desk, room: Rect, now: Swing) {
    let (size, times) = match now.kind {
        SwingKind::Spring => ("easing.overshoot", "easing.swings"),
        SwingKind::Bounce => ("easing.height", "easing.bounces"),
    };
    let (first, second) = if room.height() > tokens::CONTROL {
        let (first, second) = room.split_top_bottom_at_y(room.center().y);
        (first.with_max_y(first.top() + tokens::CONTROL), second.with_min_y(second.bottom() - tokens::CONTROL))
    } else {
        let (first, second) = room.split_left_right_at_x(room.center().x);
        let half = tokens::SPACE_1 / 2.0;
        (first.with_max_x(first.right() - half), second.with_min_x(second.left() + half))
    };
    let (least, most) = now.kind.sizes();
    let part = ParamSpec::number("size_of_a_swing", 0.0).range(100.0 * least, 100.0 * most).feel(0.25, 5.0, 0);
    let count = ParamSpec::number("times_of_a_swing", 1.0).range(1.0, f64::from(Swing::MOST_TIMES)).feel(0.05, 1.0, 0);
    let (part, count) = (part.not_keyable(), count.not_keyable());
    let rows = [(size, first, 100.0 * now.size, &part, "%"), (times, second, f64::from(now.times), &count, "")];
    for (label, row, shown, spec, unit) in rows {
        let field = rows::plain(ui, row, app_labels::text(label));
        let id = ui.scope_id().with(label);
        let Some((to, goes_on)) = number(ui, desk, id, field, (shown, spec, unit, true), "") else { continue };
        let new =
            if label == size { Swing { size: to / 100.0, ..now } } else { Swing { times: to.round() as u8, ..now } };
        let done = desk.app.set_swing(new, goes_on);
        desk.check(done);
    }
}

/// The new number, and whether he has not let go of it yet.
fn number(
    ui: &mut Ui,
    desk: &mut Desk,
    id: Id,
    rect: Rect,
    (shown, spec, unit, slider): (f64, &ParamSpec, &str, bool),
    tip: &str,
) -> Option<(f64, bool)> {
    let ground = |hover: bool, plain: Color32| if hover { tokens::surface_overlay() } else { plain };
    let (response, change) = NumberBox { shown, spec, unit, slider, read: None, ink: None }.show(ui, id, rect, ground);
    if let Some(response) = response.filter(|_| !tip.is_empty()) {
        buttons::tip(response, app_labels::text(tip), None);
    }
    if !slider {
        let edge = if ui.is_enabled() { tokens::BORDER_CONTROL } else { tokens::border() };
        paint::frame(ui.painter(), rect, tokens::RADIUS, edge);
    }
    let within = |to: f64| to.clamp(spec.min.unwrap_or(to), spec.max.unwrap_or(to));
    // The box counts from where it was when he took hold of it.
    let start = id.with("start");
    let keeps = match change {
        Change::Nothing | Change::Code(_) => return None,
        Change::Typed(to) => return Some((within(to), false)),
        Change::Dragged(by) => {
            let start = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(start, || shown));
            return Some((within(start + by), true));
        }
        Change::Nonsense => {
            desk.say("message.not_a_number");
            return None;
        }
        Change::LetGo => true,
        Change::Cancelled => false,
    };
    super::end(desk, keeps);
    ui.ctx().data_mut(|d| d.remove::<f64>(start));
    None
}
