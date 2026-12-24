//! Sound as bars, on a clip, in a row, in the media. Made on other threads; the same files as those that are played.

use crate::tokens;
use app_audio::{FileSounds, MixInput, Peak, Wave, WaveState, Waves};
use app_commands::App;
use app_project::{CompId, Layer, MediaItem};
use egui::{Color32, Context, Painter, Rect, pos2, vec2};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// How often a waveform that is being made is asked for again.
const AGAIN: Duration = Duration::from_millis(120);

#[derive(Default)]
pub struct Waveforms {
    pub files: Arc<FileSounds>,
    made: RefCell<Made>,
}

#[derive(Default)]
struct Made {
    /// Started the first time something with sound is seen.
    waves: Option<Waves>,
    /// Of each file, when its waveform was made: another number means it was changed on the disk.
    rounds: HashMap<String, u64>,
}

impl Waveforms {
    /// What a layer of the comp shows. `None` = it has no sound, or not yet.
    pub fn layer(&self, ctx: &Context, app: &App, comp: CompId, layer: &Layer) -> Option<Arc<Wave>> {
        let project = app.store.project();
        if !project.has_sound(&layer.kind) {
            return None;
        }
        let item = layer.kind.media().and_then(|m| project.media_item(m));
        let input = MixInput { project: Arc::clone(project), expressions: app.expressions.clone(), comp, solo: None };
        self.ask(ctx, app, item, |waves| waves.of_layer(&input, &layer.kind))
    }

    pub fn file(&self, ctx: &Context, app: &App, item: &Arc<MediaItem>) -> Option<Arc<Wave>> {
        self.ask(ctx, app, Some(item), |waves| waves.of_file(item))
    }

    fn ask(
        &self,
        ctx: &Context,
        app: &App,
        item: Option<&Arc<MediaItem>>,
        ask: impl FnOnce(&mut Waves) -> WaveState,
    ) -> Option<Arc<Wave>> {
        let mut made = self.made.borrow_mut();
        let Made { waves, rounds } = &mut *made;
        let waves = waves.get_or_insert_with(|| Waves::new(self.files.clone()));
        if let Some(item) = item {
            let round = app.files.round_of(Path::new(&item.path));
            if rounds.insert(item.path.clone(), round).is_some_and(|before| before != round) {
                waves.look_again(item);
            }
        }
        let state = ask(waves);
        if state.working {
            ctx.request_repaint_after(AGAIN);
        }
        state.wave
    }
}

/// Bars from the middle, `tokens::WAVE_STEP` apart, the first with its left side at `left`.
pub fn bars(painter: &Painter, rect: Rect, left: f32, peaks: impl IntoIterator<Item = Peak>, color: Color32) {
    for (i, peak) in peaks.into_iter().enumerate() {
        let height = (peak.height() * (rect.height() - tokens::SPACE_1)).max(tokens::HAIRLINE);
        let at = pos2(left + i as f32 * tokens::WAVE_STEP, rect.center().y - height / 2.0);
        painter.rect_filled(Rect::from_min_size(at, vec2(tokens::HAIRLINE, height)), tokens::SQUARE, color);
    }
}

/// All of a sound, over the whole place.
pub fn whole(painter: &Painter, rect: Rect, wave: &Wave, seconds: f64, color: Color32) {
    let count = (rect.width() / tokens::WAVE_STEP).floor().max(1.0);
    let of_one = seconds / f64::from(count);
    let peaks = (0..count as usize).map(|i| wave.peak(i as f64 * of_one, (i + 1) as f64 * of_one));
    bars(painter, rect, rect.left(), peaks, color);
}
