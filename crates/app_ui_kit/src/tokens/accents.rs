//! The colour of what is on, selected or active, and of the playhead. Each mode has its own, so he sees which one he is in.

use super::grey;
use app_commands::Mode;
use egui::{Color32, Context};
use std::cell::Cell;

thread_local! {
    /// Of the thread that draws the window.
    static NOW: Cell<Mode> = const { Cell::new(Mode::Composite) };
}

/// Every frame, before anything is drawn.
pub fn set_mode(ctx: &Context, mode: Mode) {
    if NOW.get() != mode {
        NOW.set(mode);
        ctx.all_styles_mut(super::style);
        ctx.request_repaint();
    }
}

/// On, selected, active. The playhead.
pub fn accent() -> Color32 {
    accent_of(NOW.get())
}

pub fn accent_of(mode: Mode) -> Color32 {
    match mode {
        Mode::Edit => grey(0xF7_A6_93),
        Mode::Composite => grey(0xB9_A5_F6),
    }
}

/// The sign of the app: the tile, and the three colours of the ring. As `crates/video_app/icon/`.
pub fn brand() -> [Color32; 4] {
    match NOW.get() {
        Mode::Edit => [grey(0x38_26_1F), grey(0xE8_77_5C), grey(0xF7_A6_93), grey(0xFB_D5_CB)],
        Mode::Composite => [grey(0x29_25_38), grey(0x9B_7F_E8), grey(0xB9_A5_F6), grey(0xDC_D2_FB)],
    }
}

/// Words and signs on it.
pub fn on_accent() -> Color32 {
    match NOW.get() {
        Mode::Edit => grey(0x1F_13_10),
        Mode::Composite => grey(0x14_12_1C),
    }
}
