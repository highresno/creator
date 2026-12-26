//! The head of the panel: the tool, the searches, auto key, and Start, End and Length.

use super::ruler;
use super::searches::Searches;
use app_commands::Mode;
use app_ui_kit::buttons::tip_of_command;
use app_ui_kit::panel::small_button;
use app_ui_kit::{Desk, Rect, Sense, Stroke, Ui, tokens};

pub fn show(ui: &mut Ui, desk: &mut Desk, head: Rect, searches: &mut Searches) {
    if desk.app.comp().is_none() {
        return;
    }
    let right = ruler::range_fields(ui, desk, head);
    let auto = small_button(head, right - 30.0);
    auto_key(ui, desk, auto);
    let button = small_button(head, head.left());
    crate::viewer::tool_button(ui, desk, button, desk.app.session.timeline.tool.command(), super::pie_id());
    let room = head.with_min_x(button.right() + tokens::SPACE_1).with_max_x(auto.left() - tokens::SPACE_2);
    let comp = desk.app.session.comp.map(app_project::Thing::Comp);
    let left = comp.map_or(room.right(), |comp| crate::linked::show(ui, desk, room, comp));
    let room = room.with_max_x(left);
    if desk.app.mode() == Mode::Composite {
        searches.buttons(ui, desk, room);
    }
}

/// Red when on: every change makes a key.
fn auto_key(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let on = desk.app.session.auto_key;
    let response = ui.interact(rect, ui.scope_id().with("auto_key"), Sense::click());
    let ground = match (on, response.hovered()) {
        (true, _) => Some(tokens::faded(tokens::RECORD, 0.16)),
        (_, true) => Some(tokens::surface_raised()),
        _ => None,
    };
    if let Some(ground) = ground {
        ui.painter().rect_filled(rect, tokens::RADIUS, ground);
    }
    let color = if on { tokens::RECORD } else { tokens::TEXT_MUTED };
    if on {
        ui.painter().circle_filled(rect.center(), 5.5, color);
    } else {
        ui.painter().circle_stroke(rect.center(), 5.0, Stroke::new(1.0, color));
    }
    if tip_of_command(desk, response, "time.auto_key").clicked() {
        desk.run("time.auto_key");
    }
}
