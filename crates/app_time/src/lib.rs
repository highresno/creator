//! Exact time. Positions in a comp are whole frames; frame rates are fractions, so 23.976 never drifts.

mod timecode;

use serde::{Deserialize, Serialize};
use std::ops::{Add, Sub};

pub use timecode::{format_clock, format_timecode, parse_time};

/// A position or a length in the frames of one comp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Frame(pub i64);

impl Add for Frame {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for Frame {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

/// Frames per second as a fraction: 25/1, 24000/1001.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "(u32, u32)", into = "(u32, u32)")]
pub struct Fps {
    num: u32,
    den: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadFps;

impl std::fmt::Display for BadFps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a frame rate must be above 0 and at most 1000")
    }
}

impl std::error::Error for BadFps {}

impl Fps {
    pub const FPS_25: Self = Self { num: 25, den: 1 };

    pub fn new(num: u32, den: u32) -> Result<Self, BadFps> {
        if num == 0 || den == 0 || u64::from(num) > u64::from(den) * 1000 {
            return Err(BadFps);
        }
        Ok(Self { num, den })
    }

    pub fn per_second(self) -> f64 {
        f64::from(self.num) / f64::from(self.den)
    }

    /// `23.976`, `25`: no more decimals than there are.
    pub fn written(self) -> String {
        let text = format!("{:.3}", self.per_second());
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }

    /// The whole number a timecode counts to: 24 for 23.976.
    pub fn timecode_base(self) -> i64 {
        (self.per_second().round() as i64).max(1)
    }

    pub fn seconds(self, frame: Frame) -> f64 {
        frame.0 as f64 * f64::from(self.den) / f64::from(self.num)
    }

    /// The frame that is on screen at this moment.
    pub fn frame_at(self, seconds: f64) -> Frame {
        // A hair of tolerance, so frame -> seconds -> frame always comes back to the same frame.
        Frame((seconds * self.per_second() + 1e-6).floor() as i64)
    }

    /// The frame of `other` that is on screen when `frame` starts here. Whole-number arithmetic, no drift.
    pub fn convert(self, frame: Frame, other: Self) -> Frame {
        let top = i128::from(frame.0) * i128::from(self.den) * i128::from(other.num);
        let bottom = i128::from(self.num) * i128::from(other.den);
        Frame(i64::try_from(top.div_euclid(bottom)).unwrap_or(i64::MAX))
    }

    /// A moment between frames, counted in the frames of `other` instead. What falls on a whole frame is that frame, not
    /// a hair before it: a layer that begins there would else come one picture late.
    pub fn carry(self, frame: f64, other: Self) -> f64 {
        let top = f64::from(self.den) * f64::from(other.num);
        let bottom = f64::from(self.num) * f64::from(other.den);
        if self == other { frame } else { frame * top / bottom }
    }
}

impl TryFrom<(u32, u32)> for Fps {
    type Error = BadFps;
    fn try_from((num, den): (u32, u32)) -> Result<Self, BadFps> {
        Self::new(num, den)
    }
}

impl From<Fps> for (u32, u32) {
    fn from(fps: Fps) -> Self {
        (fps.num, fps.den)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_is_written_with_no_more_decimals_than_it_has() {
        assert_eq!(Fps::new(24000, 1001).unwrap().written(), "23.976");
        assert_eq!(Fps::FPS_25.written(), "25");
    }

    #[test]
    fn a_frame_survives_the_trip_through_seconds() {
        for fps in [Fps::FPS_25, Fps::new(24000, 1001).unwrap(), Fps::new(60000, 1001).unwrap()] {
            for n in (0..2_000_000).step_by(997) {
                assert_eq!(fps.frame_at(fps.seconds(Frame(n))), Frame(n));
            }
        }
    }

    #[test]
    fn converting_does_not_drift_over_an_hour() {
        let film = Fps::new(24000, 1001).unwrap();
        // 86400 frames of 23.976 last 3603.6 s, which is 90090 frames of 25.
        assert_eq!(film.convert(Frame(86_400), Fps::FPS_25), Frame(90_090));
        assert_eq!(film.convert(Frame(-1), Fps::FPS_25), Frame(-2));
    }

    #[test]
    fn a_moment_between_frames_keeps_its_fraction() {
        let film = Fps::new(24000, 1001).unwrap();
        assert!(film.carry(1000.25, film).to_bits() == 1000.25_f64.to_bits());
        assert!((Fps::FPS_25.carry(12.5, Fps::new(50, 1).unwrap()) - 25.0).abs() < 1e-9);
        let rates = [film, Fps::FPS_25, Fps::new(24, 1).unwrap(), Fps::new(60000, 1001).unwrap()];
        for (from, to) in rates.iter().flat_map(|a| rates.iter().map(move |b| (*a, *b))) {
            for n in (0..200_000).step_by(7) {
                assert_eq!(Frame(from.carry(n as f64, to).floor() as i64), from.convert(Frame(n), to));
            }
        }
    }

    #[test]
    fn impossible_rates_are_refused() {
        assert!(Fps::new(0, 1).is_err());
        assert!(Fps::new(25, 0).is_err());
        assert!(Fps::new(5000, 1).is_err());
    }
}
