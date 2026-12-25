//! Sound from a file, exact to the sample, at the file's own rate.

use crate::error::MediaError;
use crate::source::{Moment, Source, check_whole, rescale};
use app_media_ffi::ffmpeg;
use app_media_ffi::keep_streams;
use ffmpeg::codec::Id;
use ffmpeg::format::Sample;
use ffmpeg::format::sample::Type;
use ffmpeg::{Packet, Rational, decoder, frame};
use std::path::Path;

/// One moment of sound is a value for each channel.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundFacts {
    /// The format's short name: `pcm_s24le`, `aac` ...
    pub format: String,
    /// Moments a second.
    pub rate: u32,
    /// What each channel is, in the order they come.
    pub channels: Vec<Channel>,
    /// How many moments there are from the first picture to the last sound.
    pub moments: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Left,
    Right,
    Center,
    /// The bass box.
    Low,
    BackLeft,
    BackRight,
    BackCenter,
    SideLeft,
    SideRight,
    /// A channel with no place given: a microphone track.
    Other,
}

impl SoundFacts {
    pub(crate) fn of(source: &mut Source) -> Result<Option<Self>, MediaError> {
        let Some(first) = source.sound.first().copied() else { return Ok(None) };
        let long = source.length(first)?;
        let stream = source.stream(first)?;
        let decoder = open(&stream)?;
        let rate = decoder.rate();
        if rate == 0 || decoder.channels() == 0 {
            return Err(MediaError::Damaged("sound without a rate or channels".into()));
        }
        let channels = match source.sound.len() {
            2 => vec![Channel::Left, Channel::Right],
            _ => channels(&decoder),
        };
        let moments = rescale(long, Rational::new(1, 1_000_000), i64::from(rate));
        let format = ffmpeg::decoder::find(decoder.id()).map_or_else(String::new, |c| c.name().to_owned());
        Ok(Some(Self { format, rate, channels, moments: moments.max(0) }))
    }
}

/// Reads the sound of one file. One thread at a time.
///
/// Moment 0 is when the first picture is shown (or the first sound, in a file without pictures). Whatever a file keeps
/// before that, and what an encoder put in front to get going, is taken away already.
pub struct SoundReader {
    facts: SoundFacts,
    tracks: Vec<Track>,
    /// What went wrong the first time. It is the answer from then on, without asking the disk again.
    broken: Option<MediaError>,
}

impl SoundReader {
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        let mut source = Source::open(path)?;
        let Some(facts) = SoundFacts::of(&mut source)? else {
            return Err(MediaError::Impossible(format!("{}: there is no sound in it", path.display())));
        };
        // A camera's left and right are streams of their own; each gets its own place in the file.
        let others = source.sound.iter().skip(1).copied().collect::<Vec<_>>();
        let mut tracks = Vec::new();
        for stream in others {
            tracks.push(Track::new(Source::open(path)?, stream, facts.moments)?);
        }
        if let Some(first) = source.sound.first().copied() {
            tracks.insert(0, Track::new(source, first, facts.moments)?);
        }
        Ok(Self { facts, tracks, broken: None })
    }

    /// For export: sound that is damaged, or ends before the file says it does, is an error instead of silence.
    pub fn open_strict(path: &Path) -> Result<Self, MediaError> {
        check_whole(path)?;
        let mut reader = Self::open(path)?;
        reader.tracks.iter_mut().for_each(|t| t.strict = true);
        Ok(reader)
    }

    pub fn facts(&self) -> &SoundFacts {
        &self.facts
    }

    /// Fills `out` with the sound from moment `from` on, all channels of one moment beside each other. Silence where the
    /// file has none: before its start, after its end and in holes.
    pub fn read(&mut self, from: i64, out: &mut [f32]) -> Result<(), MediaError> {
        out.fill(0.0);
        if let Some(e) = &self.broken {
            return Err(e.clone());
        }
        let result = self.fill(from, out);
        if let Err(e) = &result {
            self.broken = Some(e.clone());
            out.fill(0.0);
        }
        result
    }

    fn fill(&mut self, from: i64, out: &mut [f32]) -> Result<(), MediaError> {
        match self.tracks.as_mut_slice() {
            [track] => track.read(from, out),
            tracks => {
                let width = tracks.len();
                let mut one = vec![0.0; out.len() / width];
                for (i, track) in tracks.iter_mut().enumerate() {
                    one.fill(0.0);
                    track.read(from, &mut one)?;
                    let places = out.iter_mut().skip(i).step_by(width);
                    places.zip(&one).for_each(|(to, value)| *to = *value);
                }
                Ok(())
            }
        }
    }
}

/// Packed sound (AAC, MP3, Opus) comes out right only after the blocks before it. Decode from this many moments before.
const WARM_UP: i64 = 12_288;

/// So many moments of the block before stay with each new one.
const KEPT_BEFORE: usize = 1024;

/// One stream of sound.
struct Track {
    source: Source,
    stream: usize,
    base: Rational,
    decoder: decoder::Audio,
    rate: i64,
    width: usize,
    warm_up: i64,
    /// The file's clock counts coarser than one moment (MKV counts milliseconds).
    coarse: bool,
    /// The decoded block with the end of the one before, and the moment that begins at.
    block: Vec<f32>,
    at: i64,
    /// The block that came last, on its way there.
    new: Vec<f32>,
    #[cfg(test)]
    jumps: u32,
    /// The moment after the last decoded block, when we know where we are.
    next: Option<i64>,
    /// Where the very first block begins, and how long blocks are: the grid that a coarse clock is put right by.
    grid: Option<(i64, i64)>,
    ended: bool,
    /// From here on there is nothing: what the file says plus a second, or less once we have been there.
    silent_from: i64,
    /// Where the file says the end is.
    said: i64,
    strict: bool,
}

impl Track {
    fn new(mut source: Source, stream: usize, moments: i64) -> Result<Self, MediaError> {
        keep_streams(&mut source.input, &[stream]);
        let found = source.stream(stream)?;
        let base = found.time_base();
        let decoder = open(&found)?;
        let rate = i64::from(decoder.rate()).max(1);
        Ok(Self {
            source,
            stream,
            base,
            rate,
            width: usize::from(decoder.channels()).max(1),
            warm_up: if is_plain(decoder.id()) { 0 } else { WARM_UP },
            coarse: i64::from(base.denominator()) < rate * i64::from(base.numerator()),
            decoder,
            block: Vec::new(),
            new: Vec::new(),
            #[cfg(test)]
            jumps: 0,
            at: 0,
            next: None,
            grid: None,
            ended: false,
            silent_from: moments.saturating_add(rate),
            said: moments,
            strict: false,
        })
    }

    fn read(&mut self, from: i64, out: &mut [f32]) -> Result<(), MediaError> {
        let end = from.saturating_add((out.len() / self.width) as i64);
        if from >= self.silent_from || end <= 0 {
            return Ok(());
        }
        let from_here = self.at..=self.block_end().saturating_add(self.rate / 2);
        if self.block.is_empty() || !from_here.contains(&from.max(0)) {
            self.jump(from.max(0))?;
        }
        loop {
            self.copy(from, out);
            if self.block_end() >= end {
                return Ok(());
            }
            if !self.decode()? {
                // The encoder's last block can be cut a little short. More than a tenth of a second is missing.
                if self.strict && self.block_end() < self.said - self.rate / 10 {
                    return Err(MediaError::Damaged("the sound ends before the file does".into()));
                }
                self.silent_from = self.block_end();
                return Ok(());
            }
        }
    }

    fn block_end(&self) -> i64 {
        self.at + (self.block.len() / self.width) as i64
    }

    /// Puts what the block has of `out` in its place.
    fn copy(&self, from: i64, out: &mut [f32]) {
        let skip = usize::try_from(from - self.at).unwrap_or(0) * self.width;
        let place = usize::try_from(self.at - from).unwrap_or(0) * self.width;
        if let (Some(values), Some(out)) = (self.block.get(skip..), out.get_mut(place..)) {
            out.iter_mut().zip(values).for_each(|(to, value)| *to = *value);
        }
    }

    /// Puts us at or before `to`.
    fn jump(&mut self, to: i64) -> Result<(), MediaError> {
        if self.coarse && self.grid.is_none() {
            // Learn the grid at the start of the file first.
            self.restart(0)?;
            while self.grid.is_none() && self.decode()? {}
        }
        let mut back = self.warm_up;
        loop {
            let start = (to - back).max(0);
            self.restart(start)?;
            if self.decode()? && self.at <= to || start == 0 {
                return Ok(());
            }
            back = (back * 4).max(self.rate / 2);
        }
    }

    fn restart(&mut self, at: i64) -> Result<(), MediaError> {
        #[cfg(test)]
        {
            self.jumps += 1;
        }
        self.source.seek(Moment(rescale(at, Rational::new(1, self.rate as i32), Moment::SECOND)))?;
        self.decoder.flush();
        self.block.clear();
        (self.at, self.next, self.ended) = (at, None, false);
        Ok(())
    }

    /// Reads the next block. `false` at the end.
    fn decode(&mut self) -> Result<bool, MediaError> {
        loop {
            let mut frame = frame::Audio::empty();
            match self.decoder.receive_frame(&mut frame) {
                Ok(()) => {
                    let long = frame.samples() as i64;
                    let (at, end) = (self.begin(&frame, long), self.block_end());
                    values(&frame, self.width, &mut self.new)?;
                    if at == end {
                        // One who changes the rate asks for a little of the block before with each new one.
                        let gone = self.block.len().saturating_sub(KEPT_BEFORE * self.width);
                        self.block.drain(..gone);
                    } else {
                        self.block.clear();
                    }
                    self.at = at - (self.block.len() / self.width) as i64;
                    self.next = Some(at + long);
                    self.block.append(&mut self.new);
                    return Ok(true);
                }
                Err(ffmpeg::Error::Eof) => return Ok(false),
                Err(ffmpeg::Error::Other { errno: ffmpeg::error::EAGAIN }) if self.ended => return Ok(false),
                Err(ffmpeg::Error::Other { errno: ffmpeg::error::EAGAIN }) => self.feed()?,
                Err(ffmpeg::Error::InvalidData) if !self.strict => {}
                Err(e) => return Err(MediaError::video("sound", e)),
            }
        }
    }

    /// The moment a block begins at.
    fn begin(&mut self, frame: &frame::Audio, long: i64) -> i64 {
        let Some(time) = frame.timestamp().or(frame.pts()) else { return self.next.unwrap_or(0) };
        let zero = i128::from(self.source.zero) * i128::from(self.rate) / i128::from(Moment::SECOND);
        let said = rescale(time, self.base, self.rate) - i64::try_from(zero).unwrap_or(0);
        // Blocks follow each other; the clock only counts when it is off by more than its own rounding.
        let slack = if self.coarse { self.rate / 200 } else { 2 };
        if let Some(next) = self.next
            && (said - next).abs() <= slack
        {
            return next;
        }
        if !self.coarse {
            return said;
        }
        // The first block can be cut short; from the second on they are all as long.
        if let (None, Some(next)) = (self.grid, self.next) {
            self.grid = Some((next, long.max(1)));
        }
        let Some((first, step)) = self.grid else { return said };
        let on_grid = first + ((said - first) as f64 / step as f64).round() as i64 * step;
        if (on_grid - said).abs() <= slack { on_grid } else { said }
    }

    fn feed(&mut self) -> Result<(), MediaError> {
        loop {
            let mut packet = Packet::empty();
            match packet.read(&mut self.source.input) {
                Ok(()) if packet.stream() != self.stream => {}
                Ok(()) => {
                    return match self.decoder.send_packet(&packet) {
                        // One bad packet is a short silence, not the end of the sound.
                        Ok(()) => Ok(()),
                        Err(ffmpeg::Error::InvalidData) if !self.strict => Ok(()),
                        Err(e) => Err(MediaError::video("sound", e)),
                    };
                }
                Err(ffmpeg::Error::Eof) => {
                    self.ended = true;
                    return self.decoder.send_eof().map_err(|e| MediaError::video("end of sound", e));
                }
                Err(e) => return Err(MediaError::video("reading sound", e)),
            }
        }
    }
}

fn open(stream: &ffmpeg::Stream<'_>) -> Result<decoder::Audio, MediaError> {
    let context = ffmpeg::codec::Context::from_parameters(stream.parameters())
        .map_err(|e| MediaError::video("sound format", e))?;
    let mut decoder = context.decoder();
    decoder.set_packet_time_base(stream.time_base());
    decoder.audio().map_err(|e| MediaError::video("sound format", e))
}

/// Samples that are stored as they are, so any of them can be read alone.
fn is_plain(id: Id) -> bool {
    matches!(
        id,
        Id::PCM_S16LE
            | Id::PCM_S16BE
            | Id::PCM_S24LE
            | Id::PCM_S24BE
            | Id::PCM_S32LE
            | Id::PCM_S32BE
            | Id::PCM_F32LE
            | Id::PCM_F32BE
            | Id::PCM_F64LE
            | Id::PCM_U8
            | Id::PCM_S8
            | Id::PCM_BLURAY
            | Id::FLAC
            | Id::ALAC
    )
}

/// The samples of a block as floats between -1 and 1, channels side by side.
fn values(frame: &frame::Audio, width: usize, out: &mut Vec<f32>) -> Result<(), MediaError> {
    if frame.planes() == 0 || usize::from(frame.channels()) != width {
        return Err(MediaError::Damaged("the sound changes its channels on the way".into()));
    }
    const TOP_16: f32 = 32_768.0;
    const TOP_32: f64 = 2_147_483_648.0;
    match frame.format() {
        Sample::U8(kind) => gather::<u8>(frame, kind, out, |v| (f32::from(v) - 128.0) / 128.0),
        Sample::I16(kind) => gather::<i16>(frame, kind, out, |v| f32::from(v) / TOP_16),
        Sample::I32(kind) => gather::<i32>(frame, kind, out, |v| (f64::from(v) / TOP_32) as f32),
        Sample::F32(kind) => gather::<f32>(frame, kind, out, |v| v),
        Sample::F64(kind) => gather::<f64>(frame, kind, out, |v| v as f32),
        _ => return Err(MediaError::Unknown("this way of storing sound".into())),
    }
    Ok(())
}

fn gather<T: frame::audio::Sample + Copy>(frame: &frame::Audio, kind: Type, out: &mut Vec<f32>, to: impl Fn(T) -> f32) {
    out.clear();
    match kind {
        Type::Packed => {
            out.extend(frame.plane::<T>(0).iter().map(|v| to(*v)));
        }
        Type::Planar => {
            let width = frame.planes();
            out.resize(frame.samples() * width, 0.0);
            for channel in 0..width {
                let places = out.iter_mut().skip(channel).step_by(width);
                places.zip(frame.plane::<T>(channel)).for_each(|(place, v)| *place = to(*v));
            }
        }
    }
}

fn channels(decoder: &decoder::Audio) -> Vec<Channel> {
    // The bits of FFmpeg's channel mask, in the order the channels come.
    const PLACES: [(u32, Channel); 11] = [
        (0, Channel::Left),
        (1, Channel::Right),
        (2, Channel::Center),
        (3, Channel::Low),
        (4, Channel::BackLeft),
        (5, Channel::BackRight),
        (8, Channel::BackCenter),
        (9, Channel::SideLeft),
        (10, Channel::SideRight),
        (29, Channel::Left),
        (30, Channel::Right),
    ];
    let count = usize::from(decoder.channels());
    let mask = decoder.channel_layout().bits();
    let known: Vec<Channel> = PLACES.iter().filter(|(bit, _)| mask >> bit & 1 == 1).map(|(_, c)| *c).collect();
    match (known.len() == count, count) {
        (true, _) => known,
        (false, 1) => vec![Channel::Center],
        (false, 2) => vec![Channel::Left, Channel::Right],
        _ => vec![Channel::Other; count],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_again_for_a_little_of_what_came_before_does_not_go_back_in_the_file() {
        for name in ["hevc_groups.mp4", "no_length.mp3", "voice.ogg"] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name);
            let mut reader = SoundReader::open(&path).unwrap();
            let (width, blocks) = (reader.facts.channels.len(), 60);
            let mut whole = vec![0.0; blocks * 512 * width];
            SoundReader::open(&path).unwrap().read(0, &mut whole).unwrap();
            // As one who changes the rate asks: each block with the end of the one before.
            for from in (512..blocks * 512).step_by(512) {
                let mut part = vec![0.0; 512 * width];
                reader.read(from as i64 - 64, &mut part).unwrap();
                let there = (from - 64) * width;
                assert_eq!(part, whole[there..(there + part.len()).min(whole.len())], "{name} at {from}");
            }
            assert!(reader.tracks[0].jumps <= 2, "{name}: {} jumps", reader.tracks[0].jumps);
        }
    }
}
