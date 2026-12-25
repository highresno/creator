//! Opening a file and finding the parts we use: one picture stream and its sound.

use crate::MediaError;
use app_media_ffi::{ffmpeg, is_length_guessed};
use ffmpeg::format::context::{Input, StreamIo};
use ffmpeg::format::input_from_stream;
use ffmpeg::format::stream::Disposition;
use ffmpeg::{Packet, Rational, Stream, media};
use std::io::Read;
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

/// Names of films and sound. Of such a file it is known what it should have been.
const ENDINGS: [&str; 20] = [
    "mov", "mp4", "m4v", "mxf", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "wmv", "wav", "mp3", "m4a",
    "aac", "flac", "ogg", "aif",
];

fn is_film_by_name(path: &Path) -> bool {
    let ending = path.extension().unwrap_or_default();
    ENDINGS.iter().any(|e| ending.eq_ignore_ascii_case(e))
}

impl Source {
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        static ONCE: Once = Once::new();
        // What FFmpeg says goes to nobody; what matters comes back as an error.
        ONCE.call_once(|| ffmpeg::log::set_level(ffmpeg::log::Level::Quiet));

        // Opened by us and not by FFmpeg: then Windows lets him rename, move and delete a film the app has open.
        let file = std::fs::File::open(path).map_err(|e| MediaError::disk(path, &e))?;
        let name = path.display().to_string();
        let failed = |e| match MediaError::video(&name, e) {
            // The disk answered above, so what is wrong here is what is in the file.
            MediaError::Damaged(what) | MediaError::Disk(what) if is_film_by_name(path) => MediaError::Damaged(what),
            MediaError::Damaged(what) | MediaError::Disk(what) => MediaError::Unknown(what),
            other => other,
        };
        let input = StreamIo::from_read_seek(file).and_then(|f| input_from_stream(f, None, None)).map_err(failed)?;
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

    /// How long one stream goes on after moment 0, in micro-seconds. Some files (MKV) only say how long all of them
    /// together are, which can be the sound that runs on after the last picture. Then the end is read. Seeks: before
    /// reading.
    pub fn length(&mut self, index: usize) -> Result<i64, MediaError> {
        let stream = self.stream(index)?;
        let base = stream.time_base();
        let begins = |start: i64| if start == NONE { 0 } else { micros(start, base).saturating_sub(self.zero) };
        let is_guessed = is_length_guessed(&self.input);
        if !is_guessed && !matches!(stream.duration(), NONE | 0) {
            return Ok(begins(stream.start_time()).saturating_add(micros(stream.duration(), base)));
        }
        if let Some(end) = stream.metadata().get("DURATION").and_then(clock) {
            return Ok(end.saturating_sub(self.zero));
        }
        let whole = self.input.duration().max(0);
        // Where the end is follows from the length, and a guess can be far off: then all of it is gone through.
        let near = if is_guessed { 0 } else { whole - Moment::SECOND };
        let mut end = self.last_end(index, near)?;
        if end.is_none() {
            end = self.last_end(index, 0)?;
        }
        self.seek(Moment(0))?;
        Ok(end.unwrap_or(whole))
    }

    /// Where the last packet of a stream ends, looking from `from` on.
    fn last_end(&mut self, index: usize, from: i64) -> Result<Option<i64>, MediaError> {
        let base = self.stream(index)?.time_base();
        self.seek(Moment(from.max(0)))?;
        let mut end = None;
        let mut packet = Packet::empty();
        while packet.read(&mut self.input).is_ok() {
            if packet.stream() == index
                && let Some(time) = packet.pts()
            {
                let at = micros(time.saturating_add(packet.duration().max(0)), base).saturating_sub(self.zero);
                end = end.max(Some(at));
            }
        }
        Ok(end)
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

/// `00:01:02.500000000` in micro-seconds.
fn clock(text: &str) -> Option<i64> {
    let seconds = text.split(':').try_fold(0.0, |sum, part| Some(sum * 60.0 + part.trim().parse::<f64>().ok()?))?;
    (seconds > 0.0 && seconds < 1e9).then_some((seconds * 1e6).round() as i64)
}

/// An error when a file does not end where it says it does, as far as the kind of file tells in its first bytes. An MXF has its list
/// of pictures at the end. Without it, places in the film are guessed, and a guess is a wrong frame without a warning.
pub(crate) fn check_whole(path: &Path) -> Result<(), MediaError> {
    let disk = |e| MediaError::disk(path, &e);
    let mut file = std::fs::File::open(path).map_err(disk)?;
    let length = file.metadata().map_err(disk)?.len();
    let mut head = Vec::new();
    file.by_ref().take(64).read_to_end(&mut head).map_err(disk)?;
    // The header partition (SMPTE 377-1): a 16-byte key, the length, 24 bytes of other things, and where the footer is.
    if !head.starts_with(&[6, 0x0e, 0x2b, 0x34, 2, 5, 1, 1, 0x0d, 1, 2, 1, 1, 2]) {
        return Ok(());
    }
    let long = head.get(16).map_or(0, |b| if b & 0x80 == 0 { 1 } else { 1 + usize::from(b & 0x7f) });
    let at = 16 + long + 24;
    let footer = head.get(at..).and_then(|b| b.first_chunk()).map_or(0, |b| u64::from_be_bytes(*b));
    if footer > 0 && footer < length {
        Ok(())
    } else {
        Err(MediaError::Damaged(format!("{}: the end is missing", path.display())))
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
