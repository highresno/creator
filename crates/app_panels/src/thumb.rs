//! The small picture of a layer: on its clip and over its values.

use app_project::{Address, Layer, Value};
use app_ui_kit::paint::{checker, frame};
use app_ui_kit::{Desk, Painter, Rect, tokens};

pub fn thumb(painter: &Painter, desk: &Desk, layer: &Layer, rect: Rect, edge: bool) {
    let color = desk.app.now().and_then(|now| desk.app.eval().value(&Address::layer(layer.id, "solid_color"), now));
    match color {
        Some(Value::Color(color)) => {
            checker(painter, rect);
            painter.rect_filled(rect, tokens::SQUARE, tokens::picked(color));
        }
        _ => {
            painter.rect_filled(rect, tokens::SQUARE, tokens::SURFACE_RAISED);
        }
    }
    if edge {
        frame(painter, rect, tokens::RADIUS, tokens::BORDER);
    }
}
