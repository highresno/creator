//! Moving around in a panel, the same in all of them: the wheel zooms, Alt + wheel goes through time, Ctrl + wheel
//! sideways, the middle button takes hold of the view.

use crate::keys;
use egui::{Event, MouseWheelUnit, PointerButton, Pos2, Rect, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moved {
    /// So many times larger, around this point.
    Zoom(f32, Pos2),
    /// So many frames.
    Time(f32),
    Pan(Vec2),
}

/// A notch of the wheel makes things this much larger.
const NOTCH: f32 = 1.1;
/// A touchpad or a fine wheel gives pixels: this many are a notch.
const NOTCH_PIXELS: f32 = 100.0;

/// What the wheel and the middle button do to a view now, while the pointer is in it.
pub fn moved(ui: &Ui, rect: Rect) -> Option<Moved> {
    let ctx = ui.ctx();
    let at = ctx.pointer_latest_pos().filter(|p| rect.contains(*p) && ui.rect_contains_pointer(rect));
    let (dragged, began) = ctx.input(|i| {
        let middle = i.pointer.button_down(PointerButton::Middle);
        (middle.then(|| i.pointer.delta()), i.pointer.press_origin())
    });
    if let Some(by) = dragged.filter(|d| *d != Vec2::ZERO && began.is_some_and(|b| rect.contains(b))) {
        return Some(Moved::Pan(by));
    }
    let at = at?;
    let notches: f32 = ctx.input(|i| {
        let wheel = i.events.iter().filter_map(|e| match e {
            Event::MouseWheel { unit, delta, .. } => Some(match unit {
                MouseWheelUnit::Point => delta.y / NOTCH_PIXELS,
                MouseWheelUnit::Line | MouseWheelUnit::Page => delta.y,
            }),
            _ => None,
        });
        wheel.sum()
    });
    if notches == 0.0 {
        return None;
    }
    Some(if keys::through_time(ctx) {
        Moved::Time(-notches)
    } else if keys::sideways(ctx) {
        Moved::Pan(Vec2::new(notches * NOTCH_PIXELS, 0.0))
    } else {
        Moved::Zoom(NOTCH.powf(notches), at)
    })
}
