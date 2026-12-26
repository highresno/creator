//! Writes films. Used by the export and for the light copies, so both are the same kind of file.

use crate::convert::{RgbaImage, to_yuv};
use crate::details::read_back;
use crate::encoders::{SoundEncoder, encoder_format, picture_encoder, tag};
use crate::error::MediaError;
use crate::film_spec::{FilmSpec, check, fps_parts};
use crate::picture::Coding;
use crate::reader::PictureReader;
use crate::signature::Signature;
use crate::source::url;
use app_media_ffi::{ffmpeg, say_progressive, set_tag};
use app_time::Frame;
use ffmpeg::util::color;
use ffmpeg::{Dictionary, Packet, Rational, encoder, format, frame};
use std::path::{Path, PathBuf};

/// The timecode of the first picture. Some who receive films ask for one.
const FIRST_FRAME: &str = "00:00:00:00";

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
    sound: Option<SoundEncoder>,
    pushed: i64,
    /// What each picture that was pushed looks like.
    sent: Vec<Signature>,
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
        let mut file = format::output_as(&url(part)?, spec.kind.ending()).map_err(failed)?;
        let pictures = picture_encoder(spec)?;
        let sound = spec.sound.map(|s| SoundEncoder::new(s, spec.kind.is_small())).transpose().map_err(failed)?;
        let (num, den) = fps_parts(spec.fps)?;
        let mut stream = file.add_stream_with(&pictures).map_err(failed)?;
        stream.set_time_base(Rational::new(den, num));
        stream.set_avg_frame_rate(Rational::new(num, den));
        stream.set_rate(Rational::new(num, den));
        say_progressive(&mut stream);
        if let Some(tag) = tag(spec.kind) {
            set_tag(&mut stream, tag);
        }
        if let Some(sound) = &sound {
            let mut stream = file.add_stream_with(&sound.encoder).map_err(failed)?;
            stream.set_time_base(Rational::new(1, sound.spec.rate as i32));
        }
        let mut about = Dictionary::new();
        about.set("timecode", FIRST_FRAME);
        file.set_metadata(about);
        let mut options = Dictionary::new();
        if spec.kind.is_small() {
            // What it holds stands first, so it can begin to play before all of it has come.
            options.set("movflags", "+faststart");
        }
        file.write_header_with(options).map_err(failed)?;
        Ok(Self {
            spec: spec.clone(),
            place: path.to_owned(),
            replace,
            part: part.to_owned(),
            file: Some(file),
            pictures,
            sound,
            pushed: 0,
            sent: Vec::new(),
        })
    }

    /// The next picture. It must have the film's size.
    pub fn push(&mut self, image: &RgbaImage) -> Result<(), MediaError> {
        if image.size != self.spec.size {
            let (is, wanted) = (image.size, self.spec.size);
            return Err(MediaError::Impossible(format!("a picture of {is:?} in a film of {wanted:?}")));
        }
        let coding = Coding { matrix: self.spec.color.matrix(), full_range: false };
        let frame = to_yuv(image, encoder_format(&self.spec), coding)?;
        self.sent.push(Signature::of_image(image, coding.matrix));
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
        if self.sound.is_none() {
            return Err(MediaError::Impossible("sound in a film without sound".into()));
        }
        self.write_sound(sound, false)
    }

    fn write_sound(&mut self, sound: &[f32], is_last: bool) -> Result<(), MediaError> {
        let Some(own) = &mut self.sound else { return Ok(()) };
        let base = Rational::new(1, own.spec.rate as i32);
        for piece in own.pieces(sound, is_last) {
            own.encoder.send_frame(&piece).map_err(|e| MediaError::video("writing sound", e))?;
            write_all(self.file.as_mut(), &mut own.encoder, 1, base)?;
        }
        if is_last {
            own.encoder.send_eof().map_err(|e| MediaError::video("the last sound", e))?;
            write_all(self.file.as_mut(), &mut own.encoder, 1, base)?;
        }
        Ok(())
    }

    /// Closes the file, reads it back and puts it in its place. Gives the path: beside the wanted one, with a number,
    /// when a film came there meanwhile that must not go, or another program holds the old one and will not let go. The
    /// work of an hour is not thrown away for that.
    pub fn finish(self) -> Result<PathBuf, MediaError> {
        self.finish_checked(&mut |_| Ok(()))
    }

    /// The same, and every picture that was pushed is compared with the one in the film. `at` hears how many have been,
    /// and can stop it.
    pub fn finish_checked(mut self, at: &mut dyn FnMut(i64) -> Result<(), MediaError>) -> Result<PathBuf, MediaError> {
        self.pictures.send_eof().map_err(|e| MediaError::video("the last pictures", e))?;
        self.write_pictures()?;
        self.write_sound(&[], true)?;
        if let Some(mut file) = self.file.take() {
            file.write_trailer().map_err(|e| MediaError::video("closing the film", e))?;
        }
        let disk = |e| MediaError::disk(&self.part, &e);
        std::fs::OpenOptions::new().write(true).open(&self.part).and_then(|f| f.sync_all()).map_err(disk)?;

        let (size, frames, moments) = read_back(&self.part, self.spec.fps)?;
        let wanted = self.sound.as_ref().map_or(0, |s| s.moments);
        // Sound that is packed is filled up to a whole piece at its end.
        let is_whole =
            if self.spec.kind.is_small() { (0..4096).contains(&(moments - wanted)) } else { moments == wanted };
        if (size, frames) != (self.spec.size, self.pushed) || !is_whole {
            let what = format!("{frames} of {} pictures and {moments} of {wanted} moments", self.pushed);
            return Err(MediaError::Damaged(format!("{what} of sound can be read back")));
        }
        self.compare(at)?;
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

    /// Plays the film through.
    fn compare(&self, at: &mut dyn FnMut(i64) -> Result<(), MediaError>) -> Result<(), MediaError> {
        if self.sent.is_empty() {
            return Ok(());
        }
        let mut film = PictureReader::open_strict(&self.part, self.spec.fps, self.pushed)?;
        for (n, sent) in (0..).zip(&self.sent) {
            at(n)?;
            let is = Signature::of_picture(&*film.picture(Frame(n))?);
            if !is.is_like(sent, self.spec.kind.is_small()) {
                return Err(MediaError::Damaged(format!(
                    "picture {n} is not the one that was sent: {:?}",
                    is.off(sent)
                )));
            }
        }
        Ok(())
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
