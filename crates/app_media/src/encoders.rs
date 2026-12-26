//! What packs the pictures and the sound of a new film. ProRes is made by the processor. The small kinds are made by the
//! part of an NVIDIA card that does nothing else, so the rest of the card is free to draw.

use crate::error::MediaError;
use crate::film_spec::{FilmKind, FilmSound, FilmSpec, Squeeze};
use crate::picture::Chroma;
use app_media_ffi::ffmpeg;
use ffmpeg::codec::threading;
use ffmpeg::format::Pixel;
use ffmpeg::util::color;
use ffmpeg::{ChannelLayout, Dictionary, Rational, codec, encoder, format, frame};
use std::sync::atomic::{AtomicBool, Ordering};

/// So many bits in a second for two channels. More can not be heard.
const SOUND_BITS: usize = 320_000;
/// Pictures between two that stand on their own, in seconds: what a player can jump to.
const GROUP: f64 = 2.0;

static ON_PROCESSOR: AtomicBool = AtomicBool::new(false);

/// For tests on a computer without an NVIDIA card: small films are made as MPEG-4, in the same kind of file.
pub fn make_small_films_without_a_card() {
    ON_PROCESSOR.store(true, Ordering::Relaxed);
}

fn is_without_a_card() -> bool {
    ON_PROCESSOR.load(Ordering::Relaxed)
}

fn name(kind: FilmKind) -> &'static str {
    match kind {
        _ if kind.is_small() && is_without_a_card() => "mpeg4",
        FilmKind::H264 => "h264_nvenc",
        FilmKind::Hevc => "hevc_nvenc",
        FilmKind::Av1 => "av1_nvenc",
        _ => "prores_ks",
    }
}

/// Apple's own name for it. The players of Apple show no film with the other names there are.
pub(crate) fn tag(kind: FilmKind) -> Option<[u8; 4]> {
    (kind == FilmKind::Hevc && !is_without_a_card()).then_some(*b"hvc1")
}

pub(crate) fn picture_encoder(spec: &FilmSpec) -> Result<encoder::video::Encoder, MediaError> {
    let is_small = spec.kind.is_small();
    open_pictures(spec).map_err(|e| match e {
        // The card is another one, its driver is too old, or it has no room for such a film.
        _ if is_small => MediaError::NoEncoder(format!("{}: {e}", spec.kind.code())),
        e => MediaError::video("a new film", e),
    })
}

fn open_pictures(spec: &FilmSpec) -> Result<encoder::video::Encoder, ffmpeg::Error> {
    let codec = encoder::find_by_name(name(spec.kind)).ok_or(ffmpeg::Error::EncoderNotFound)?;
    let mut context = codec::Context::new_with_codec(codec);
    let is_small = spec.kind.is_small();
    if is_small {
        // In such a file what a player must know first stands in its head.
        context.set_flags(codec::Flags::GLOBAL_HEADER);
    } else {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        context.set_threading(threading::Config { kind: threading::Type::Frame, count: cores.min(16) });
    }
    let mut video = context.encoder().video()?;
    let (primaries, curve, space) = spec.color.tags();
    let (num, den) = <(u32, u32)>::from(spec.fps);
    video.set_width(spec.size[0]);
    video.set_height(spec.size[1]);
    video.set_format(encoder_format(spec));
    video.set_time_base(Rational::new(den as i32, num as i32));
    video.set_frame_rate(Some(Rational::new(num as i32, den as i32)));
    video.set_aspect_ratio(Rational::new(1, 1));
    video.set_color_primaries(primaries);
    video.set_color_transfer_characteristic(curve);
    video.set_colorspace(space);
    video.set_color_range(color::Range::MPEG);
    if is_small {
        video.set_gop((spec.fps.per_second() * GROUP).round().max(1.0) as u32);
    }
    let options = match name(spec.kind) {
        "prores_ks" => prores(spec),
        "mpeg4" => {
            video.set_bit_rate(20_000_000);
            video.set_max_b_frames(2);
            Dictionary::new()
        }
        _ => {
            // Without this it takes 2 Mbit, whatever the quality says.
            video.set_bit_rate(if let Squeeze::Bits(bits) = spec.squeeze { bits as usize } else { 0 });
            on_the_card(spec)
        }
    };
    video.open_with(options)
}

fn prores(spec: &FilmSpec) -> Dictionary<'static> {
    let profile = match spec.kind {
        FilmKind::Prores422Proxy => "proxy",
        FilmKind::Prores422Lt => "lt",
        FilmKind::Prores422 => "standard",
        FilmKind::Prores4444 => "4444",
        FilmKind::Prores4444Xq => "4444xq",
        _ => "hq",
    };
    let mut options = Dictionary::new();
    options.set("profile", profile);
    // Some programs only read ProRes at full speed when it says it comes from Apple.
    options.set("vendor", "apl0");
    options.set("alpha_bits", if spec.alpha { "16" } else { "0" });
    options
}

/// The slow and good way: the card is much faster than the pictures come in any case.
fn on_the_card(spec: &FilmSpec) -> Dictionary<'static> {
    let mut options = Dictionary::new();
    let all =
        [("preset", "p6"), ("tune", "hq"), ("rc", "vbr"), ("multipass", "fullres"), ("spatial-aq", "1"), ("bf", "3")];
    all.into_iter().chain([("rc-lookahead", "32")]).for_each(|(key, value)| options.set(key, value));
    match spec.kind {
        FilmKind::H264 => options.set("profile", "high"),
        FilmKind::Hevc => {
            options.set("profile", if spec.is_deep() { "main10" } else { "main" });
            options.set("tier", "high");
        }
        _ => {}
    }
    match spec.squeeze {
        Squeeze::Quality(quality) => options.set("cq", &steps(spec.kind, quality).to_string()),
        // Twice as much for a moment, where a lot happens.
        Squeeze::Bits(bits) => {
            options.set("maxrate", &(bits * 2).to_string());
            options.set("bufsize", &(bits * 4).to_string());
        }
    }
    options
}

/// How coarse the card may count: low is good. Each kind has its own scale, and the same quality looks about the same.
fn steps(kind: FilmKind, quality: u8) -> u8 {
    let [worst, best] = match kind {
        FilmKind::H264 => [39.0, 12.0],
        FilmKind::Hevc => [41.0, 13.0],
        _ => [54.0, 15.0],
    };
    let good = f64::from(quality.min(100)) / 100.0;
    (worst + (best - worst) * good).round() as u8
}

pub(crate) fn encoder_format(spec: &FilmSpec) -> Pixel {
    match (spec.kind.chroma(), spec.alpha) {
        (Chroma::Full, true) => Pixel::YUVA444P10LE,
        (Chroma::Full, false) => Pixel::YUV444P10LE,
        (Chroma::Quarter, _) if spec.is_deep() && !is_without_a_card() => Pixel::P010LE,
        (Chroma::Quarter, _) => Pixel::YUV420P,
        _ => Pixel::YUV422P10LE,
    }
}

/// The sound of a new film. A small film has it packed too, in pieces of a fixed length.
pub(crate) struct SoundEncoder {
    pub encoder: encoder::audio::Encoder,
    pub spec: FilmSound,
    /// How many moments go in at once, when that is fixed.
    piece: Option<usize>,
    /// What does not fill a piece yet.
    waiting: Vec<f32>,
    /// Moments that have gone in.
    pub moments: i64,
}

impl SoundEncoder {
    pub fn new(spec: FilmSound, is_small: bool) -> Result<Self, ffmpeg::Error> {
        let codec = encoder::find_by_name(if is_small { "aac" } else { "pcm_s24le" });
        let mut context = codec::Context::new_with_codec(codec.ok_or(ffmpeg::Error::EncoderNotFound)?);
        if is_small {
            context.set_flags(codec::Flags::GLOBAL_HEADER);
        }
        let mut audio = context.encoder().audio()?;
        audio.set_rate(spec.rate as i32);
        audio.set_channel_layout(layout(spec.channels));
        audio.set_format(sample(is_small));
        audio.set_time_base(Rational::new(1, spec.rate as i32));
        if is_small {
            audio.set_bit_rate(SOUND_BITS / 2 * usize::from(spec.channels));
        }
        let encoder = audio.open()?;
        let piece = is_small.then(|| (encoder.frame_size() as usize).max(1));
        Ok(Self { encoder, spec, piece, waiting: Vec::new(), moments: 0 })
    }

    /// The pieces that are ready to go in. At the end also what does not fill one.
    pub fn pieces(&mut self, sound: &[f32], is_last: bool) -> Vec<frame::Audio> {
        let width = usize::from(self.spec.channels);
        let Some(piece) = self.piece else {
            // Not more than half a second in one piece, so pictures and sound lie close together in the file.
            let long = (self.spec.rate as usize / 2).max(1) * width;
            return sound.chunks(long).filter(|p| p.len() >= width).map(|p| self.stored(p)).collect();
        };
        self.waiting.extend_from_slice(sound);
        let ready = if is_last { self.waiting.len() } else { self.waiting.len() / (piece * width) * piece * width };
        let ready: Vec<f32> = self.waiting.drain(..ready).collect();
        ready.chunks(piece * width).map(|p| self.packed(p)).collect()
    }

    fn frame(&mut self, piece: &[f32]) -> frame::Audio {
        let long = piece.len() / usize::from(self.spec.channels);
        let mut frame = frame::Audio::new(sample(self.piece.is_some()), long, layout(self.spec.channels));
        frame.set_rate(self.spec.rate);
        frame.set_pts(Some(self.moments));
        self.moments += long as i64;
        frame
    }

    fn stored(&mut self, piece: &[f32]) -> frame::Audio {
        let mut frame = self.frame(piece);
        let places = frame.data_mut(0).as_chunks_mut::<4>().0.iter_mut();
        places.zip(piece).for_each(|(to, value)| *to = to_24_bits(*value).to_ne_bytes());
        frame
    }

    /// Each channel by itself.
    fn packed(&mut self, piece: &[f32]) -> frame::Audio {
        let mut frame = self.frame(piece);
        let width = usize::from(self.spec.channels);
        for channel in 0..width {
            let places = frame.data_mut(channel).as_chunks_mut::<4>().0.iter_mut();
            let values = piece.iter().skip(channel).step_by(width);
            // What is no number is silence.
            let value = |v: &f32| if v.is_nan() { 0.0 } else { v.clamp(-1.0, 1.0) };
            places.zip(values).for_each(|(to, v)| *to = value(v).to_ne_bytes());
        }
        frame
    }
}

fn sample(is_small: bool) -> format::Sample {
    use format::sample::Type;
    if is_small { format::Sample::F32(Type::Planar) } else { format::Sample::I32(Type::Packed) }
}

fn layout(channels: u16) -> ChannelLayout {
    ChannelLayout::default(i32::from(channels))
}

/// In the upper 24 of 32 bits. The way back is a division by 2^23, so a value from a 24-bit file comes back as it was.
fn to_24_bits(value: f32) -> i32 {
    const TOP: f64 = 8_388_608.0;
    let steps = (f64::from(value) * TOP).round().clamp(-TOP, TOP - 1.0);
    steps as i32 * 256
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_better_quality_counts_finer_and_stays_on_the_scale() {
        for kind in [FilmKind::H264, FilmKind::Hevc, FilmKind::Av1] {
            let all: Vec<u8> = (0..=100).map(|q| steps(kind, q)).collect();
            assert!(all.is_sorted_by(|a, b| a >= b), "{kind:?}");
            assert!(all.iter().all(|s| (1..=51).contains(s) || kind == FilmKind::Av1 && *s <= 63), "{kind:?}");
        }
    }
}
