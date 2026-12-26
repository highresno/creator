//! Sound at another speed or rate, or from between two samples. The ONE place where it is done.

use crate::rate::Stereo;
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// Waves of the filter on each side of the middle. More = steeper: this keeps what can be heard up to about 19 kHz.
const WAVES: f64 = 32.0;
/// The filter is worked out for this many places between two samples; between those it is mixed.
const PLACES: usize = 512;
/// How far down what does not fit is pushed: 9 is about -90 dB.
const KAISER: f64 = 9.0;
/// Leaves room for the slope of the filter below half the rate.
const SLOPE: f64 = 0.95;
/// Faster than this it is only noise; the filter would grow without end.
const MAX_SPEED: f64 = 64.0;

/// How many filters there are from one speed to twice that.
const GRADES: f64 = 32.0;

/// A low-pass filter of one speed: a windowed sinc.
struct Filter {
    half: i64,
    /// `PLACES + 1` rows of `2 * half` numbers.
    rows: Vec<f32>,
}

impl Filter {
    fn new(speed: f64) -> Self {
        let cutoff = SLOPE / speed.max(1.0);
        let half = (WAVES * speed.max(1.0)).ceil();
        let width = 2 * half as usize;
        let mut rows = Vec::with_capacity((PLACES + 1) * width);
        for place in 0..=PLACES {
            let middle = half - 1.0 + place as f64 / PLACES as f64;
            let row: Vec<f64> = (0..width).map(|i| weight(i as f64 - middle, cutoff, half)).collect();
            // Every place lets a constant through as it is, so there is no hum from the table itself.
            let sum: f64 = row.iter().sum();
            rows.extend(row.iter().map(|w| (w / sum) as f32));
        }
        Self { half: half as i64, rows }
    }

    fn row(&self, place: usize) -> &[f32] {
        let width = 2 * self.half as usize;
        self.rows.get(place * width..(place + 1) * width).unwrap_or_default()
    }

    /// `source` begins at sample moment `first`.
    fn sample(&self, source: &[Stereo], first: i64, at: f64) -> Stereo {
        let whole = at.floor();
        let place = (at - whole) * PLACES as f64;
        let (row, part) = (place as usize, place.fract() as f32);
        let begin = usize::try_from(whole as i64 + 1 - self.half - first).unwrap_or(usize::MAX);
        let mut out = [0.0; 2];
        let weights = self.row(row).iter().zip(self.row((row + 1).min(PLACES)));
        for (sample, (a, b)) in source.get(begin..).unwrap_or_default().iter().zip(weights) {
            let weight = a + (b - a) * part;
            out[0] += sample[0] * weight;
            out[1] += sample[1] * weight;
        }
        out
    }
}

fn weight(x: f64, cutoff: f64, half: f64) -> f64 {
    let sinc = if x.abs() < 1e-9 { 1.0 } else { (PI * x * cutoff).sin() / (PI * x * cutoff) };
    let edge = 1.0 - (x / half).powi(2);
    if edge < 0.0 { 0.0 } else { sinc * bessel(KAISER * edge.sqrt()) / bessel(KAISER) }
}

/// The Bessel function I0, which the Kaiser window is made of.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..40 {
        term *= (x / 2.0 / f64::from(k)).powi(2);
        sum += term;
    }
    sum
}

#[derive(Default)]
pub(crate) struct Resampler {
    /// By speed: `GRADES` of them for twice as fast.
    filters: BTreeMap<u32, Filter>,
}

impl Resampler {
    /// Fills `out` with the source at the places from `start` to `end` (where the sample after the last one would be),
    /// evenly. `read` gives the source from a sample moment on. The places are in sample moments of the source.
    pub fn stretch<E>(
        &mut self,
        [start, end]: [f64; 2],
        out: &mut [Stereo],
        read: impl FnOnce(i64, &mut [Stereo]) -> Result<(), E>,
    ) -> Result<(), E> {
        let step = (end - start) / out.len() as f64;
        let speed = step.abs();
        // Beyond this a number no longer knows its own sample; nothing real is there.
        let real = start.abs() < 1e15 && end.abs() < 1e15;
        if !real || !(1e-6..=MAX_SPEED).contains(&speed) {
            out.fill([0.0; 2]);
            return Ok(());
        }
        // The usual case, a file at the rate of the mix that starts on a sample: the very samples of the file.
        let whole = |x: f64| (x - x.round()).abs() < 1e-3;
        if whole(start) && whole(end) && end.round() - start.round() == out.len() as f64 {
            return read(start.round() as i64, out);
        }
        // The next one up: while the speed goes over from one to another there would else be a filter for every moment.
        let grade = (speed.max(1.0).log2() * GRADES - 1e-6).ceil() as u32;
        let filter = self.filters.entry(grade).or_insert_with(|| Filter::new(2_f64.powf(f64::from(grade) / GRADES)));
        let first = start.min(end).floor() as i64 + 1 - filter.half;
        let last = start.max(end).floor() as i64 + 1 + filter.half;
        let mut source = vec![[0.0; 2]; usize::try_from(last - first).unwrap_or(0)];
        read(first, &mut source)?;
        for (i, to) in out.iter_mut().enumerate() {
            *to = filter.sample(&source, first, start + step * i as f64);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, rate: f64, at: f64) -> f64 {
        (2.0 * PI * hz * at / rate).sin() * 0.5
    }

    /// The loudest difference from what it should be, in dB below full.
    fn fault(hz: f64, from: f64, to: f64, wanted: impl Fn(f64) -> f64) -> f64 {
        let mut out = vec![[0.0; 2]; 4800];
        let start = 1000.3;
        let end = start + out.len() as f64 * from / to;
        let read = |first: i64, buffer: &mut [Stereo]| {
            buffer.iter_mut().zip(first..).for_each(|(b, i)| *b = [tone(hz, from, i as f64) as f32; 2]);
            Ok::<_, ()>(())
        };
        Resampler::default().stretch([start, end], &mut out, read).unwrap();
        let places =
            out.iter().enumerate().map(|(i, s)| (f64::from(s[0]) - wanted(start + i as f64 * from / to)).abs());
        20.0 * places.fold(1e-12, f64::max).log10()
    }

    #[test]
    fn a_tone_stays_the_same_tone_in_another_rate() {
        for (from, to) in [(44_100.0, 48_000.0), (48_000.0, 44_100.0), (96_000.0, 48_000.0), (48_000.0, 48_000.0)] {
            for hz in [50.0, 1000.0, 15_000.0] {
                let off = fault(hz, from, to, |at| tone(hz, from, at));
                assert!(off < -80.0, "{hz} Hz from {from} to {to}: {off} dB");
            }
        }
    }

    #[test]
    fn what_does_not_fit_in_the_new_rate_is_gone_and_not_a_new_tone() {
        let off = fault(30_000.0, 96_000.0, 48_000.0, |_| 0.0);
        assert!(off < -80.0, "{off} dB");
    }

    #[test]
    fn a_file_in_the_same_rate_is_not_touched() {
        let mut out = vec![[0.0; 2]; 100];
        let read = |first: i64, buffer: &mut [Stereo]| {
            buffer.iter_mut().zip(first..).for_each(|(b, i)| *b = [i as f32, 0.0]);
            Ok::<_, ()>(())
        };
        Resampler::default().stretch([500.0, 600.0], &mut out, read).unwrap();
        assert!(out.iter().zip(500..).all(|(o, i)| o[0] == i as f32));
    }
}
