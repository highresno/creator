use crate::rate::{Rate, Stereo};
use app_media::{Channel, MediaError, SoundFacts};
use app_project::MediaItem;
use std::sync::Arc;

/// Gives the sound of files. The one place sound comes in, for playing, waveforms and export. In the app this is
/// [`crate::FileSounds`]; tests have files that are not there.
///
/// It is asked from background threads only, by several at once, mostly forwards, about 1000 sample moments at a time.
/// Sample moment 0 is the first picture of the file, as in `app_media::SoundReader`.
pub trait SoundSource: Send + Sync {
    fn facts(&self, media: &MediaItem) -> Result<Arc<SoundFacts>, MediaError>;

    /// Fills `out` from sample moment `first`, at the file's own rate, with the channels one after the other for each
    /// moment. Only asked for what `facts` says is there. A file that failed answers so at once the next time too.
    fn read(&self, media: &MediaItem, first: i64, out: &mut [f32]) -> Result<(), MediaError>;

    /// The file changed or is back: look at it again the next time.
    fn forget(&self, media: &MediaItem);
}

/// -3 dB, how much of a middle or rear channel each side gets (ITU-R BS.775).
const SHARED: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// How much of each channel goes to the left and to the right.
fn to_stereo(channels: &[Channel]) -> Vec<Stereo> {
    if let [only] = channels
        && *only != Channel::Low
    {
        return vec![[1.0; 2]]; // mono is as loud on both sides as it is in the file
    }
    let places = channels.iter().enumerate().map(|(i, channel)| match channel {
        Channel::Left => [1.0, 0.0],
        Channel::Right => [0.0, 1.0],
        Channel::Center => [SHARED; 2],
        Channel::BackLeft | Channel::SideLeft => [SHARED, 0.0],
        Channel::BackRight | Channel::SideRight => [0.0, SHARED],
        Channel::BackCenter => [0.5; 2],
        // The microphones of a camera have nothing to do with each other: the first two are heard.
        Channel::Other if i < 2 => [[1.0, 0.0], [0.0, 1.0]].get(i).copied().unwrap_or_default(),
        Channel::Low | Channel::Other => [0.0; 2],
    });
    places.collect()
}

/// A library that reads files may panic on a damaged one. That costs the sound of this file, never the whole player.
fn guarded<T>(ask: impl FnOnce() -> Result<T, MediaError>) -> Result<T, MediaError> {
    let asked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask));
    asked.unwrap_or_else(|_| Err(MediaError::Damaged("the reader stopped".to_owned())))
}

/// The one way to ask what a file is like, and how fast it is.
pub(crate) fn sound_facts(source: &dyn SoundSource, media: &MediaItem) -> Result<(Arc<SoundFacts>, Rate), MediaError> {
    let facts = guarded(|| source.facts(media))?;
    let rate = Rate::new(facts.rate).filter(|_| !facts.channels.is_empty());
    let rate = rate.ok_or_else(|| MediaError::Damaged("sound with an impossible rate or no channels".to_owned()))?;
    Ok((facts, rate))
}

/// Reads as stereo. `from` may be anywhere: before the beginning and after the end there is silence.
pub(crate) fn read_stereo(
    source: &dyn SoundSource,
    media: &MediaItem,
    facts: &SoundFacts,
    from: i64,
    out: &mut [Stereo],
) -> Result<(), MediaError> {
    out.fill([0.0; 2]);
    let first = from.max(0);
    let before = usize::try_from(first.saturating_sub(from)).unwrap_or(usize::MAX);
    let there = usize::try_from(facts.moments.saturating_sub(first)).unwrap_or(0);
    let wanted = out.len().saturating_sub(before).min(there);
    if wanted == 0 {
        return Ok(());
    }
    let shares = to_stereo(&facts.channels);
    let mut raw = vec![0.0; wanted * shares.len()];
    guarded(|| source.read(media, first, &mut raw))?;
    for (to, moment) in out.iter_mut().skip(before).zip(raw.chunks_exact(shares.len())) {
        for (value, share) in moment.iter().zip(&shares).filter(|(v, _)| v.is_finite()) {
            to[0] += value * share[0];
            to[1] += value * share[1];
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(channels: &[Channel], moment: &[f32]) -> Stereo {
        let shares = to_stereo(channels);
        [0, 1].map(|side| moment.iter().zip(&shares).map(|(v, s)| v * s[side]).sum())
    }

    #[test]
    fn channels_become_left_and_right() {
        use Channel::{BackLeft, BackRight, Center, Left, Low, Other, Right};
        assert_eq!(heard(&[Center], &[0.5]), [0.5, 0.5]);
        assert_eq!(heard(&[Other], &[0.5]), [0.5, 0.5]);
        assert_eq!(heard(&[Left, Right], &[0.5, 0.25]), [0.5, 0.25]);
        assert_eq!(heard(&[Other; 4], &[0.1, 0.2, 0.9, 0.9]), [0.1, 0.2]);
        let [left, right] = heard(&[Left, Right, Center, Low, BackLeft, BackRight], &[0.1, 0.2, 0.0, 9.0, 0.1, 0.0]);
        assert!((left - (0.1 + 0.1 * SHARED)).abs() < 1e-6 && right == 0.2, "the bass channel is left out");
    }
}
