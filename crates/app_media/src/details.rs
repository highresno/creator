//! What a file is, found out before it goes into the project.

use crate::color_profile;
use crate::decode::{self, is_intra, is_intra_profile};
use crate::error::MediaError;
use crate::picture::{Chroma, Coding, Layout};
use crate::sequence::Sequence;
use crate::sound::SoundFacts;
use crate::source::Source;
use crate::still;
use app_media_ffi::ffmpeg;
use app_project::{MediaFacts, MediaKind};
use app_time::Fps;
use ffmpeg::Rational;
use std::path::Path;

/// `facts` go into the project. The rest is for the list, for the details of a file and for choosing how to read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub facts: MediaFacts,
    pub picture: Option<PictureFacts>,
    pub sound: Option<SoundFacts>,
    /// The code name of the colour profile the file says it has, if it says so.
    pub color_profile: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PictureFacts {
    /// The format's own short name: `prores`, `h264`, `hevc`, `png` ...
    pub format: String,
    /// Pixels as stored, before turning and stretching.
    pub stored_size: [u32; 2],
    pub bits: u8,
    /// `None` when it is stored as RGB.
    pub chroma: Option<Chroma>,
    /// How its YUV becomes RGB. A light copy keeps the same numbers, so this holds for it too.
    pub coding: Coding,
    pub alpha: bool,
    /// It has alpha that can not be read (VP8 and VP9 keep it as a film of its own).
    pub lost_alpha: bool,
    /// Every picture stands on its own.
    pub intra: bool,
    /// Two half pictures woven together, from older cameras. Shown as it is.
    pub interlaced: bool,
    /// The number of frames, 1 for a still picture.
    pub frames: i64,
}

/// Reads what the file is. Fast: at most a picture or two is decoded.
pub fn look_into(path: &Path) -> Result<Details, MediaError> {
    if let Some(sequence) = Sequence::of(path) {
        return of_sequence(&sequence);
    }
    if std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == 0) {
        return Err(MediaError::Empty(path.display().to_string()));
    }
    if let Some(head) = still::head(path)? {
        return Ok(of_still(head));
    }
    let mut source = Source::open(path)?;
    let sound = SoundFacts::of(&mut source)?;
    let Some(video) = source.video else {
        let Some(sound) = sound else {
            return Err(MediaError::Unknown(format!("{}: no pictures and no sound", path.display())));
        };
        let seconds = sound.moments as f64 / f64::from(sound.rate);
        let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds, has_sound: true };
        return Ok(Details { facts, picture: None, sound: Some(sound), color_profile: None });
    };

    let long = source.length(video)?.max(0);
    let stream = source.stream(video)?;
    let decoder = decode::open_decoder(&stream)?;
    let fps = rate(stream.avg_frame_rate(), stream.rate());
    let frames = frames_in(long, fps).max(1);

    let stored_size = [decoder.width(), decoder.height()];
    if stored_size.contains(&0) {
        return Err(MediaError::Damaged(format!("{}: a picture without a size", path.display())));
    }
    let mut size = shown_size(stored_size, decoder.aspect_ratio());
    if decode::turns(&stream) % 2 == 1 {
        size.reverse();
    }
    let (chroma, bits, alpha) = match decode::layout(decoder.format()) {
        Some(Layout::Yuv { chroma, bits, alpha }) => (Some(chroma), bits, alpha),
        _ => of_unusual(decoder.format()),
    };
    let tagged = color_profile::of_tags(decoder.color_primaries(), decoder.color_transfer_characteristic());
    let range = decode::range(decoder.format(), decoder.color_range());
    let picture = PictureFacts {
        format: ffmpeg::decoder::find(decoder.id()).map_or_else(String::new, |c| c.name().to_owned()),
        stored_size,
        bits,
        chroma,
        coding: decode::coding(decoder.color_space(), range, [decoder.width(), decoder.height()]),
        alpha,
        lost_alpha: !alpha && stream.metadata().get("alpha_mode") == Some("1"),
        intra: is_intra(decoder.id()) || is_intra_profile(decoder.profile()),
        interlaced: app_media_ffi::is_interlaced(&stream),
        frames,
    };
    let facts = MediaFacts {
        kind: MediaKind::Video,
        size,
        fps: Some(fps),
        seconds: frames as f64 / fps.per_second(),
        has_sound: sound.is_some(),
    };
    let color_profile = color_profile::of_sony(path).or(tagged);
    Ok(Details { facts, picture: Some(picture), sound, color_profile })
}

fn frames_in(micros: i64, fps: Fps) -> i64 {
    (micros as f64 / 1e6 * fps.per_second()).round() as i64
}

/// What a film we have just written holds: its size, its frames at the rate it was written with (what `look_into` takes
/// for the rate is another matter) and its moments of sound.
pub(crate) fn read_back(path: &Path, fps: Fps) -> Result<([u32; 2], i64, i64), MediaError> {
    let mut source = Source::open(path)?;
    let moments = SoundFacts::of(&mut source)?.map_or(0, |s| s.moments);
    let Some(video) = source.video else { return Err(MediaError::Damaged("there is no picture in it".into())) };
    let frames = frames_in(source.length(video)?, fps);
    let decoder = decode::open_decoder(&source.stream(video)?)?;
    Ok(([decoder.width(), decoder.height()], frames, moments))
}

/// Pictures do not say how fast they go. The layer that shows them goes by the rate in the project, so this one only
/// counts until someone knows better ([`Details::at_rate`]).
fn of_sequence(sequence: &Sequence) -> Result<Details, MediaError> {
    let first = sequence.picture(0);
    let Some(head) = still::head(&first)? else {
        return Err(MediaError::Unknown(format!("{}: not a still picture", first.display())));
    };
    let mut details = of_still(head);
    details.facts.kind = MediaKind::Video;
    // Pictures that say nothing are read as pictures, not as films.
    details.color_profile = details.color_profile.or(Some(app_color::usual(true)));
    if let Some(picture) = &mut details.picture {
        picture.frames = sequence.frames();
    }
    Ok(details.at_rate(Fps::FPS_25))
}

impl Details {
    /// The same pictures, so many in a second.
    pub fn at_rate(mut self, fps: Fps) -> Self {
        let frames = self.picture.as_ref().map_or(0, |p| p.frames);
        (self.facts.fps, self.facts.seconds) = (Some(fps), frames as f64 / fps.per_second());
        self
    }
}

fn of_still(head: still::Head) -> Details {
    let picture = PictureFacts {
        format: head.kind.to_owned(),
        stored_size: head.stored_size,
        bits: head.bits,
        chroma: None,
        coding: Coding::default(),
        alpha: head.alpha,
        lost_alpha: false,
        intra: true,
        interlaced: false,
        frames: 1,
    };
    let facts = MediaFacts { kind: MediaKind::Image, size: head.size, fps: None, seconds: 0.0, has_sound: false };
    Details { facts, picture: Some(picture), sound: None, color_profile: head.color_profile }
}

/// Formats that are converted before use.
fn of_unusual(format: ffmpeg::format::Pixel) -> (Option<Chroma>, u8, bool) {
    let Some(kind) = format.descriptor() else { return (None, 8, false) };
    let parts = i32::from(kind.nb_components()).max(1);
    let chroma = match (kind.log2_chroma_w(), kind.log2_chroma_h()) {
        (1, 1) => Some(Chroma::Quarter),
        (1, 0) => Some(Chroma::Half),
        _ => None,
    };
    let bits = if chroma.is_some() { 8 } else { (kind.bits_per_pixel() / parts).clamp(8, 16) };
    (chroma, u8::try_from(bits).unwrap_or(8), parts == 4)
}

/// Oblong pixels are made square by stretching sideways, so no line is lost.
fn shown_size([width, height]: [u32; 2], pixel: Rational) -> [u32; 2] {
    let (num, den) = (pixel.numerator(), pixel.denominator());
    if num <= 0 || den <= 0 || num == den {
        return [width, height];
    }
    [(f64::from(width) * f64::from(num) / f64::from(den)).round() as u32, height]
}

/// The usual rates. A file that says 24.98 or 29.971 because it is short, or skips a frame, means the nearest of them.
const USUAL: [(u32, u32); 13] = [
    (24000, 1001),
    (24, 1),
    (25, 1),
    (30000, 1001),
    (30, 1),
    (48000, 1001),
    (48, 1),
    (50, 1),
    (60000, 1001),
    (60, 1),
    (100, 1),
    (120_000, 1001),
    (120, 1),
];

/// The nearest usual rate, if it is near.
fn usual(rate: Fps) -> Option<Fps> {
    let off = |f: &Fps| (f.per_second() / rate.per_second() - 1.0).abs();
    let usual = USUAL.iter().filter_map(|(n, d)| Fps::new(*n, *d).ok());
    usual.min_by(|a, b| off(a).total_cmp(&off(b))).filter(|f| off(f) < 0.002)
}

fn rate(average: Rational, smallest: Rational) -> Fps {
    let read = |r: Rational| {
        let (num, den) = (u32::try_from(r.numerator()).ok()?, u32::try_from(r.denominator()).ok()?);
        Fps::new(num, den).ok()
    };
    let Some(average) = read(average).or_else(|| read(smallest)) else { return Fps::FPS_25 };
    // A phone or a screen recorder that skips pictures has a strange average. The rate it aims at is the shortest time
    // from one picture to the next.
    let aim = read(smallest).filter(|s| s.per_second() > average.per_second());
    usual(average).or_else(|| usual(aim?)).unwrap_or(average)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_that_is_a_little_off_means_the_usual_one() {
        let read = |num, den| <(u32, u32)>::from(rate(Rational::new(num, den), Rational::new(0, 1)));
        assert_eq!(read(25, 1), (25, 1));
        assert_eq!(read(24000, 1001), (24000, 1001));
        assert_eq!(read(23976, 1000), (24000, 1001));
        assert_eq!(read(2997, 100), (30000, 1001));
        assert_eq!(read(30, 1), (30, 1));
        assert_eq!(read(15, 1), (15, 1));
        assert_eq!(read(241, 10), (241, 10));
        assert_eq!(read(0, 0), (25, 1));
        let skips = rate(Rational::new(49, 2), Rational::new(30, 1));
        assert_eq!(<(u32, u32)>::from(skips), (30, 1));
        let still_screen = rate(Rational::new(2560, 141), Rational::new(60, 1));
        assert_eq!(<(u32, u32)>::from(still_screen), (60, 1));
        let counts_in_moments = rate(Rational::new(2560, 141), Rational::new(1000, 1));
        assert_eq!(<(u32, u32)>::from(counts_in_moments), (2560, 141));
    }

    #[test]
    fn oblong_pixels_are_stretched_sideways() {
        assert_eq!(shown_size([1440, 1080], Rational::new(4, 3)), [1920, 1080]);
        assert_eq!(shown_size([1920, 1080], Rational::new(1, 1)), [1920, 1080]);
        assert_eq!(shown_size([1920, 1080], Rational::new(0, 1)), [1920, 1080]);
    }
}
