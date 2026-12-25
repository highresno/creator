//! The greys things lie on. He sets how light they are in the settings; text and colours with a meaning stay.

use super::{grey, screen};
use egui::{Color32, Context};
use std::array::from_fn;
use std::cell::Cell;

/// The steps of the setting: 0 is the darkest.
pub const LIGHTEST: u8 = 10;
pub const NORMAL: u8 = 5;

/// Darkest first. Named by the functions below.
const GREYS: [Color32; 9] = [
    grey(0x11_11_13),
    grey(0x18_18_1B),
    grey(0x1C_1C_20),
    grey(0x23_23_27),
    grey(0x26_26_2C),
    grey(0x2B_2B_30),
    grey(0x2E_2E_35),
    grey(0x34_34_3B),
    grey(0x4A_4A_52),
];

thread_local! {
    /// Of the thread that draws the window.
    static NOW: Cell<(u8, [Color32; 9])> = const { Cell::new((NORMAL, GREYS)) };
}

/// Every frame, before anything is drawn.
pub fn set_brightness(ctx: &Context, step: u8) {
    let step = step.min(LIGHTEST);
    if NOW.get().0 != step {
        NOW.set((step, from_fn(|i| shade(GREYS[i], step))));
        ctx.all_styles_mut(super::style);
        ctx.request_repaint();
    }
}

/// Even steps for the eye. Darker keeps how far the greys are from each other, lighter lifts them all as much.
fn shade(color: Color32, step: u8) -> Color32 {
    let away = f64::from(step) - f64::from(NORMAL);
    let [r, g, b, _] = color.to_array().map(|n| f64::from(n) / 255.0);
    let changed = app_color::with_lightness([r, g, b], |l| match away {
        0.0 => l,
        _ if away < 0.0 => l * (1.0 + 0.09 * away),
        _ => l + 0.025 * away,
    });
    screen(changed)
}

fn now(which: usize) -> Color32 {
    NOW.get().1[which]
}

/// The board under the picture, empty tracks, the space between panels.
pub fn bg() -> Color32 {
    now(0)
}

/// Tooltips, search.
pub fn floating() -> Color32 {
    now(1)
}

pub fn surface() -> Color32 {
    now(2)
}

/// Hover on a surface, fields.
pub fn surface_raised() -> Color32 {
    now(4)
}

/// Hover on a field or tile.
pub fn surface_overlay() -> Color32 {
    now(6)
}

pub fn menu() -> Color32 {
    surface_overlay()
}

pub fn menu_hover() -> Color32 {
    now(8)
}

pub fn menu_border() -> Color32 {
    menu_hover()
}

/// Hairlines between things.
pub fn border() -> Color32 {
    now(7)
}

/// The dots on the board.
pub fn dot() -> Color32 {
    border()
}

/// Under a picture that is see-through.
pub fn checker() -> [Color32; 2] {
    [now(5), now(3)]
}

/// What a see-through picture lies on, both squares as one colour, 0 to 1.
pub fn behind_picture() -> [f64; 3] {
    let [a, b] = checker().map(|c| c.to_array());
    from_fn(|i| (f64::from(a[i]) + f64::from(b[i])) / 510.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_those_of_the_prototype() {
        assert_eq!(GREYS.map(|g| shade(g, NORMAL)), GREYS);
        let surface = |step| shade(GREYS[2], step).to_array()[..3].to_vec();
        assert_eq!((surface(0), surface(10)), (vec![6, 6, 9], vec![59, 59, 63]));
    }
}
