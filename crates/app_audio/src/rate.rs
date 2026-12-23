use app_time::{Fps, Frame};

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
