//! The small picture on a node, and how long it takes to make.

use app_commands::nodes::ShownGraph;
use app_project::ItemId;
use app_ui_kit::paint::{checker, frame, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Pos2, Rect, Ui, pos2, vec2};

pub(super) fn picture(ui: &Ui, desk: &Desk, shown: &ShownGraph, node: ItemId, row: Rect) {
    let place = row.shrink(tokens::SPACE_2);
    let painter = ui.painter();
    checker(painter, place);
    if let Some(picture) = desk.thumbs.node(&shown.spot(node)).and_then(|n| n.picture.as_ref()) {
        let size = picture.resolution_vec2();
        let scale = (place.width() / size.x).min(place.height() / size.y);
        let rect = Rect::from_center_size(place.center(), size * scale);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(picture.id(), rect, whole, tokens::AS_IT_IS);
    }
    frame(painter, place, tokens::RADIUS_SMALL, tokens::border());
}

/// Over the node.
pub(super) fn time(ui: &Ui, desk: &Desk, shown: &ShownGraph, node: ItemId, corner: Pos2) {
    let Some(ms) = desk.thumbs.node(&shown.spot(node)).and_then(|n| n.milliseconds) else { return };
    let words = match ms {
        ms if ms < 0.1 => "< 0.1".to_owned(),
        ms if ms < 10.0 => format!("{ms:.1}"),
        ms => format!("{ms:.0}"),
    };
    let words = format!("{words} {}", app_labels::text("unit.milliseconds"));
    let at = corner + vec2(tokens::SPACE_2, -tokens::SPACE_1);
    text(ui.painter(), at, Align2::LEFT_BOTTOM, words, Type::Small, tokens::TEXT_MUTED);
}
