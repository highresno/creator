//! Waveforms on clips and on the rows with their sound.

use super::sight::Sight;
use app_audio::amplitude;
use app_project::{Address, Layer};
use app_ui_kit::{Desk, Rect, Ui, tokens, waveform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// There are words and pictures over it.
    OnClip,
    InRow,
    /// As it is in the file, faint, behind the one that is heard.
    Behind,
}

/// Bars at fixed places on the clip, only where it is seen. They are as high as it is heard: the volume is in them.
pub fn draw(ui: &Ui, desk: &Desk, sight: &Sight, layer: &Layer, rect: Rect, look: Look) {
    let seen = rect.intersect(ui.clip_rect());
    if !seen.is_positive() {
        return;
    }
    let Some(wave) = desk.waves.layer(ui.ctx(), &desk.app, sight.comp.id, layer) else { return };
    let color = match (layer.sound_off, look) {
        (true, Look::Behind) => return,
        (true, _) => tokens::faded(tokens::TEXT_MUTED, tokens::WAVE_OFF),
        (false, Look::OnClip) => tokens::faded(tokens::TEXT, tokens::WAVE_INSIDE),
        (false, Look::InRow) => tokens::TEXT_MUTED,
        (false, Look::Behind) => tokens::faded(tokens::TEXT_MUTED, tokens::WAVE_BEHIND),
    };
    let (step, start) = (tokens::WAVE_STEP, sight.at(layer.span.start));
    // The bars stay on the clip when it is dragged, and do not run when he pans.
    let first = ((seen.left() - start) / step).floor().max(0.0);
    let count = ((seen.right() - start) / step - first).ceil().max(0.0) as usize;
    let (from, wide) = (layer.span.start.0 as f64 + sight.frames(first * step), sight.frames(step));
    let peaks = wave.columns(layer, sight.comp.fps, from, wide, count);
    let times = heard(desk, sight, layer, look);
    let peaks = peaks.into_iter().enumerate().map(|(i, peak)| peak.louder(times(from + wide * (i as f64 + 0.5))));
    waveform::bars(&ui.painter().with_clip_rect(seen), rect, start + first * step, peaks, color);
}

/// How many times as loud a layer is on a frame. When another value or code decides, the wave is that of the file:
/// working it out for each bar would take too long.
fn heard<'a>(desk: &Desk, sight: &'a Sight, layer: &'a Layer, look: Look) -> impl Fn(f64) -> f32 + 'a {
    let at = Address::layer(layer.id, "volume");
    let silent = desk.app.store.project().spec(&at).and_then(|s| s.min).unwrap_or(f64::NEG_INFINITY);
    let follows = look != Look::Behind && desk.app.is_free_to_draw(&at);
    let prop = layer.params.get("volume").filter(|_| follows);
    move |frame| {
        let decibel = prop.and_then(|p| p.keyed_value(frame).number());
        let faded = if look == Look::Behind { 1.0 } else { sight.comp.faded(layer, frame).sound() };
        (decibel.map_or(1.0, |d| amplitude(d, silent)) * faded) as f32
    }
}
