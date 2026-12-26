//! How far a cutout is, under its values.

use app_commands::CUTOUT;
use app_labels::text as label;
use app_project::ItemId;
use app_ui_kit::buttons::tip;
use app_ui_kit::paint::{progress, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, vec2};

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
