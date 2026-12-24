//! A slider with a mark for each step, for a setting. A value of a layer has a number box with a ruler instead.

use crate::{keys, tokens};
use egui::{Id, Rect, Sense, Ui, lerp, pos2, remap_clamp};

/// Gives the new step. Backspace over it = back to `normal`.
pub fn steps(ui: &Ui, id: Id, rect: Rect, now: u8, (normal, most): (u8, u8)) -> u8 {
    let mut step = now.min(most);
    let grab = ui.interact(rect, id, Sense::click_and_drag());
    let ends = rect.shrink2(egui::vec2(tokens::SLIDER_KNOB / 2.0, 0.0)).x_range();
    if let Some(at) = grab.interact_pointer_pos().filter(|_| grab.is_pointer_button_down_on()) {
        step = remap_clamp(at.x, ends, 0.0..=f32::from(most)).round() as u8;
    }
    if keys::default_wanted(&grab) {
        step = normal;
    }
    let (middle, painter) = (rect.center().y, ui.painter());
    let line = Rect::from_x_y_ranges(rect.x_range(), middle - 2.0..=middle + 2.0);
    painter.rect_filled(line, tokens::RADIUS, tokens::surface_overlay());
    let place = |n: u8| lerp(ends, f32::from(n) / f32::from(most.max(1)));
    for n in 0..=most {
        let color = if n == normal { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL };
        let top = middle + tokens::SLIDER_KNOB / 2.0 + 2.0;
        painter.vline(place(n), top..=top + 4.0, (tokens::HAIRLINE, color));
    }
    painter.circle_filled(pos2(place(step), middle), tokens::SLIDER_KNOB / 2.0, tokens::TEXT);
    step
}
