//! Opening a file and finding the parts we use: one picture stream and its sound.

use crate::MediaError;
use app_media_ffi::ffmpeg;
use ffmpeg::format::context::Input;
use ffmpeg::format::stream::Disposition;
use ffmpeg::{Rational, Stream, media};
use std::path::Path;
use std::sync::Once;

/// Micro-seconds since the first picture (or, without pictures, the first sound).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Moment(pub i64);

impl Moment {
    pub const SECOND: i64 = 1_000_000;

    pub fn seconds(self) -> f64 {
        self.0 as f64 / Self::SECOND as f64
    }
}

pub(crate) struct Source {
    pub input: Input,
    pub video: Option<usize>,
    /// The streams that together are the sound: one, or two where a camera records each channel by itself.
    pub sound: Vec<usize>,
    /// Where the file's own clock stands at moment 0, in micro-seconds.
    pub zero: i64,
}

impl Source {
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        static ONCE: Once = Once::new();
        // What FFmpeg says goes to nobody; what matters comes back as an error.
        ONCE.call_once(|| ffmpeg::log::set_level(ffmpeg::log::Level::Quiet));

        std::fs::File::open(path).map_err(|e| MediaError::disk(path, &e))?;
        let url = url(path)?;
        let input = ffmpeg::format::input(&url).map_err(|e| match MediaError::video(&url, e) {
            // The disk answered above, so what is wrong here is what is in the file.
            MediaError::Damaged(what) | MediaError::Disk(what) => MediaError::Unknown(what),
            other => other,
        })?;
        let video = input.streams().filter(is_pictures).map(|s| s.index()).next();
        let sound = sound_streams(&input);
        if video.is_none() && sound.is_empty() {
            return Err(MediaError::Unknown(format!("{}: no pictures and no sound", path.display())));
        }
        let first = video.or(sound.first().copied()).and_then(|i| input.stream(i));
        let zero = first.map_or(0, |s| if s.start_time() == NONE { 0 } else { micros(s.start_time(), s.time_base()) });
        Ok(Self { input, video, sound, zero })
    }

    pub fn stream(&self, index: usize) -> Result<Stream<'_>, MediaError> {
        self.input.stream(index).ok_or_else(|| MediaError::Damaged(format!("stream {index} is gone")))
    }

    /// Goes to a place from where `at` can be decoded, or close to it. 0 is always the very start of the file.
    pub fn seek(&mut self, at: Moment) -> Result<(), MediaError> {
        // What is needed for the first picture or sound can lie before it in time (B pictures, an encoder warming up).
        let before = if at.0 <= 0 { Moment::SECOND } else { 0 };
        let target = self.zero.saturating_add(at.0.max(0)) - before;
        let exact = self.input.seek(target, ..target);
        exact.or_else(|_| self.input.seek(target, ..)).map_err(|e| MediaError::video("seek", e))
    }
}

/// The path as FFmpeg wants it. `file:` in front, or a name such as `take:2.mov` would be taken for an address.
pub(crate) fn url(path: &Path) -> Result<String, MediaError> {
    match path.to_str() {
        Some(text) if !text.contains('\0') => Ok(format!("file:{text}")),
        _ => Err(MediaError::Impossible(format!("the name can not be read: {}", path.display()))),
    }
}

/// FFmpeg's "no time given".
pub(crate) const NONE: i64 = i64::MIN;

pub(crate) fn micros(time: i64, base: Rational) -> i64 {
    rescale(time, base, Moment::SECOND)
}

/// A time in units of `base` as a whole number of units of 1/`rate` second, rounded to the nearest.
pub(crate) fn rescale(time: i64, base: Rational, rate: i64) -> i64 {
    let top = i128::from(time) * i128::from(base.numerator()) * i128::from(rate);
    let bottom = i128::from(base.denominator()).max(1);
    i64::try_from((top + bottom / 2).div_euclid(bottom)).unwrap_or(i64::MAX)
}

/// The cover on a song is a video stream too, but not one to look at.
fn is_pictures(stream: &Stream<'_>) -> bool {
    stream.parameters().medium() == media::Type::Video && !stream.disposition().contains(Disposition::ATTACHED_PIC)
}

fn sound_streams(input: &Input) -> Vec<usize> {
    let all: Vec<(usize, u32, u32)> = input
        .streams()
        .filter(|s| s.parameters().medium() == media::Type::Audio)
        .filter_map(|s| {
            let sound = ffmpeg::codec::Context::from_parameters(s.parameters()).ok()?.decoder().audio().ok()?;
            Some((s.index(), u32::from(sound.channels()), sound.rate()))
        })
        .collect();
    match all.as_slice() {
        // Sony and others write a stream for each microphone channel. The first two are left and right.
        [(left, 1, rate), (right, 1, other), ..] if rate == other => vec![*left, *right],
        [(first, ..), ..] => vec![*first],
        [] => Vec::new(),
    }
}
