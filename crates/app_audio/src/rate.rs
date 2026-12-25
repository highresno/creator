use app_time::{Fps, Frame};
use std::time::Duration;

/// Left and right, 1.0 = full.
pub type Stereo = [f32; 2];

/// Sample moments per second. Positions in sound are whole sample moments counted from frame 0 of the comp, and both
/// ways between them and frames use whole numbers, so sound and picture can not drift apart, however long the comp is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rate(u32);

impl Rate {
    pub const HZ_48000: Self = Self(48_000);

    /// `None` for what no sound card or file has.
    pub fn new(hz: u32) -> Option<Self> {
        (1_000..=768_000).contains(&hz).then_some(Self(hz))
    }

    pub fn hz(self) -> u32 {
        self.0
    }

    pub fn per_second(self) -> f64 {
        f64::from(self.0)
    }

    /// The first sample moment that belongs to a frame. The sound of the frames `a` to `b` is exactly
    /// `first_sample(a)..first_sample(b)`: nothing is lost or doubled between two frames.
    pub fn first_sample(self, frame: Frame, fps: Fps) -> i64 {
        let (num, den) = fps.into();
        let top = i128::from(frame.0) * i128::from(den) * i128::from(self.0);
        // Rounded up: -(-a / b), with a division that rounds down.
        i64::try_from(-(-top).div_euclid(i128::from(num))).unwrap_or(i64::MAX)
    }

    /// The frame that is on screen while this sample moment is heard.
    pub fn frame_at(self, sample: i64, fps: Fps) -> Frame {
        let (num, den) = fps.into();
        let bottom = i128::from(den) * i128::from(self.0);
        Frame(i64::try_from((i128::from(sample) * i128::from(num)).div_euclid(bottom)).unwrap_or(i64::MAX))
    }

    /// How long after this sample the next frame begins.
    pub fn until_next(self, sample: i64, fps: Fps) -> Duration {
        let (num, den) = fps.into();
        // In parts of a sample that one frame is a whole number of.
        let long = i128::from(den) * i128::from(self.0);
        let into = (i128::from(sample) * i128::from(num)).rem_euclid(long);
        let samples = (long - into) as f64 / f64::from(num);
        Duration::from_secs_f64(samples / f64::from(self.0))
    }

    /// The same with its fraction, for values that change between two frames.
    pub fn exact_frame(self, sample: i64, fps: Fps) -> f64 {
        let (num, den) = fps.into();
        sample as f64 * f64::from(num) / (f64::from(den) * f64::from(self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_frame_begins_when_it_is_said_to() {
        for fps in [Fps::FPS_25, Fps::new(24_000, 1001).unwrap()] {
            for sample in (0..50_000).step_by(37) {
                let until = Rate::HZ_48000.until_next(sample, fps).as_secs_f64() * 48_000.0;
                let next = Rate::HZ_48000.first_sample(Rate::HZ_48000.frame_at(sample, fps) + Frame(1), fps);
                assert!(until > 0.0 && ((sample as f64 + until).ceil() as i64 - next).abs() <= 1, "{sample}: {until}");
            }
        }
    }

    #[test]
    fn frames_and_samples_agree_after_ten_hours() {
        for fps in [Fps::FPS_25, Fps::new(24_000, 1001).unwrap(), Fps::new(30_000, 1001).unwrap()] {
            for rate in [Rate::HZ_48000, Rate(44_100), Rate(96_000)] {
                for frame in (0..1_100_000).step_by(1013).chain([-1, -7]).map(Frame) {
                    let first = rate.first_sample(frame, fps);
                    assert_eq!(rate.frame_at(first, fps), frame);
                    assert_eq!(rate.frame_at(first - 1, fps), frame - Frame(1));
                }
            }
        }
    }
}
