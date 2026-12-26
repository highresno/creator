//! The values of a cutout, and how far it is.

use app_commands::CUTOUT;
use app_labels::text as label;
use app_project::schema::ParamSpec;
use app_project::{ItemId, Thing};
use app_ui_kit::buttons::tip;
use app_ui_kit::paint::{progress, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, rows, vec2};

/// Of an effect that is a cutout to him: at the top, with nothing to pick first. Gives the height it took.
pub(super) fn values(ui: &mut Ui, desk: &mut Desk, effect: ItemId, place: Rect) -> f32 {
    let project = desk.app.store.project();
    let Some(cutout) = project.item(effect).and_then(|e| project.cutout_of(e)).map(|i| i.id) else { return 0.0 };
    // It works on nothing below it, and how much is seen of it is a value of the effect.
    let wanted = |s: &ParamSpec| !["combine", "opacity"].contains(&&*s.key);
    let high = rows::some(ui, desk, (Thing::Item(cutout), tokens::PART_ROW), place, wanted);
    let row = place.with_min_y(place.top() + high).with_max_y(place.top() + high + tokens::PART_ROW);
    high + state(ui, desk, cutout, row) + tokens::SPACE_2
}

/// Gives the height it took.
pub(super) fn state(ui: &Ui, desk: &Desk, part: ItemId, row: Rect) -> f32 {
    let Some(item) = desk.app.store.project().item(part).filter(|i| i.kind.as_str() == CUTOUT) else { return 0.0 };
    let Some(state) = desk.app.cutouts.state(item.id) else { return 0.0 };
    let room = super::mask::label(ui, row, "cutout.state");
    let (words, part, is_wrong) = crate::cutouts::words(&state);
    let (look, color) = if is_wrong { (Type::Label, tokens::DANGER) } else { (Type::Number, tokens::TEXT) };
    let painter = ui.painter().with_clip_rect(room.intersect(ui.clip_rect()));
    text_in(&painter, room, Align2::RIGHT_CENTER, &words, look, color);
    if let Some(part) = part {
        let line = row.shrink2(vec2(tokens::SPACE_3, 0.0)).with_min_y(row.bottom() - tokens::HAIRLINE);
        progress(ui.painter(), line, part);
    }
    if is_wrong {
        let over = ui.interact(row, ui.scope_id().with(("cutout_state", item.id)), Sense::hover());
        tip(over, &[label("cutout.state"), &words].join(": "), None);
    }
    row.height()
}
