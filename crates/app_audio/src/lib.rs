//! The sound of a comp: mixed, played and as a picture. It knows no window. Files come in through
//! [`SoundSource`]: [`FileSounds`] in the app.
//!
//! - [`Mixer`]: a project and a piece of time in, sound out. Playing, export and waveforms all use it.
//! - [`Player`]: plays a comp. What is HEARD decides which frame is shown ([`Player::frame`]), never the other way.
//! - [`Waves`]: waveforms, made in the background.

#[cfg(windows)]
mod device;
mod feed;
mod files;
mod mixer;
mod output;
mod player;
mod rate;
mod resample;
mod source;
mod wave;
mod waves;

#[cfg(windows)]
pub use device::DefaultDevice;
pub use feed::{Alarm, Feed};
pub use files::FileSounds;
pub use mixer::{BLOCK, Faults, MixInput, Mixer, amplitude};
pub use output::{Opened, OutputError, SilentOutput, SoundOutput};
pub use player::{PlayFaults, Player};
pub use rate::{Rate, Stereo};
pub use source::SoundSource;
pub use wave::{Peak, Wave};
pub use waves::{WaveState, Waves};

/// The sound card of this machine. In the cloud there is none.
pub fn default_output() -> Box<dyn SoundOutput> {
    #[cfg(windows)]
    return Box::new(DefaultDevice);
    #[cfg(not(windows))]
    return Box::new(SilentOutput);
}
