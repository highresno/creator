//! Waveforms on clips and on the rows with their sound.

use super::sight::Sight;
use app_audio::{FileSounds, MixInput, Waves as Made};
use app_project::Layer;
use app_ui_kit::{Desk, Rect, Ui, pos2, tokens, vec2};
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
pub struct Waves {
    /// Started the first time something with sound is seen.
    made: Option<Made>,
}

/// How often a waveform that is being made is asked for again.
const AGAIN: Duration = Duration::from_millis(120);

impl Waves {
    /// Bars at fixed places on the clip, only where it is seen. `quiet` = there are words and pictures over it.
    pub fn draw(&mut self, ui: &Ui, desk: &Desk, sight: &Sight, layer: &Layer, rect: Rect, quiet: bool) {
        let project = desk.app.store.project();
        if !project.has_sound(&layer.kind) {
            return;
        }
        let made = self.made.get_or_insert_with(|| Made::new(Arc::new(FileSounds::default())));
        let expressions = desk.app.expressions.clone();
        let input = MixInput { project: Arc::clone(project), expressions, comp: sight.comp.id, solo: None };
        let state = made.of_layer(&input, &layer.kind);
        if state.working {
            ui.ctx().request_repaint_after(AGAIN);
        }
        let Some(wave) = state.wave else { return };
        let on = !layer.sound_off;
        let color = match (on, quiet) {
            (false, _) => tokens::faded(tokens::TEXT_MUTED, tokens::WAVE_OFF),
            (true, true) => tokens::faded(tokens::TEXT_MUTED, tokens::WAVE_INSIDE),
            (true, false) => tokens::TEXT_MUTED,
        };
        let (step, start) = (tokens::WAVE_STEP, sight.at(layer.span.start));
        let seen = rect.intersect(ui.clip_rect());
        if !seen.is_positive() {
            return;
        }
        // The bars stay on the clip when it is dragged, and do not run when he pans.
        let first = ((seen.left() - start) / step).floor().max(0.0);
        let count = ((seen.right() - start) / step - first).ceil().max(0.0) as usize;
        let from = layer.span.start.0 as f64 + sight.frames(first * step);
        let peaks = wave.columns(layer, sight.comp.fps, from, sight.frames(step), count);
        let painter = ui.painter().with_clip_rect(seen);
        for (i, peak) in peaks.iter().enumerate() {
            let height = (peak.height() * (rect.height() - tokens::SPACE_1)).max(tokens::HAIRLINE);
            let x = start + (first + i as f32) * step;
            let bar = Rect::from_min_size(pos2(x, rect.center().y - height / 2.0), vec2(tokens::HAIRLINE, height));
            painter.rect_filled(bar, tokens::SQUARE, color);
        }
    }
}
