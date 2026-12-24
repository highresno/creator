//! The label colour a clip gets by itself, from its picture.

use super::{LABELS, screen};
use app_color::{LabelTone, main_color};
use egui::Color32;
use std::sync::OnceLock;

/// The hue there is most of in a picture, as light as the label colours are. `None` = a grey picture.
pub fn label_of(rgba: &[u8]) -> Option<Color32> {
    static TONE: OnceLock<LabelTone> = OnceLock::new();
    let tone = TONE.get_or_init(|| {
        LabelTone::of(&LABELS.map(|(_, color)| {
            let [r, g, b, _] = color.to_array().map(|n| f64::from(n) / 255.0);
            [r, g, b]
        }))
    });
    main_color(rgba, *tone).map(screen)
}
