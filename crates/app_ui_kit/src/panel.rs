//! The frame around every panel: edge, head with its sign, and room for what is in it.

use crate::buttons::{Button, Look, tip};
use crate::paint::{bottom_line, frame};
use crate::{keys, tokens};
use app_commands::keys::Panel;
use egui::{Context, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};

/// What is left to draw in.
pub struct Inside {
    /// The head, right of the sign.
    pub head: Rect,
    pub body: Rect,
}

/// `hot` = the pointer is in it, so keys go to it.
pub fn panel(ui: &Ui, panel: Panel, rect: Rect, hot: bool) -> Inside {
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::RADIUS, tokens::SURFACE);
    frame(painter, rect, tokens::RADIUS, if hot { tokens::BORDER_CONTROL } else { tokens::BORDER });
    let inner = rect.shrink(tokens::HAIRLINE);
    let head = inner.with_max_y(inner.top() + tokens::CONTROL);
    bottom_line(painter, head, tokens::BORDER);
    let sign = small_button(head, head.left() + tokens::SPACE_1);
    let code = panel.code();
    let response =
        Button::new(&format!("panel_{code}")).look(Look::Sign).show(ui, ui.scope_id().with(("sign", code)), sign);
    tip(response, app_labels::text(&format!("editor.{code}")), None);
    Inside { head: head.with_min_x(sign.right() + 2.0), body: inner.with_min_y(head.bottom()) }
}

/// A button of 24 in a head, from `left`.
pub fn small_button(head: Rect, left: f32) -> Rect {
    let size = tokens::CONTROL_SMALL;
    Rect::from_min_size(pos2(left, head.center().y - tokens::HAIRLINE / 2.0 - size / 2.0), vec2(size, size))
}

/// Something of its own inside `rect`: nothing is drawn outside it.
pub fn inside<T>(ui: &mut Ui, rect: Rect, name: &str, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(name));
    child.shrink_clip_rect(rect);
    draw(&mut child)
}

/// The space between two panels, that he can drag. Gives how far it was dragged now.
pub fn divider(ui: &Ui, id: Id, rect: Rect) -> f32 {
    let standing = rect.height() > rect.width();
    let cursor = if standing { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical };
    let response = ui.interact(rect, id, Sense::drag()).on_hover_and_drag_cursor(cursor);
    if response.hovered() || response.dragged() {
        ui.painter().rect_filled(rect.shrink(1.0), tokens::SQUARE, tokens::BORDER);
    }
    if standing { response.drag_delta().x } else { response.drag_delta().y }
}

/// At the start of each picture.
pub fn begin(ctx: &Context, desk: &mut crate::Desk) {
    keys::forget_right_button(ctx);
    desk.value_under_pointer = None;
}
