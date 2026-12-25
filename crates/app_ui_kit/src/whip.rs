//! A line he pulls from one thing to another: from a layer to its parent, from code to the value it should read. The
//! ONE way to do that. What it lands on is what the panels say is under the pointer (`Session::pointed`).

use crate::board::on_screen;
use crate::buttons::{Button, tip};
use crate::{Desk, keys, tokens};
use app_commands::Pointed;
use egui::{CursorIcon, Id, LayerId, Order, Rect, Sense, Stroke, Ui};

/// Is the line from this button on its way, or let go in this picture?
pub fn is_pulled(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id.with("pulled"))).unwrap_or(false)
}

/// The button he pulls it from. Gives what he let go on. A click does nothing by itself.
pub fn whip(ui: &Ui, desk: &mut Desk, id: Id, rect: Rect, (sign, words): (&str, &str)) -> Option<Pointed> {
    let button = Button::new(sign).icon_size(tokens::ICON_SMALL).color(tokens::TEXT);
    let _ = tip(button.show(ui, id.with("button"), rect), words, None);
    let response = ui.interact(rect, id, Sense::drag()).on_hover_and_drag_cursor(CursorIcon::Crosshair);
    let (pulled, dropped) = (id.with("pulled"), id.with("given_up"));
    if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().data_mut(|d| d.insert_temp(pulled, true));
    }
    if !ui.ctx().data(|d| d.get_temp::<bool>(pulled)).unwrap_or(false) {
        return None;
    }
    let cancelled = keys::cancelled(ui.ctx());
    if cancelled || !response.dragged() {
        ui.ctx().data_mut(|d| {
            d.remove::<bool>(pulled);
            d.remove::<bool>(dropped);
        });
        return (!cancelled).then(|| desk.pointed_before.clone());
    }
    (desk.pulling, desk.pulled) = (true, true);
    if let Some(to) = ui.ctx().pointer_latest_pos() {
        let over_all = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, id));
        let from = on_screen(ui, rect).center();
        over_all.line_segment([from, to], Stroke::new(tokens::WHIP + 2.0 * tokens::HAIRLINE, tokens::HALO));
        over_all.line_segment([from, to], Stroke::new(tokens::WHIP, tokens::accent()));
    }
    ui.ctx().request_repaint();
    None
}
