//! Sound as a picture: how far it goes up and down, at any zoom.

use crate::rate::{Rate, Stereo};
use app_media::MediaError;
use app_project::Layer;
use app_time::Fps;

/// Sample moments in one step of the finest level. Zoomed in further than this, neighbours share a step.
const FINEST: u64 = 128;
/// Each level has this many times fewer steps than the one before.
const COARSER: usize = 4;

/// A column is made of at least so many steps, so it shows next to nothing of its neighbours.
const SHARP: f64 = 8.0;

/// Longer sounds get no waveform: this one takes 130 MB.
const MAX_SECONDS: u64 = 24 * 3600;

/// The lowest and the highest the sound goes in a piece of time, both sides together, -1.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Peak {
    pub low: f32,
    pub high: f32,
}

impl Peak {
    fn around(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }

    /// So many times as loud. It never goes past what can be heard.
    pub fn louder(self, times: f32) -> Self {
        let made = |n: f32| (n * times).clamp(-1.0, 1.0);
        Self { low: made(self.low), high: made(self.high) }
    }

    /// The height of a bar that stands for it: 0.0 to 1.0.
    pub fn height(self) -> f32 {
        self.high.max(-self.low)
    }
}

/// The peaks of a whole sound, in levels, so a drawing never looks at more than a few steps for each column.
/// About 5 MB for an hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Wave {
    rate: Rate,
    levels: Vec<Vec<[i16; 2]>>,
}

fn pack(peak: Peak) -> [i16; 2] {
    [peak.low, peak.high].map(|p| (p.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16)
}

fn unpack([low, high]: [i16; 2]) -> Peak {
    Peak { low: f32::from(low) / f32::from(i16::MAX), high: f32::from(high) / f32::from(i16::MAX) }
}

fn all(peaks: impl Iterator<Item = Peak>) -> Peak {
    peaks.reduce(Peak::around).unwrap_or_default()
}

impl Wave {
    /// Goes through a sound of `length` sample moments from the start. `read` gives the next piece, or stops it.
    pub fn build<E: From<MediaError>>(
        rate: Rate,
        length: u64,
        mut read: impl FnMut(i64, &mut [Stereo]) -> Result<(), E>,
    ) -> Result<Self, E> {
        // A damaged file may claim any length. Nothing is set aside for it before it has been read.
        if length > MAX_SECONDS * u64::from(rate.hz()) {
            return Err(MediaError::Damaged("longer than a day".to_owned()).into());
        }
        let mut finest = Vec::new();
        let mut buffer = vec![[0.0; 2]; crate::BLOCK * 16];
        let mut at = 0;
        while at < length {
            let count = usize::try_from(length - at).unwrap_or(usize::MAX).min(buffer.len());
            let piece = buffer.get_mut(..count).unwrap_or_default();
            read(at as i64, piece)?;
            let steps = piece.chunks(FINEST as usize);
            finest.extend(steps.map(|step| pack(all(step.iter().flatten().map(|s| Peak { low: *s, high: *s })))));
            at += count as u64;
        }
        let mut levels = vec![finest];
        while let Some(last) = levels.last().filter(|l| l.len() > 1) {
            let next = last.chunks(COARSER).map(|c| pack(all(c.iter().map(|p| unpack(*p))))).collect();
            levels.push(next);
        }
        Ok(Self { rate, levels })
    }

    /// The peak between two moments, in seconds from the beginning of the sound. Silence outside it.
    pub fn peak(&self, from: f64, to: f64) -> Peak {
        let step = |seconds: f64| seconds * self.rate.per_second() / FINEST as f64;
        let (from, to) = (step(from.min(to)), step(from.max(to)));
        let mut size = 1.0;
        let mut level = 0;
        while level + 1 < self.levels.len() && size * COARSER as f64 * SHARP <= to - from {
            size *= COARSER as f64;
            level += 1;
        }
        let steps = self.levels.get(level).map_or(&[][..], Vec::as_slice);
        if !from.is_finite() || !to.is_finite() || to <= 0.0 {
            return Peak::default();
        }
        // A hair of tolerance, so a column that ends where a step begins does not show that step.
        let first = (from.max(0.0) / size + 1e-6).floor() as usize;
        // The first step not looked at. A piece shorter than a step still shows the step it is in.
        let end = ((to / size - 1e-6).ceil() as usize).max(first.saturating_add(1)).min(steps.len());
        all(steps.get(first..end).unwrap_or_default().iter().map(|p| unpack(*p)))
    }

    /// The peak of each column of a layer in the timeline: `count` columns of `width` frames of its comp from `frame`
    /// on. Nothing where the layer is not. The wave is that of the layer's file or comp, without its volume.
    pub fn columns(&self, layer: &Layer, comp: Fps, frame: f64, width: f64, count: usize) -> Vec<Peak> {
        let (start, end) = (layer.span.start.0 as f64, layer.span.end.0 as f64);
        let column = |i: usize| {
            let from = (frame + width * i as f64).max(start);
            let to = (frame + width * (i + 1) as f64).min(end);
            if from >= to {
                return Peak::default();
            }
            self.peak(layer.source_time(from, comp), layer.source_time(to, comp))
        };
        (0..count).map(column).collect()
    }
}
