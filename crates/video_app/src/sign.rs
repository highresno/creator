//! The sign of the app on the window: on the taskbar and in Alt+Tab. It has the colour of the mode he is in. The program
//! itself and the shortcuts have the one in `build.rs`, which can not change.

use app_commands::Mode;
use image::imageops::{FilterType, resize};
use winit::window::{Icon, Window};

const EDIT: &[u8] = include_bytes!("../icon/edit.png");
const COMPOSITE: &[u8] = include_bytes!("../icon/app.png");
/// What Windows asks for on a screen where nothing is enlarged.
#[cfg(any(windows, test))]
const TASKBAR: f64 = 32.0;
const SMALL: f64 = 16.0;

/// What the window has now. Both are only given when one of them changes.
#[derive(Default)]
pub struct Sign(Option<(Mode, f64)>);

impl Sign {
    pub fn show(&mut self, mode: Mode, window: Option<&Window>) {
        let Some(window) = window else { return };
        let wanted = (mode, window.scale_factor());
        if self.0.replace(wanted) == Some(wanted) {
            return;
        }
        window.set_window_icon(of_size(mode, SMALL * wanted.1));
        #[cfg(windows)]
        winit::platform::windows::WindowExtWindows::set_taskbar_icon(window, of_size(mode, TASKBAR * wanted.1));
    }
}

fn of_size(mode: Mode, size: f64) -> Option<Icon> {
    let size = size.round().clamp(SMALL, 256.0) as u32;
    let made = eframe::icon_data::from_png_bytes(if mode == Mode::Edit { EDIT } else { COMPOSITE }).ok()?;
    let whole = image::RgbaImage::from_raw(made.width, made.height, made.rgba)?;
    Icon::from_rgba(resize(&whole, size, size, FilterType::Triangle).into_raw(), size, size).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_sign_for_every_mode_and_screen() {
        for mode in Mode::ALL {
            for scale in [1.0, 1.25, 1.5, 2.0, 3.0, 20.0] {
                assert!(of_size(mode, SMALL * scale).is_some() && of_size(mode, TASKBAR * scale).is_some());
            }
        }
    }
}
