//! The sound card, through WASAPI. NOT VERIFIED: it builds, but nobody has heard it yet.

use crate::feed::Feed;
use crate::output::{Opened, SoundOutput};
use crate::rate::{Rate, Stereo};
use crate::reader::SoundError;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};
use std::time::{Duration, Instant};

/// Plays on what Windows has as its default, and follows when he picks another one.
pub struct DefaultDevice;

/// Filled this much at a time, on the stack: a sound card may ask for any amount, and nothing is allocated for it.
const CHUNK: usize = 512;

fn no(e: impl std::fmt::Display) -> SoundError {
    SoundError::NoOutput(e.to_string())
}

impl SoundOutput for DefaultDevice {
    fn open(&self, feed: Feed) -> Result<Opened, SoundError> {
        let device = cpal::default_host().default_output_device().ok_or_else(|| no("there is none"))?;
        let config = device.default_output_config().map_err(no)?;
        let rate = Rate::new(config.sample_rate()).ok_or_else(|| no("a rate that is not possible"))?;
        let format = config.sample_format();
        let config = config.config();
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, rate, feed),
            SampleFormat::I16 => build::<i16>(&device, config, rate, feed),
            SampleFormat::I32 => build::<i32>(&device, config, rate, feed),
            other => Err(no(format!("samples of the kind {other}"))),
        }?;
        stream.play().map_err(no)?;
        Ok(Opened { rate, keep: Box::new(stream) })
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    rate: Rate,
    mut feed: Feed,
) -> Result<cpal::Stream, SoundError> {
    let channels = usize::from(config.channels).max(1);
    let alarm = feed.alarm();
    let fill = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        let time = info.timestamp();
        let delay = time.playback.duration_since(time.callback);
        let mut when = Instant::now() + delay;
        for part in out.chunks_mut(CHUNK * channels) {
            let mut sound = [[0.0; 2]; CHUNK];
            let count = part.len() / channels;
            feed.fill(sound.get_mut(..count).unwrap_or_default(), rate, when);
            when += Duration::from_secs_f64(count as f64 / rate.per_second());
            for (to, sample) in part.chunks_mut(channels).zip(&sound) {
                spread(*sample, to);
            }
        }
    };
    let error = move |e: cpal::Error| {
        // These two are only told: the sound goes on.
        if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied) {
            alarm.ring();
        }
    };
    device.build_output_stream(config, fill, error, None).map_err(no)
}

/// Left and right to the first two loudspeakers. One loudspeaker gets both.
fn spread<T: SizedSample + FromSample<f32>>([left, right]: Stereo, to: &mut [T]) {
    match to {
        [only] => *only = T::from_sample(f32::midpoint(left, right)),
        [a, b, rest @ ..] => {
            (*a, *b) = (T::from_sample(left), T::from_sample(right));
            rest.fill(T::EQUILIBRIUM);
        }
        [] => {}
    }
}
