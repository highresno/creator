//! The stopwatch that says if a value changes over time, and starts or ends that.

use super::{Field, fill, touched};
use crate::buttons::{Button, tip};
use crate::{Desk, tokens};
use app_project::Address;
use egui::{Align2, Color32, Id, Rect, Response, Ui, vec2};

/// Yellow when the value has keyframes. A click sets the first one where the playhead is, or takes them all away.
pub fn stopwatch(ui: &Ui, desk: &mut Desk, at: &Address, id: Id, rect: Rect) -> Response {
    let animated = desk.app.store.project().prop(at).is_some_and(|p| p.is_animated());
    let color = if animated { tokens::KEY } else { tokens::TEXT_MUTED };
    let watch = Button::new("stopwatch").icon_size(tokens::ICON_SMALL).color(color);
    let response = tip(watch.show(ui, id, rect), app_labels::text("timeline.stopwatch"), None);
    if response.clicked() {
        let done = if animated { desk.app.clear_keys(at) } else { desk.app.toggle_key(at) };
        desk.check(done);
    }
    response
}

/// All there is to see of a value that is changed in the picture, such as an outline. In a low row it stands before the
/// name already. Gives where it begins.
pub(super) fn alone(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect) -> f32 {
    if field.small || !field.spec.keyable {
        return rect.right();
    }
    let place = Align2::RIGHT_CENTER.align_size_within_rect(vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY), rect);
    let ground = fill(desk, field, None, false, Color32::TRANSPARENT);
    ui.painter().rect_filled(place, tokens::RADIUS, ground);
    let response = stopwatch(ui, desk, field.at, field.id, place);
    touched(ui, desk, field, &response, None);
    place.left()
}
