//! The small picture of a layer: on its clip and over its values.

use app_project::{Address, Layer, Value};
use app_ui_kit::paint::{checker, frame, rounded_picture};
use app_ui_kit::{Desk, Painter, Rect, pos2, tokens};

pub fn thumb(painter: &Painter, desk: &Desk, layer: &Layer, rect: Rect, edge: bool) {
    // A plain colour needs no picture, and follows his hand while he picks it.
    let color = desk.app.now().and_then(|now| desk.app.eval().value(&Address::layer(layer.id, "solid_color"), now));
    let mut is_see_through = false;
    if let Some(Value::Color(color)) = color {
        let color = tokens::picked(color);
        if !color.is_opaque() {
            checker(painter, rect);
        }
        painter.rect_filled(rect, if edge { tokens::RADIUS } else { tokens::SQUARE }, color);
    } else {
        if edge {
            painter.rect_filled(rect, tokens::SQUARE, tokens::surface_raised());
        }
        is_see_through = true;
        if let Some(thumb) = desk.thumbs.get(layer.id) {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if edge {
                rounded_picture(painter, rect, thumb.picture.id(), whole);
            } else {
                painter.image(thumb.picture.id(), rect, whole, tokens::AS_IT_IS);
            }
            is_see_through = thumb.is_see_through;
        }
    }
    if edge {
        frame(painter, rect, tokens::RADIUS, tokens::BORDER_CONTROL);
    } else if is_see_through {
        // Else nobody sees how large it is.
        frame(painter, rect, tokens::SQUARE, tokens::BORDER_CONTROL);
    }
}
