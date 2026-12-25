//! What says in the corner of a panel that he does not see everything there now, and ends it with a click: some layers,
//! effects or nodes alone, a node he looks at.

use app_ui_kit::icons::icon;
use app_ui_kit::paint::{frame, text, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Rect, Response, Sense, Ui, pos2, vec2};

/// "Solo 2".
pub fn solo_words(count: usize) -> String {
    format!("{} {count}", app_labels::text("timeline.solo"))
}

/// The button that ends it, with room for `more` small buttons to the left of it. `up` = how many such boxes stand
/// under this one. Gives where those buttons are, and the button itself.
pub fn show(ui: &Ui, room: Rect, words: &str, sign: Option<&str>, more: usize, up: usize) -> (Vec<Rect>, Response) {
    let (pad, high) = (tokens::SPACE_1, tokens::CONTROL_SMALL);
    let before = sign.map_or(0.0, |_| tokens::ICON + tokens::SPACE_1);
    let wide = width(ui.painter(), words, Type::LabelStrong).ceil() + before + 2.0 * tokens::SPACE_2;
    let size = vec2(2.0 * pad + (high + pad) * more as f32 + wide, high + 2.0 * pad);
    let raised = vec2(0.0, (size.y + pad) * up as f32);
    let around =
        Rect::from_min_size(room.right_bottom() - vec2(tokens::SPACE_3, tokens::SPACE_3) - size - raised, size);
    // What lies under it is not to be hit.
    let _ = ui.interact(around, ui.scope_id().with(("corner", up)), Sense::click_and_drag());
    ui.painter().rect_filled(around, tokens::RADIUS, tokens::surface_overlay());
    frame(ui.painter(), around, tokens::RADIUS, tokens::border());
    let place = |n: usize| around.min + vec2(pad + (high + pad) * n as f32, pad);
    let end = Rect::from_min_size(place(more), vec2(wide, high));
    let response = ui.interact(end, ui.scope_id().with(("corner_end", up)), Sense::click());
    ui.painter().rect_filled(end, tokens::RADIUS, tokens::accent());
    let (left, middle) = (end.left() + tokens::SPACE_2, end.center().y);
    if let Some(sign) = sign {
        icon(ui.painter(), sign, pos2(left + tokens::ICON / 2.0, middle), tokens::ICON, tokens::on_accent());
    }
    let at = pos2(left + before, middle);
    text(ui.painter(), at, Align2::LEFT_CENTER, words, Type::LabelStrong, tokens::on_accent());
    ((0..more).map(|n| Rect::from_min_size(place(n), vec2(high, high))).collect(), response)
}
