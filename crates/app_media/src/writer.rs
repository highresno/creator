//! Writes ProRes films. Used by the export and for the light copies, so both are the same kind of file.

use crate::convert::{RgbaImage, to_yuv};
use crate::details::read_back;
use crate::error::MediaError;
use crate::picture::{Chroma, Coding, Matrix};
use crate::source::url;
use app_media_ffi::{ffmpeg, say_progressive};
use app_time::Fps;
use ffmpeg::codec::threading;
use ffmpeg::format::Pixel;
use ffmpeg::util::color;
use ffmpeg::{ChannelLayout, Dictionary, Packet, Rational, encoder, format, frame};
use std::path::{Path, PathBuf};

/// The timecode of the first picture. Some who receive films ask for one.
const FIRST_FRAME: &str = "00:00:00:00";

/// The kinds of ProRes, lightest first. The names are Apple's own and are not shown from here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilmKind {
    Prores422Proxy,
    Prores422Lt,
    Prores422,
    Prores422Hq,
    Prores4444,
    Prores4444Xq,
}

impl FilmKind {
    pub const ALL: [Self; 6] = [
        Self::Prores422Proxy,
        Self::Prores422Lt,
        Self::Prores422,
        Self::Prores422Hq,
        Self::Prores4444,
        Self::Prores4444Xq,
    ];

    /// The code name, for settings and projects. The text is `film_kind.<code>` in `labels.txt`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Prores422Proxy => "prores_422_proxy",
            Self::Prores422Lt => "prores_422_lt",
            Self::Prores422 => "prores_422",
            Self::Prores422Hq => "prores_422_hq",
            Self::Prores4444 => "prores_4444",
            Self::Prores4444Xq => "prores_4444_xq",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }

    /// Only the 4444 kinds have room for alpha, and keep all of the colour.
    pub fn can_have_alpha(self) -> bool {
        matches!(self, Self::Prores4444 | Self::Prores4444Xq)
    }

    fn profile(self) -> &'static str {
        match self {
            Self::Prores422Proxy => "proxy",
            Self::Prores422Lt => "lt",
            Self::Prores422 => "standard",
            Self::Prores422Hq => "hq",
            Self::Prores4444 => "4444",
            Self::Prores4444Xq => "4444xq",
        }
    }

    fn chroma(self) -> Chroma {
        if self.can_have_alpha() { Chroma::Full } else { Chroma::Half }
    }
}

/// What the colours in a new film mean. The code names are those of the colour profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilmColor {
    #[default]
    Rec709,
    DisplayP3,
    Rec2020,
    Rec2100Pq,
    Rec2100Hlg,
}

impl FilmColor {
    /// `None` for a profile a film is not delivered in, such as a camera's log.
    pub fn from_profile(code: &str) -> Option<Self> {
        Some(match code {
            "rec709" => Self::Rec709,
            "display_p3" => Self::DisplayP3,
            "rec2020" => Self::Rec2020,
            "rec2100_pq" => Self::Rec2100Pq,
            "rec2100_hlg" => Self::Rec2100Hlg,
            _ => return None,
        })
    }

    pub fn matrix(self) -> Matrix {
        match self {
            Self::Rec709 | Self::DisplayP3 => Matrix::Rec709,
            _ => Matrix::Rec2020,
        }
    }

    fn tags(self) -> (color::Primaries, color::TransferCharacteristic, color::Space) {
        use color::{Primaries, Space, TransferCharacteristic as Curve};
        match self {
            Self::Rec709 => (Primaries::BT709, Curve::BT709, Space::BT709),
            Self::DisplayP3 => (Primaries::SMPTE432, Curve::BT709, Space::BT709),
            Self::Rec2020 => (Primaries::BT2020, Curve::BT709, Space::BT2020NCL),
            Self::Rec2100Pq => (Primaries::BT2020, Curve::SMPTE2084, Space::BT2020NCL),
            Self::Rec2100Hlg => (Primaries::BT2020, Curve::ARIB_STD_B67, Space::BT2020NCL),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilmSound {
    pub rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilmSpec {
    pub size: [u32; 2],
    pub fps: Fps,
    pub kind: FilmKind,
    /// Only with a kind that can have it. Written straight.
    pub alpha: bool,
    pub color: FilmColor,
    pub sound: Option<FilmSound>,
}

/// A film being written. It grows in a file beside its place, is read back, and is only then put in its place. When it
/// is dropped before `finish`, nothing is left behind and a film that was there before is untouched.
pub struct FilmWriter {
    spec: FilmSpec,
    place: PathBuf,
    replace: bool,
    part: PathBuf,
    /// Empty once the file is closed.
    file: Option<format::context::Output>,
    pictures: encoder::video::Encoder,
    sound: Option<encoder::audio::Encoder>,
    pushed: i64,
    moments: i64,
}

impl FilmWriter {
    /// With `replace` a film that is there already goes when this one is finished. Without, this one gets another name.
    pub fn create(path: &Path, spec: &FilmSpec, replace: bool) -> Result<Self, MediaError> {
        check(spec)?;
        let part = own_part(path)?;
        Self::start(path, &part, spec, replace).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
    }

    fn start(path: &Path, part: &Path, spec: &FilmSpec, replace: bool) -> Result<Self, MediaError> {
        let failed = |e| MediaError::video("a new film", e);
        let mut file = format::output_as(&url(part)?, "mov").map_err(failed)?;
        let pictures = picture_encoder(spec).map_err(failed)?;
        let sound = spec.sound.map(sound_encoder).transpose().map_err(failed)?;
        let (num, den) = fps_parts(spec.fps)?;
        let mut stream = file.add_stream_with(&pictures).map_err(failed)?;
        stream.set_time_base(Rational::new(den, num));
        stream.set_avg_frame_rate(Rational::new(num, den));
        stream.set_rate(Rational::new(num, den));
        say_progressive(&mut stream);
        if let (Some(encoder), Some(sound)) = (&sound, spec.sound) {
            let mut stream = file.add_stream_with(encoder).map_err(failed)?;
            stream.set_time_base(Rational::new(1, sound.rate as i32));
        }
        let mut about = Dictionary::new();
        about.set("timecode", FIRST_FRAME);
        file.set_metadata(about);
        file.write_header().map_err(failed)?;
        Ok(Self {
            spec: spec.clone(),
            place: path.to_owned(),
            replace,
            part: part.to_owned(),
            file: Some(file),
            pictures,
            sound,
            pushed: 0,
            moments: 0,
        })
    }

    /// The next picture. It must have the film's size.
    pub fn push(&mut self, image: &RgbaImage) -> Result<(), MediaError> {
        if image.size != self.spec.size {
            let (is, wanted) = (image.size, self.spec.size);
            return Err(MediaError::Impossible(format!("a picture of {is:?} in a film of {wanted:?}")));
        }
        let coding = Coding { matrix: self.spec.color.matrix(), full_range: false };
        let frame = to_yuv(image, self.spec.kind.chroma(), self.spec.alpha, coding)?;
        self.push_frame(frame)
    }

    /// The next picture, already in the encoder's own packing.
    pub(crate) fn push_frame(&mut self, mut frame: frame::Video) -> Result<(), MediaError> {
        let (primaries, curve, space) = self.spec.color.tags();
        frame.set_color_primaries(primaries);
        frame.set_color_transfer_characteristic(curve);
        frame.set_color_space(space);
        frame.set_color_range(color::Range::MPEG);
        frame.set_pts(Some(self.pushed));
        self.pushed += 1;
        self.pictures.send_frame(&frame).map_err(|e| MediaError::video("writing a picture", e))?;
        self.write_pictures()
    }

    /// The next moments of sound, channels side by side, -1 to 1. Louder is cut off.
    pub fn push_sound(&mut self, sound: &[f32]) -> Result<(), MediaError> {
        let (Some(encoder), Some(spec)) = (&mut self.sound, self.spec.sound) else {
            return Err(MediaError::Impossible("sound in a film without sound".into()));
        };
        let failed = |e| MediaError::video("writing sound", e);
        let width = usize::from(spec.channels);
        // Not more than half a second in one piece, so pictures and sound lie close together in the file.
        for piece in sound.chunks((spec.rate as usize / 2).max(1) * width) {
            let long = piece.len() / width;
            if long == 0 {
                continue;
            }
            let kind = format::Sample::I32(format::sample::Type::Packed);
            let mut frame = frame::Audio::new(kind, long, layout(spec.channels));
            frame.set_rate(spec.rate);
            frame.set_pts(Some(self.moments));
            self.moments += long as i64;
            let places = frame.data_mut(0).as_chunks_mut::<4>().0.iter_mut();
            places.zip(piece).for_each(|(to, value)| *to = to_24_bits(*value).to_ne_bytes());
            encoder.send_frame(&frame).map_err(failed)?;
            write_all(self.file.as_mut(), encoder, 1, Rational::new(1, spec.rate as i32))?;
        }
        Ok(())
    }

    /// Closes the file, reads it back and puts it in its place. Gives the path: beside the wanted one, with a number,
    /// when a film came there meanwhile that must not go, or another program holds the old one and will not let go. The
    /// work of an hour is not thrown away for that.
    pub fn finish(mut self) -> Result<PathBuf, MediaError> {
        self.pictures.send_eof().map_err(|e| MediaError::video("the last pictures", e))?;
        self.write_pictures()?;
        if let (Some(encoder), Some(spec)) = (&mut self.sound, self.spec.sound) {
            encoder.send_eof().map_err(|e| MediaError::video("the last sound", e))?;
            write_all(self.file.as_mut(), encoder, 1, Rational::new(1, spec.rate as i32))?;
        }
        if let Some(mut file) = self.file.take() {
            file.write_trailer().map_err(|e| MediaError::video("closing the film", e))?;
        }
        let disk = |e| MediaError::disk(&self.part, &e);
        std::fs::OpenOptions::new().write(true).open(&self.part).and_then(|f| f.sync_all()).map_err(disk)?;

        let (size, frames, moments) = read_back(&self.part, self.spec.fps)?;
        if (size, frames, moments) != (self.spec.size, self.pushed, self.moments) {
            let what = format!("{frames} of {} pictures and {moments} of {} moments", self.pushed, self.moments);
            return Err(MediaError::Damaged(format!("{what} of sound can be read back")));
        }
        let first = if self.replace || !self.place.exists() {
            std::fs::rename(&self.part, &self.place)
        } else {
            Err(std::io::ErrorKind::AlreadyExists.into())
        };
        match first {
            Ok(()) => Ok(self.place.clone()),
            Err(e) => (2..100)
                .map(|n| numbered(&self.place, n))
                .find(|path| !path.exists() && std::fs::rename(&self.part, path).is_ok())
                .ok_or_else(|| MediaError::disk(&self.place, &e)),
        }
    }

    fn write_pictures(&mut self) -> Result<(), MediaError> {
        let (num, den) = fps_parts(self.spec.fps)?;
        write_all(self.file.as_mut(), &mut self.pictures, 0, Rational::new(den, num))
    }
}

impl Drop for FilmWriter {
    fn drop(&mut self) {
        // Closed first: Windows does not remove an open file. After `finish` there is nothing left to remove.
        self.file = None;
        let _ = std::fs::remove_file(&self.part);
    }
}

/// A new, empty file beside the place, that nobody else writes in: `film.mov.part`, or with a number when one is there.
fn own_part(path: &Path) -> Result<PathBuf, MediaError> {
    let mut n = 1;
    loop {
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(if n == 1 { ".part".to_owned() } else { format!(".{n}.part") });
        let part = path.with_file_name(name);
        match std::fs::File::create_new(&part) {
            Ok(_) => return Ok(part),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            // Says what is wrong with the place in plain words, before FFmpeg says it in numbers.
            Err(e) => return Err(MediaError::disk(&part, &e)),
        }
    }
}

/// `film.mov` becomes `film 2.mov`.
fn numbered(path: &Path, n: u32) -> PathBuf {
    let text = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (name, kind) = (text(path.file_stem()), text(path.extension()));
    path.with_file_name(format!("{name} {n}.{kind}"))
}

fn check(spec: &FilmSpec) -> Result<(), MediaError> {
    let wrong = |what: &str| Err(MediaError::Impossible(what.into()));
    if spec.size.iter().any(|n| !(16..=16_384).contains(n)) {
        return wrong("a film is at least 16 and at most 16384 pixels each way");
    }
    if spec.alpha && !spec.kind.can_have_alpha() {
        return wrong("only ProRes 4444 has room for alpha");
    }
    if spec.sound.is_some_and(|s| !(1..=16).contains(&s.channels) || !(8_000..=192_000).contains(&s.rate)) {
        return wrong("sound has 1 to 16 channels and a rate of 8000 to 192000");
    }
    fps_parts(spec.fps).map(|_| ())
}

fn fps_parts(fps: Fps) -> Result<(i32, i32), MediaError> {
    let (num, den) = fps.into();
    let whole = |n: u32| i32::try_from(n).map_err(|_| MediaError::Impossible("this frame rate".into()));
    Ok((whole(num)?, whole(den)?))
}

fn picture_encoder(spec: &FilmSpec) -> Result<encoder::video::Encoder, ffmpeg::Error> {
    let codec = encoder::find_by_name("prores_ks").ok_or(ffmpeg::Error::EncoderNotFound)?;
    let mut context = ffmpeg::codec::Context::new_with_codec(codec);
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    context.set_threading(threading::Config { kind: threading::Type::Frame, count: cores.min(16) });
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
    let mut options = Dictionary::new();
    options.set("profile", spec.kind.profile());
    // Some programs only read ProRes at full speed when it says it comes from Apple.
    options.set("vendor", "apl0");
    options.set("alpha_bits", if spec.alpha { "16" } else { "0" });
    video.open_with(options)
}

pub(crate) fn encoder_format(spec: &FilmSpec) -> Pixel {
    match (spec.kind.chroma(), spec.alpha) {
        (Chroma::Full, true) => Pixel::YUVA444P10LE,
        (Chroma::Full, false) => Pixel::YUV444P10LE,
        _ => Pixel::YUV422P10LE,
    }
}

fn sound_encoder(sound: FilmSound) -> Result<encoder::audio::Encoder, ffmpeg::Error> {
    let codec = encoder::find_by_name("pcm_s24le").ok_or(ffmpeg::Error::EncoderNotFound)?;
    let mut audio = ffmpeg::codec::Context::new_with_codec(codec).encoder().audio()?;
    audio.set_rate(sound.rate as i32);
    audio.set_channel_layout(layout(sound.channels));
    audio.set_format(format::Sample::I32(format::sample::Type::Packed));
    audio.set_time_base(Rational::new(1, sound.rate as i32));
    audio.open()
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

/// Moves what the encoder has ready into the file.
fn write_all(
    file: Option<&mut format::context::Output>,
    encoder: &mut encoder::Encoder,
    stream: usize,
    base: Rational,
) -> Result<(), MediaError> {
    let Some(file) = file else { return Err(MediaError::Impossible("the film is closed already".into())) };
    let to = file.stream(stream).map_or(base, |s| s.time_base());
    loop {
        let mut packet = Packet::empty();
        match encoder.receive_packet(&mut packet) {
            Ok(()) => {
                packet.set_stream(stream);
                packet.rescale_ts(base, to);
                packet.write_interleaved(file).map_err(|e| MediaError::video("writing", e))?;
            }
            Err(ffmpeg::Error::Eof | ffmpeg::Error::Other { errno: ffmpeg::error::EAGAIN }) => return Ok(()),
            Err(e) => return Err(MediaError::video("writing", e)),
        }
    }
}
