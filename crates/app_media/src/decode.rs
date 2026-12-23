//! The decoder behind one small interface. A decoder on the graphics card becomes a second `PictureStream`; finding the
//! exact frame, the cache and all the rest stay as they are.

use crate::error::MediaError;
use crate::picture::{Chroma, Coding, Layout, Matrix, OwnPlane, Picture};
use crate::source::{Moment, Source, micros};
use app_media_ffi::ffmpeg;
use app_media_ffi::{Scaler, keep_streams};
use ffmpeg::codec::{Id, Profile, threading};
use ffmpeg::format::Pixel;
use ffmpeg::software::scaling;
use ffmpeg::util::color;
use ffmpeg::{Packet, Rational, decoder, frame};
use std::path::Path;

/// A picture and when it is to be shown.
pub struct Shown {
    pub at: Moment,
    pub picture: Picture,
}

/// Pictures in the order they are shown.
pub trait PictureStream: Send {
    /// The next picture. `None` after the last one.
    fn next(&mut self) -> Result<Option<Shown>, MediaError>;

    /// Goes to a place before `at`, as close as the file allows. The file may be wrong about where that is, so the
    /// first picture after a jump can also be a later one; the reader above sees that and asks for an earlier place.
    fn jump(&mut self, at: Moment) -> Result<(), MediaError>;

    /// Every picture stands on its own (ProRes, All-Intra), so a jump costs one picture.
    fn is_intra(&self) -> bool;
}

/// Decoding on the processor. Reads everything we support, 10-bit 4:2:2 included.
pub(crate) struct ProcessorDecoder {
    source: Source,
    stream: usize,
    base: Rational,
    decoder: decoder::Video,
    convert: Option<Scaler>,
    turns: u8,
    intra: bool,
    ended: bool,
}

impl ProcessorDecoder {
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        let mut source = Source::open(path)?;
        let Some(stream) = source.video else {
            return Err(MediaError::Impossible(format!("{}: there is no picture in it", path.display())));
        };
        keep_streams(&mut source.input, &[stream]);
        let found = source.stream(stream)?;
        let base = found.time_base();
        let turns = turns(&found);
        let decoder = open_decoder(&found)?;
        let intra = is_intra(decoder.id()) || is_intra_profile(decoder.profile());
        Ok(Self { source, stream, base, decoder, convert: None, turns, intra, ended: false })
    }

    /// Gives the decoder one more packet. At the end of the file: tells it to hand out what it still holds.
    fn feed(&mut self) -> Result<(), MediaError> {
        loop {
            let mut packet = Packet::empty();
            match packet.read(&mut self.source.input) {
                Ok(()) if packet.stream() != self.stream => {}
                Ok(()) => return self.decoder.send_packet(&packet).map_err(|e| MediaError::video("picture", e)),
                Err(ffmpeg::Error::Eof) => {
                    self.ended = true;
                    return self.decoder.send_eof().map_err(|e| MediaError::video("end of file", e));
                }
                Err(e) => return Err(MediaError::video("reading", e)),
            }
        }
    }
}

impl PictureStream for ProcessorDecoder {
    fn next(&mut self) -> Result<Option<Shown>, MediaError> {
        loop {
            let mut frame = frame::Video::empty();
            match self.decoder.receive_frame(&mut frame) {
                Ok(()) => {
                    let time = frame.timestamp().or(frame.pts()).unwrap_or_default();
                    let at = Moment(micros(time, self.base).saturating_sub(self.source.zero));
                    let picture = turned(to_picture(frame, &mut self.convert)?, self.turns, &mut self.convert)?;
                    return Ok(Some(Shown { at, picture }));
                }
                Err(ffmpeg::Error::Eof) => return Ok(None),
                Err(ffmpeg::Error::Other { errno: ffmpeg::error::EAGAIN }) if self.ended => return Ok(None),
                Err(ffmpeg::Error::Other { errno: ffmpeg::error::EAGAIN }) => self.feed()?,
                Err(e) => return Err(MediaError::video("picture", e)),
            }
        }
    }

    fn jump(&mut self, at: Moment) -> Result<(), MediaError> {
        self.source.seek(at)?;
        self.decoder.flush();
        self.ended = false;
        Ok(())
    }

    fn is_intra(&self) -> bool {
        self.intra
    }
}

pub(crate) fn open_decoder(stream: &ffmpeg::Stream<'_>) -> Result<decoder::Video, MediaError> {
    let mut context = ffmpeg::codec::Context::from_parameters(stream.parameters())
        .map_err(|e| MediaError::video("picture format", e))?;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    // Slices make one picture come faster, and pictures that stand alone are cut in many. The others are decoded several
    // at a time; more than 16 costs memory and gains nothing.
    let kind = if is_intra(context.id()) { threading::Type::Slice } else { threading::Type::Frame };
    context.set_threading(threading::Config { kind, count: cores.min(16) });
    let mut decoder = context.decoder();
    decoder.set_packet_time_base(stream.time_base());
    decoder.video().map_err(|e| MediaError::video("picture format", e))
}

pub(crate) fn is_intra(id: Id) -> bool {
    matches!(id, Id::PRORES | Id::DNXHD | Id::CFHD | Id::MJPEG | Id::V210 | Id::RAWVIDEO)
}

/// XAVC-I and its relatives: made of H.264 or HEVC, but every picture stands alone.
pub(crate) fn is_intra_profile(profile: Profile) -> bool {
    use ffmpeg::codec::profile::H264;
    matches!(profile, Profile::H264(H264::High10Intra | H264::High422Intra | H264::High444Intra | H264::CAVLC444))
}

/// Quarter turns clockwise that a phone asks for.
pub(crate) fn turns(stream: &ffmpeg::Stream<'_>) -> u8 {
    let matrix = stream.side_data().find(|d| d.kind() == ffmpeg::packet::side_data::Type::DisplayMatrix);
    let numbers: Vec<i32> = matrix
        .map(|d| d.data().as_chunks::<4>().0.iter().map(|b| i32::from_ne_bytes(*b)).collect())
        .unwrap_or_default();
    // [a b _ c d _ ...]: where the picture's right and down go.
    match numbers.as_slice() {
        [0, b, _, c, 0, ..] if *b > 0 && *c < 0 => 1,
        [a, 0, _, 0, d, ..] if *a < 0 && *d < 0 => 2,
        [0, b, _, c, 0, ..] if *b < 0 && *c > 0 => 3,
        _ => 0,
    }
}

/// The YUV formats that go straight through: chroma, bits, alpha.
#[rustfmt::skip]
const STRAIGHT: [(Pixel, Chroma, u8, bool); 17] = [
    (Pixel::YUV420P, Chroma::Quarter, 8, false), (Pixel::YUVJ420P, Chroma::Quarter, 8, false),
    (Pixel::YUV422P, Chroma::Half, 8, false), (Pixel::YUVJ422P, Chroma::Half, 8, false),
    (Pixel::YUV444P, Chroma::Full, 8, false), (Pixel::YUVJ444P, Chroma::Full, 8, false),
    (Pixel::YUV420P10LE, Chroma::Quarter, 10, false), (Pixel::YUV420P12LE, Chroma::Quarter, 12, false),
    (Pixel::YUV422P10LE, Chroma::Half, 10, false), (Pixel::YUV422P12LE, Chroma::Half, 12, false),
    (Pixel::YUV444P10LE, Chroma::Full, 10, false), (Pixel::YUV444P12LE, Chroma::Full, 12, false),
    (Pixel::YUVA420P, Chroma::Quarter, 8, true),
    (Pixel::YUVA422P10LE, Chroma::Half, 10, true), (Pixel::YUVA422P12LE, Chroma::Half, 12, true),
    (Pixel::YUVA444P10LE, Chroma::Full, 10, true), (Pixel::YUVA444P12LE, Chroma::Full, 12, true),
];

/// `None`: has to be converted first.
pub(crate) fn layout(format: Pixel) -> Option<Layout> {
    match format {
        Pixel::RGBA64LE => Some(Layout::Rgba16),
        Pixel::RGBA => Some(Layout::Rgba8),
        _ => {
            let found = STRAIGHT.iter().find(|(f, ..)| *f == format);
            found.map(|(_, chroma, bits, alpha)| Layout::Yuv { chroma: *chroma, bits: *bits, alpha: *alpha })
        }
    }
}

pub(crate) fn coding(space: color::Space, range: color::Range, height: u32) -> Coding {
    let matrix = match space {
        color::Space::BT709 => Matrix::Rec709,
        color::Space::BT2020NCL | color::Space::BT2020CL => Matrix::Rec2020,
        color::Space::SMPTE170M | color::Space::BT470BG | color::Space::FCC => Matrix::Rec601,
        // Not said: small pictures come from the time of tube television.
        _ if height < 720 => Matrix::Rec601,
        _ => Matrix::Rec709,
    };
    Coding { matrix, full_range: range == color::Range::JPEG }
}

fn to_picture(frame: frame::Video, convert: &mut Option<Scaler>) -> Result<Picture, MediaError> {
    let old = matches!(frame.format(), Pixel::YUVJ420P | Pixel::YUVJ422P | Pixel::YUVJ444P);
    let range = if old { color::Range::JPEG } else { frame.color_range() };
    let coding = coding(frame.color_space(), range, frame.height());
    let (frame, layout) = match layout(frame.format()) {
        Some(layout) => (frame, layout),
        None => {
            // Unusual packings lose nothing on the way: brightness and colour side by side stay so, all else is RGB.
            let to = match frame.format() {
                Pixel::UYVY422 | Pixel::YUYV422 | Pixel::YVYU422 => Pixel::YUV422P,
                Pixel::NV12 => Pixel::YUV420P,
                _ => Pixel::RGBA64LE,
            };
            let size = [frame.width(), frame.height()];
            let converted = scaled(&frame, to, size, convert)?;
            (converted, layout(to).unwrap_or(Layout::Rgba16))
        }
    };
    Picture::decoded(frame, layout, coding)
        .ok_or_else(|| MediaError::Damaged("a picture stored in a strange way".into()))
}

/// The picture in another packing or size. The numbers keep their coding (matrix and range).
pub(crate) fn scaled(
    frame: &frame::Video,
    to: Pixel,
    size: [u32; 2],
    context: &mut Option<Scaler>,
) -> Result<frame::Video, MediaError> {
    let from = (frame.format(), frame.width(), frame.height());
    let fits = |c: &scaling::Context| {
        (c.input().format, c.input().width, c.input().height) == from
            && (c.output().format, c.output().width, c.output().height) == (to, size[0], size[1])
    };
    if !context.as_ref().is_some_and(|c| fits(&c.0)) {
        let flags = scaling::Flags::AREA | scaling::Flags::ACCURATE_RND | scaling::Flags::FULL_CHR_H_INT;
        let new = scaling::Context::get(from.0, from.1, from.2, to, size[0], size[1], flags);
        *context = Some(Scaler(new.map_err(|e| MediaError::video("converting", e))?));
    }
    let mut out = frame::Video::empty();
    match context.as_mut().map(|c| c.0.run(frame, &mut out)) {
        Some(Ok(())) => Ok(out),
        Some(Err(e)) => Err(MediaError::video("converting", e)),
        None => Err(MediaError::Damaged("converting".into())),
    }
}

/// Turned upright, so nobody after this has to know how the phone was held.
fn turned(picture: Picture, turns: u8, convert: &mut Option<Scaler>) -> Result<Picture, MediaError> {
    if turns == 0 {
        return Ok(picture);
    }
    // Half the colour sideways would become half the colour downwards, which nobody reads. Keep all of it instead.
    let picture = match (picture.layout(), picture.frame()) {
        (Layout::Yuv { chroma: Chroma::Half, bits, .. }, Some(frame)) if turns != 2 => {
            let to = if bits > 8 { Pixel::YUV444P10LE } else { Pixel::YUV444P };
            let wide = scaled(frame, to, picture.size(), convert)?;
            let layout = layout(to).unwrap_or(picture.layout());
            Picture::decoded(wide, layout, picture.coding()).ok_or_else(|| MediaError::Damaged("turning".into()))?
        }
        _ => picture,
    };
    let each = picture.bytes_each();
    let planes = (0..picture.planes()).filter_map(|i| picture.plane(i)).map(|from| {
        let [w, h] = from.size.map(|n| n as usize);
        let [new_w, new_h] = if turns == 2 { [w, h] } else { [h, w] };
        let mut bytes = Vec::with_capacity(new_w * new_h * each);
        for y in 0..new_h {
            for x in 0..new_w {
                let [old_x, old_y] = match turns {
                    1 => [y, h - 1 - x],
                    2 => [w - 1 - x, h - 1 - y],
                    _ => [w - 1 - y, x],
                };
                let at = old_y * from.stride + old_x * each;
                bytes.extend_from_slice(from.bytes.get(at..at + each).unwrap_or(&[0; 16][..each]));
            }
        }
        OwnPlane { bytes, stride: new_w * each }
    });
    let planes = planes.collect();
    let [w, h] = picture.size();
    let size = if turns == 2 { [w, h] } else { [h, w] };
    Ok(Picture::own(size, picture.layout(), picture.coding(), planes))
}
