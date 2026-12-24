//! While only some layers are shown: the view of just them, a dashed frame, and the button that ends it.

use super::view::View;
use app_project::LayerId;
use app_ui_kit::buttons::{Button, tip_of_command};
use app_ui_kit::paint::{frame, solo_frame, text, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, pos2, vec2};
use std::collections::BTreeSet;

/// Where he looked before, to go back to.
#[derive(Debug, Default)]
pub struct Before {
    layers: BTreeSet<LayerId>,
    view: Option<(View, bool)>,
}

pub enum Turned {
    /// Others are alone now: they are to be seen.
    On,
    Off(View, bool),
}

impl Before {
    pub fn turned(&mut self, now: &BTreeSet<LayerId>, view: View, moved: bool) -> Option<Turned> {
        if self.layers == *now {
            return None;
        }
        self.layers.clone_from(now);
        if now.is_empty() {
            return self.view.take().map(|(view, moved)| Turned::Off(view, moved));
        }
        self.view.get_or_insert((view, moved));
        Some(Turned::On)
    }
}

/// `whole` = the panel, `room` = the part the button stands in the corner of.
pub fn show(ui: &Ui, desk: &mut Desk, whole: Rect, room: Rect) {
    if !desk.app.is_solo() {
        return;
    }
    solo_frame(ui.painter(), whole);
    let count = desk.app.session.timeline.solo.layers.len();
    let words = format!("{} {count}", app_labels::text("timeline.solo"));
    let (pad, high) = (tokens::SPACE_1, tokens::CONTROL_SMALL);
    let icon_room = tokens::ICON + tokens::SPACE_1;
    let wide = width(ui.painter(), &words, Type::LabelStrong).ceil() + icon_room + 2.0 * tokens::SPACE_2;
    let size = vec2(3.0 * pad + high + wide, high + 2.0 * pad);
    let around = Rect::from_min_size(room.right_bottom() - vec2(tokens::SPACE_3, tokens::SPACE_3) - size, size);
    let _ = ui.interact(around, ui.scope_id().with("solo_box"), Sense::click_and_drag());
    ui.painter().rect_filled(around, tokens::RADIUS, tokens::surface_overlay());
    frame(ui.painter(), around, tokens::RADIUS, tokens::border());
    let viewer = Rect::from_min_size(around.min + vec2(pad, pad), vec2(high, high));
    let on = !desk.app.session.timeline.solo.only_timeline;
    let button = Button::new("command.layer.solo_viewer").on(on);
    let response = button.show(ui, ui.scope_id().with("solo_viewer"), viewer);
    if tip_of_command(desk, response, "layer.solo_viewer").clicked() {
        desk.run("layer.solo_viewer");
    }
    let end = Rect::from_min_size(pos2(viewer.right() + pad, viewer.top()), vec2(wide, high));
    let response = ui.interact(end, ui.scope_id().with("solo_end"), Sense::click());
    ui.painter().rect_filled(end, tokens::RADIUS, tokens::ACCENT);
    let middle = end.center().y;
    let left = end.left() + tokens::SPACE_2;
    let at = pos2(left + tokens::ICON / 2.0, middle);
    app_ui_kit::icons::icon(ui.painter(), "command.layer.solo", at, tokens::ICON, tokens::ON_ACCENT);
    let at = pos2(left + icon_room, middle);
    text(ui.painter(), at, Align2::LEFT_CENTER, &words, Type::LabelStrong, tokens::ON_ACCENT);
    if tip_of_command(desk, response, "km.solo_end").clicked() {
        desk.run("km.solo_end");
    }
}
