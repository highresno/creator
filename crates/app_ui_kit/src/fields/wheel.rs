//! A tint as a place on a round wheel: which way out is the hue, how far out is how much of it. The ring around it turns
//! only the hue.

use super::{Field, drag_is_kept, follows, put, small_picture, touched};
use crate::Desk;
use crate::grip::{Grip, grip};
use crate::keys;
use crate::paint::{hairline, text_in};
use crate::tokens::{self, Type};
use app_project::Value;
use egui::{Align2, Color32, CursorIcon, Id, Mesh, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

const ALL: f64 = 100.0;
/// Nearer to the middle than this is no colour.
const REST: f64 = 1.5;
/// Pulled at while there is no colour yet, the ring gives so much of it.
const FIRST: f64 = 20.0;
const SLICES: u16 = 72;

/// What he holds: the ring, or the mark. Where that is now, from the middle, before it is held inside.
#[derive(Clone, Copy)]
struct Hold {
    by_ring: bool,
    place: Vec2,
    last: Pos2,
}

fn wide_of(room: f32) -> f32 {
    (room - 2.0 * tokens::SPACE_2).clamp(0.0, tokens::WHEEL)
}

pub(super) fn height(room: f32) -> f32 {
    wide_of(room) + tokens::CONTROL_TINY + tokens::SPACE_1
}

/// Which way, with 0 to the right and up as 90, and how far.
fn hue_and_much([x, y]: [f64; 2]) -> (f64, f64) {
    (y.atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y).min(ALL))
}

fn at_hue(hue: f64, much: f64) -> [f64; 2] {
    let (up, across) = hue.to_radians().sin_cos();
    [across, up].map(|n| (n * much * 10.0).round() / 10.0 + 0.0)
}

pub(super) fn wheel(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: [f64; 2]) {
    let radius = wide_of(rect.width()) / 2.0;
    let middle = pos2(rect.center().x, rect.top() + tokens::SPACE_1 / 2.0 + radius);
    let round = Rect::from_center_size(middle, Vec2::splat(2.0 * radius));
    let inner = radius - tokens::WHEEL_RING;
    let response = ui.interact(round, field.id, Sense::click_and_drag());
    let response = response.on_hover_and_drag_cursor(CursorIcon::Crosshair);
    touched(ui, desk, field, &response, None);
    let done = work(ui, desk, field, grip(&response), (middle, radius, inner), now);
    desk.check(done);
    let now = super::now(desk, field.at).and_then(|v| v.pair()).unwrap_or(now);
    let (hue, much) = hue_and_much(now);

    let painter = ui.painter();
    disc(painter, middle, inner, radius);
    let cross = Stroke::new(tokens::HAIRLINE, tokens::faded(tokens::OVERLAY_LINE, tokens::OTHER_LINE));
    painter.line_segment([middle - vec2(3.0, 0.0), middle + vec2(3.0, 0.0)], cross);
    painter.line_segment([middle - vec2(0.0, 3.0), middle + vec2(0.0, 3.0)], cross);
    if desk.app.has_key_here(field.at) == Some(true) {
        painter.circle_stroke(middle, radius + 1.0, hairline(tokens::KEY));
    }
    let way = Vec2::angled(-(hue as f32).to_radians());
    if much > 0.0 {
        dot(painter, middle + way * (radius - tokens::WHEEL_EDGE / 2.0), 3.5, tokens::TEXT);
    }
    let color = if much > 0.0 { tokens::tone(hue, much / ALL, 0.55) } else { Color32::TRANSPARENT };
    dot(painter, middle + way * inner * (much / ALL) as f32, 6.0, color);

    let top = pos2(rect.left(), round.bottom() + tokens::SPACE_1 / 2.0);
    let below = Rect::from_min_size(top, vec2(rect.width(), tokens::CONTROL_TINY));
    let words = |key: &str, n: f64| format!("{} {}", app_labels::text(key), n.round());
    let words = format!("{}   {}", words("grade.hue_short", hue % 359.5), words("grade.saturation_short", much));
    text_in(painter, below, Align2::CENTER_CENTER, &words, Type::NumberSmall, tokens::TEXT_MUTED);
}

fn work(
    ui: &Ui,
    desk: &mut Desk,
    field: &Field<'_>,
    grip: Grip,
    (middle, radius, inner): (Pos2, f32, f32),
    now: [f64; 2],
) -> Result<(), app_project::EditError> {
    let slot = Id::unique("wheel").with(field.id);
    let hold = match grip {
        Grip::No => return Ok(()),
        Grip::Pressed(_) if follows(desk, field.at) => {
            desk.say("reason.follows_another");
            return Ok(());
        }
        Grip::Pressed(at) => {
            let from = at - middle;
            let mark = vec2(now[0] as f32, -now[1] as f32) / ALL as f32 * inner;
            let is_on_mark = (from - mark).length() < tokens::WHEEL_REACH;
            if from.length() > radius {
                return Ok(());
            }
            let by_ring = !is_on_mark && from.length() > inner;
            let hold = Hold { by_ring, place: if is_on_mark { mark } else { from }, last: at };
            ui.ctx().data_mut(|d| d.insert_temp(slot, hold));
            if is_on_mark {
                return Ok(());
            }
            hold
        }
        Grip::Moved(at) => {
            let Some(mut hold) = ui.ctx().data(|d| d.get_temp::<Hold>(slot)) else { return Ok(()) };
            hold.place += (at - hold.last) * if keys::fine(ui.ctx()) { 0.1 } else { 1.0 };
            hold.last = at;
            ui.ctx().data_mut(|d| d.insert_temp(slot, hold));
            hold
        }
        Grip::LetGo | Grip::Cancelled => {
            let was_held = ui.ctx().data(|d| d.get_temp::<Hold>(slot)).is_some();
            ui.ctx().data_mut(|d| d.remove::<Hold>(slot));
            return if was_held { drag_is_kept(desk, grip).map(|_| ()) } else { Ok(()) };
        }
    };
    let place = [hold.place.x, -hold.place.y].map(|n| f64::from(n / inner) * ALL);
    let (hue, much) = hue_and_much(place);
    let much = match (hold.by_ring, hue_and_much(now).1) {
        (true, now) if now < REST => FIRST,
        (true, now) => now,
        (false, _) if much < REST => 0.0,
        (false, _) => much,
    };
    put(desk, field, true, Value::Pair(at_hue(hue, much)));
    Ok(())
}

fn dot(painter: &Painter, at: Pos2, radius: f32, fill: Color32) {
    painter.circle_stroke(at, radius + 1.0, hairline(tokens::HALO));
    painter.circle(at, radius, fill, Stroke::new(1.5, tokens::TEXT));
}

/// Grey in the middle, stronger outwards, and the ring in full colours around it.
fn disc(painter: &Painter, middle: Pos2, inner: f32, radius: f32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, tokens::surface_overlay());
    for i in 0..=SLICES {
        let hue = f64::from(i) * 360.0 / f64::from(SLICES);
        let way = Vec2::angled(-(hue as f32).to_radians());
        let (pale, full) = (tokens::tone(hue, 0.42, 0.45), tokens::tone(hue, 0.62, 0.55));
        mesh.colored_vertex(middle + way * inner, pale);
        mesh.colored_vertex(middle + way * (radius - tokens::WHEEL_EDGE), full);
        mesh.colored_vertex(middle + way * radius, full);
        if i > 0 {
            let at = u32::from(i) * 3 + 1;
            mesh.add_triangle(0, at - 3, at);
            mesh.add_triangle(at - 2, at - 1, at + 1);
            mesh.add_triangle(at - 1, at + 1, at + 2);
        }
    }
    painter.add(mesh);
    // The edges of a mesh are not smooth by themselves.
    painter.circle_stroke(middle, inner, hairline(tokens::surface()));
    painter.circle_stroke(middle, radius - tokens::WHEEL_EDGE, hairline(tokens::surface()));
    painter.circle_stroke(middle, radius, hairline(tokens::surface()));
}

/// In a low row: the tint itself.
pub(super) fn small(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: [f64; 2]) {
    let (hue, much) = hue_and_much(now);
    small_picture(ui, desk, field, rect, |painter, rect| {
        painter.rect_filled(rect, tokens::RADIUS, tokens::tone(hue, much / ALL, 0.45));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_a_hue_and_how_much_of_it() {
        assert_eq!(hue_and_much([50.0, 0.0]), (0.0, 50.0));
        assert_eq!(hue_and_much([0.0, -30.0]), (270.0, 30.0));
        assert_eq!(hue_and_much([300.0, 400.0]).1, 100.0);
        assert_eq!((at_hue(90.0, 40.0), at_hue(200.0, 0.0)), ([0.0, 40.0], [0.0, 0.0]));
    }
}
