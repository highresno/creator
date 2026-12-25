//! A colour as a small tile: in rows, in the colour picker, in menus. The ONE look for it.

use crate::paint::{checker, frame};
use crate::tokens;
use egui::{Color32, Id, Painter, Rect, Response, Sense, Ui, pos2};

/// Draws it. The dot in the corner says that it is brighter than white.
pub fn draw(painter: &Painter, rect: Rect, color: [f64; 4], edge: Color32) {
    if color[3] < 1.0 {
        checker(painter, rect);
    }
    painter.rect_filled(rect, tokens::RADIUS_SMALL, tokens::picked(color));
    frame(painter, rect, tokens::RADIUS_SMALL, edge);
    if color.iter().any(|x| *x > 1.0 + 1e-6) {
        let half = tokens::SWATCH_DOT / 2.0;
        let dot = pos2(rect.right() - 2.0 - half, rect.top() + 2.0 + half);
        painter.circle_filled(dot, half + tokens::HAIRLINE, tokens::bg());
        painter.circle_filled(dot, half, tokens::TEXT);
    }
}

/// One he can press and drag. `chosen` = it is the colour he has now, or its picker is open.
pub fn swatch(ui: &Ui, id: Id, rect: Rect, color: [f64; 4], chosen: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let edge = if response.hovered() { tokens::TEXT_MUTED } else { tokens::SWATCH_EDGE };
    draw(ui.painter(), rect, color, edge);
    if chosen {
        ring(ui.painter(), rect);
    }
    response
}

pub fn ring(painter: &Painter, rect: Rect) {
    frame(painter, rect.expand(tokens::SPACE_1 / 2.0), tokens::RADIUS, tokens::accent());
}
