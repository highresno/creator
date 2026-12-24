//! Waveforms on clips and on the rows with their sound.

use super::sight::Sight;
use app_project::Layer;
use app_ui_kit::{Desk, Rect, Ui, tokens, waveform};

/// Bars at fixed places on the clip, only where it is seen. `quiet` = there are words and pictures over it.
pub fn draw(ui: &Ui, desk: &Desk, sight: &Sight, layer: &Layer, rect: Rect, quiet: bool) {
    let seen = rect.intersect(ui.clip_rect());
    if !seen.is_positive() {
        return;
    }
    let Some(wave) = desk.waves.layer(ui.ctx(), &desk.app, sight.comp.id, layer) else { return };
    let color = match (layer.sound_off, quiet) {
        (true, _) => tokens::faded(tokens::TEXT_MUTED, tokens::WAVE_OFF),
        (false, true) => tokens::faded(tokens::TEXT_MUTED, tokens::WAVE_INSIDE),
        (false, false) => tokens::TEXT_MUTED,
    };
    let (step, start) = (tokens::WAVE_STEP, sight.at(layer.span.start));
    // The bars stay on the clip when it is dragged, and do not run when he pans.
    let first = ((seen.left() - start) / step).floor().max(0.0);
    let count = ((seen.right() - start) / step - first).ceil().max(0.0) as usize;
    let from = layer.span.start.0 as f64 + sight.frames(first * step);
    let peaks = wave.columns(layer, sight.comp.fps, from, sight.frames(step), count);
    waveform::bars(&ui.painter().with_clip_rect(seen), rect, start + first * step, peaks, color);
}
