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

/// The sign of the app. As `crates/video_app/icon/`.
pub struct Brand {
    pub tile: Color32,
    /// Each blade of the shutter, from one end to the other.
    pub blades: [[Color32; 3]; 3],
    /// The light on the edge of a blade.
    pub edge: Color32,
}

pub fn brand() -> Brand {
    match NOW.get() {
        Mode::Edit => Brand {
            tile: grey(0x38_26_1F),
            blades: [
                [grey(0xFB_D5_CB), grey(0xF7_A6_93), grey(0xE8_77_5C)],
                [grey(0xE8_77_5C), grey(0xBE_4A_30), grey(0x7A_2A_1B)],
                [grey(0xF7_A6_93), grey(0xE8_77_5C), grey(0xBE_4A_30)],
            ],
            edge: grey(0xFF_F6_F3),
        },
        Mode::Composite => Brand {
            tile: grey(0x29_25_38),
            blades: [
                [grey(0xDC_D2_FB), grey(0xB9_A5_F6), grey(0x9B_7F_E8)],
                [grey(0x9B_7F_E8), grey(0x64_46_C4), grey(0x3D_2A_80)],
                [grey(0xB9_A5_F6), grey(0x9B_7F_E8), grey(0x64_46_C4)],
            ],
            edge: grey(0xF8_F5_FF),
        },
    }
}

/// Words and signs on it.
pub fn on_accent() -> Color32 {
    match NOW.get() {
        Mode::Edit => grey(0x1F_13_10),
        Mode::Composite => grey(0x14_12_1C),
    }
}
