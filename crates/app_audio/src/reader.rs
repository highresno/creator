use crate::rate::{Rate, Stereo};
use app_project::MediaItem;
use std::fmt;

/// Gives the sound of files. The one place sound comes in, for playing, waveforms and export.
///
/// It is asked from background threads only, some clips at once, mostly forwards, about 1000 sample moments at a time.
/// Sample moment 0 is the moment of the FIRST PICTURE of the file (or of the sound, in a file without pictures): what
/// a container or a codec puts in front is taken away by the reader, or sound and picture do not fit.
pub trait SoundReader: Send + Sync {
    fn facts(&self, media: &MediaItem) -> Result<SoundFacts, SoundError>;

    /// Fills `out` from sample moment `first`, at the file's own rate, with the channels one after the other for each
    /// moment. Only asked for what `facts` says is there. A file that failed answers so at once the next time too.
    fn read(&self, media: &MediaItem, first: u64, out: &mut [f32]) -> Result<(), SoundError>;
}

/// What the sound in a file is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundFacts {
    pub rate: Rate,
    pub channels: Channels,
    /// How many sample moments there are.
    pub length: u64,
}

/// What the channels are. A count alone does not say: eight can be 7.1 or eight microphones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channels {
    Mono,
    Stereo,
    /// Left, right, centre, bass, left behind, right behind.
    Surround51,
    /// As 5.1, then left side, right side.
    Surround71,
    /// So many that have nothing to do with each other, as film cameras record them. The first two are heard.
    Separate(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundError {
    /// The file is not where it was.
    Missing,
    /// It is there, but its sound can not be read. In the words of who tried.
    Unreadable(String),
    /// No sound card, or it said no.
    NoOutput(String),
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(f, "the file is not there"),
            Self::Unreadable(why) => write!(f, "the sound can not be read: {why}"),
            Self::NoOutput(why) => write!(f, "no sound card: {why}"),
        }
    }
}

impl std::error::Error for SoundError {}

/// -3 dB, how much of a middle or rear channel each side gets (ITU-R BS.775).
const SHARED: f32 = std::f32::consts::FRAC_1_SQRT_2;

impl Channels {
    pub fn count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Separate(count) => usize::from(count.max(1)),
        }
    }

    /// One moment of all channels as left and right. Mono is as loud on both sides as it is in the file.
    fn to_stereo(self, moment: &[f32]) -> Stereo {
        let at = |i: usize| moment.get(i).copied().filter(|s| s.is_finite()).unwrap_or(0.0);
        match self {
            Self::Mono | Self::Separate(0 | 1) => [at(0); 2],
            Self::Stereo | Self::Separate(_) => [at(0), at(1)],
            Self::Surround51 => [0, 1].map(|side| at(side) + SHARED * (at(2) + at(4 + side))),
            Self::Surround71 => [0, 1].map(|side| at(side) + SHARED * (at(2) + at(4 + side) + at(6 + side))),
        }
    }
}

/// A library that reads files may panic on a damaged one. That costs the sound of this file, never the whole player.
fn guarded<T>(ask: impl FnOnce() -> Result<T, SoundError>) -> Result<T, SoundError> {
    let asked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask));
    asked.unwrap_or_else(|_| Err(SoundError::Unreadable("the reader stopped".to_owned())))
}

/// The one way to ask what a file is like.
pub(crate) fn sound_facts(reader: &dyn SoundReader, media: &MediaItem) -> Result<SoundFacts, SoundError> {
    guarded(|| reader.facts(media))
}

/// Reads as stereo. `from` may be anywhere: before the beginning and after the end there is silence.
pub(crate) fn read_stereo(
    reader: &dyn SoundReader,
    media: &MediaItem,
    facts: SoundFacts,
    from: i64,
    out: &mut [Stereo],
) -> Result<(), SoundError> {
    out.fill([0.0; 2]);
    let before = usize::try_from(from.saturating_neg()).unwrap_or(0);
    let first = u64::try_from(from).unwrap_or(0);
    let there = usize::try_from(facts.length.saturating_sub(first)).unwrap_or(usize::MAX);
    let wanted = out.len().saturating_sub(before).min(there);
    if wanted == 0 {
        return Ok(());
    }
    let count = facts.channels.count();
    let mut raw = vec![0.0; wanted * count];
    guarded(|| reader.read(media, first, &mut raw))?;
    for (to, moment) in out.iter_mut().skip(before).zip(raw.chunks_exact(count)) {
        *to = facts.channels.to_stereo(moment);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_become_left_and_right() {
        assert_eq!(Channels::Mono.to_stereo(&[0.5]), [0.5, 0.5]);
        assert_eq!(Channels::Stereo.to_stereo(&[0.5, f32::NAN]), [0.5, 0.0]);
        assert_eq!(Channels::Separate(4).to_stereo(&[0.1, 0.2, 0.9, 0.9]), [0.1, 0.2]);
        let [left, right] = Channels::Surround51.to_stereo(&[0.1, 0.2, 0.0, 9.0, 0.1, 0.0]);
        assert!((left - (0.1 + 0.1 * SHARED)).abs() < 1e-6 && right == 0.2, "the bass channel is left out");
    }
}
