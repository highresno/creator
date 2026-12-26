//! The sound of a comp. The ONE place sound is put together: playing, export and the waveform of a comp all ask here.

use crate::rate::{Rate, Stereo};
use crate::resample::Resampler;
use crate::source::{SoundSource, read_stereo, sound_facts};
use app_media::MediaError;
use app_project::{
    Address, Comp, CompId, Eval, Expressions, Layer, LayerId, LayerKind, MediaId, MediaItem, Moment, Project, Span,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// It is worked out in blocks that always begin on a multiple of this, so the sound is the very same whichever piece
/// is asked for: after a jump, while playing and in an export.
pub const BLOCK: usize = 1024;
/// Volume and time are worked out this often, and go evenly in between: about every 2 ms.
const STEP: usize = 128;
const POINTS: usize = BLOCK / STEP + 1;

/// What each corner of the steps of a block is: a frame, a time or a volume.
type Points = [f64; POINTS];
type Block = [Stereo; BLOCK];

/// What to listen to. Cheap to copy, and a whole project of its own, so nobody waits for the one who mixes.
#[derive(Clone)]
pub struct MixInput {
    pub project: Arc<Project>,
    /// Runs the code he writes on values (`app_expr`).
    pub expressions: Option<Arc<dyn Expressions + Send + Sync>>,
    pub comp: CompId,
    /// Only these layers of `comp` are heard. `None` = all of them. Comps inside it are heard whole.
    pub solo: Option<BTreeSet<LayerId>>,
}

/// Files that could not be heard, and why. The rest is heard.
pub type Faults = BTreeMap<MediaId, MediaError>;

pub struct Mixer {
    reader: Arc<dyn SoundSource>,
    rate: Rate,
    resampler: Resampler,
}

impl Mixer {
    /// `rate` is the rate of the result: that of the sound card or of the file to write.
    pub fn new(reader: Arc<dyn SoundSource>, rate: Rate) -> Self {
        Self { reader, rate, resampler: Resampler::default() }
    }

    pub fn rate(&self) -> Rate {
        self.rate
    }

    /// Fills `out` with the sound from sample moment `from` on (`Rate::first_sample` of a frame). It may go above 1.0:
    /// who writes it to a file or a sound card cuts it there. The range of the comp is not looked at. Quickest in whole
    /// blocks: `from` a multiple of `BLOCK`.
    pub fn mix(&mut self, input: &MixInput, from: i64, out: &mut [Stereo]) -> Faults {
        let mut faults = Faults::new();
        let Some(comp) = input.project.comp(input.comp) else {
            out.fill([0.0; 2]);
            return faults;
        };
        let mut eval = Eval::new(&input.project);
        if let Some(runner) = &input.expressions {
            eval = eval.with_expressions(runner.as_ref());
        }
        let size = BLOCK as i64;
        let mut at = from;
        let mut rest = out;
        while !rest.is_empty() {
            let start = at.div_euclid(size) * size;
            let skip = (at - start) as usize;
            let count = rest.len().min(BLOCK - skip);
            let frames = std::array::from_fn(|i| self.rate.exact_frame(start + (i * STEP) as i64, comp.fps));
            let mut block = [[0.0; 2]; BLOCK];
            let mut pass = Pass { mixer: self, eval: &eval, faults: &mut faults };
            pass.add_comp(comp, input.solo.as_ref(), &frames, &mut block);
            let (now, later) = rest.split_at_mut(count);
            now.iter_mut().zip(block.iter().skip(skip)).for_each(|(to, sample)| {
                // A damaged file can hold numbers so large that together they are none.
                *to = sample.map(|s| if s.is_finite() { s } else { 0.0 });
            });
            (rest, at) = (later, at + count as i64);
        }
        faults
    }
}

/// One block being mixed.
struct Pass<'a> {
    mixer: &'a mut Mixer,
    eval: &'a Eval<'a>,
    faults: &'a mut Faults,
}

impl Pass<'_> {
    /// `frames`: the frames of this comp that are heard.
    fn add_comp(&mut self, comp: &Comp, solo: Option<&BTreeSet<LayerId>>, frames: &Points, out: &mut Block) {
        let wanted = |l: &&Arc<Layer>| solo.is_none_or(|s| s.contains(&l.id)) && comp.is_sound_on(l);
        for layer in comp.layers().filter(wanted) {
            if !touches(frames, layer.span) {
                continue;
            }
            let Some(volume) = self.volume(comp, layer, frames) else { continue };
            let times = frames.map(|f| layer.source_time(f, comp.fps));
            let mut sound = Box::new([[0.0; 2]; BLOCK]);
            match &layer.kind {
                LayerKind::Video { .. } | LayerKind::Audio { .. } => {
                    let Some(media) = self.eval.media_of(layer) else { continue };
                    let item = self.eval.project().media_item(media).filter(|m| m.facts.has_sound);
                    let Some(item) = item else { continue };
                    let beside = [(0, 1), (POINTS - 1, POINTS - 2)].map(|(end, next)| 2.0 * frames[end] - frames[next]);
                    let beside = beside.map(|f| layer.source_time(f, comp.fps));
                    if let Err(fault) = self.read_file(item, (&times, beside), &mut sound) {
                        self.faults.insert(media, fault);
                        continue;
                    }
                }
                LayerKind::Comp { comp: inner } => {
                    let Some(inner) = self.eval.project().comp(*inner) else { continue };
                    let inside = times.map(|t| inner.frame_inside(t));
                    if !touches(&inside, inner.range) {
                        continue;
                    }
                    let outside = self.eval.enter(layer.id);
                    self.add_comp(inner, None, &inside, &mut sound);
                    self.eval.leave(outside);
                    for (sample, frame) in sound.iter_mut().zip(each(&inside)) {
                        if !inner.range.holds(frame) {
                            *sample = [0.0; 2];
                        }
                    }
                }
                _ => continue, // only pictures: `Project::has_sound`
            }
            let amounts = each(frames).zip(each(&volume));
            for ((to, sample), (frame, amount)) in out.iter_mut().zip(sound.iter()).zip(amounts) {
                if layer.span.holds(frame) {
                    to[0] += sample[0] * amount as f32;
                    to[1] += sample[1] * amount as f32;
                }
            }
        }
    }

    /// How much of the layer is heard. `None` = nothing at all.
    fn volume(&self, comp: &Comp, layer: &Layer, frames: &Points) -> Option<Points> {
        let at = Address::layer(layer.id, "volume");
        let prop = layer.params.get("volume")?;
        let silent = self.eval.project().spec(&at).and_then(|s| s.min).unwrap_or(f64::NEG_INFINITY);
        let amount = |frame| {
            let moment = Moment { comp: comp.id, frame };
            amplitude(self.eval.value(&at, moment).and_then(|v| v.number()).unwrap_or(0.0), silent)
        };
        // Who shows the comp may have keyframes for it.
        let is_set_outside = comp.input_of(&at).is_some();
        let still = !is_set_outside && prop.keys.is_empty() && prop.drivers.is_empty() && prop.expression.is_none();
        let mut volume = if still { [amount(frames[0]); POINTS] } else { frames.map(amount) };
        for (volume, frame) in volume.iter_mut().zip(frames) {
            *volume *= comp.faded(layer, *frame).sound();
        }
        volume.iter().any(|v| *v > 0.0).then_some(volume)
    }

    /// `beside`: the times one step before the block and one after it, so it goes softly over from one to the next.
    fn read_file(
        &mut self,
        item: &MediaItem,
        (times, beside): (&Points, [f64; 2]),
        out: &mut Block,
    ) -> Result<(), MediaError> {
        let (facts, rate) = sound_facts(&*self.mixer.reader, item)?;
        let places = times.map(|t| t * rate.per_second());
        let ends = [places[0], places[POINTS - 1]];
        if ends.iter().all(|p| *p < -1e4) || places.iter().all(|p| *p > facts.moments as f64 + 1e4) {
            return Ok(());
        }
        let reader = Arc::clone(&self.mixer.reader);
        let mut stretch = |ends, out: &mut [Stereo]| {
            self.mixer.resampler.stretch(ends, out, |first, buffer| read_stereo(&*reader, item, &facts, first, buffer))
        };
        let usual = STEP as f64 * rate.per_second() / self.mixer.rate.per_second();
        let [before, after] = beside.map(|t| t * rate.per_second());
        let around: Vec<f64> = std::iter::once(before).chain(places).chain([after]).collect();
        let steps: Vec<f64> = around.windows(2).map(|w| w[1] - w[0]).collect();
        if is_even(&places) && steps.iter().all(|s| is_heard(s / usual)) {
            return stretch(ends, out);
        }
        for ((places, steps), part) in around.windows(2).skip(1).zip(steps.windows(3)).zip(out.chunks_mut(STEP)) {
            let (&[start, end], &[before, now, after]) = (places, steps) else { continue };
            let [before_is, now_is, after_is] = [before, now, after].map(|s| is_heard(s / usual));
            if now_is {
                stretch([start, end], part)?;
                fade(part, [before_is || is_jump(before / usual), after_is || is_jump(after / usual)]);
            } else if is_jump(now / usual) {
                // What came before goes on while it is faded out, and what comes after is faded in.
                let mut next = [[0.0; 2]; STEP];
                if before_is {
                    stretch([start, start + before], part)?;
                    fade(part, [true, false]);
                }
                if after_is {
                    stretch([end - after, end], &mut next)?;
                    fade(&mut next, [false, true]);
                }
                for (to, more) in part.iter_mut().zip(next) {
                    *to = [to[0] + more[0], to[1] + more[1]];
                }
            }
        }
        Ok(())
    }
}

/// Faster than this it is a jump in the film, and slower than the other it stands still. 1 = as it was recorded.
const HEARD: [f64; 2] = [0.02, 16.0];

fn is_heard(speed: f64) -> bool {
    (HEARD[0]..=HEARD[1]).contains(&speed.abs())
}

fn is_jump(speed: f64) -> bool {
    speed.abs() > HEARD[1]
}

/// Up from nothing at an end that is not on, or down to it.
fn fade(part: &mut [Stereo], on: [bool; 2]) {
    let [from, to] = on.map(|on| if on { 1.0 } else { 0.0 });
    if from + to == 2.0 {
        return;
    }
    let long = part.len() as f32;
    for (i, sample) in part.iter_mut().enumerate() {
        let loud = from + (to - from) * i as f32 / long;
        *sample = sample.map(|s| s * loud);
    }
}

/// From dB to how much. The lowest a volume can be is silence.
pub fn amplitude(decibel: f64, silent: f64) -> f64 {
    if decibel <= silent { 0.0 } else { 10_f64.powf(decibel / 20.0) }
}

/// Can any of the block be inside the span? Between its corners time goes evenly.
fn touches(frames: &Points, span: Span) -> bool {
    let low = frames.iter().copied().fold(f64::INFINITY, f64::min);
    let high = frames.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    low < span.end.0 as f64 && span.start.0 as f64 <= high + 1e-6
}

/// The value at each sample moment of a block, evenly between its corners.
fn each(points: &Points) -> impl Iterator<Item = f64> {
    points.windows(2).flat_map(|ends| {
        let (a, b) = (ends.first().copied().unwrap_or(0.0), ends.last().copied().unwrap_or(0.0));
        (0..STEP).map(move |i| a + (b - a) * (i as f64 / STEP as f64))
    })
}

fn is_even(points: &Points) -> bool {
    let step = (points[POINTS - 1] - points[0]) / (POINTS - 1) as f64;
    points.iter().enumerate().all(|(i, p)| (p - (points[0] + step * i as f64)).abs() < 1e-3)
}
