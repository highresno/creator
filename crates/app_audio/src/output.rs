use crate::feed::Feed;
use crate::rate::{Rate, Stereo};
use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Why there is no sound card, in the words of who tried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputError(pub String);

impl std::fmt::Display for OutputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no sound card: {}", self.0)
    }
}

impl std::error::Error for OutputError {}

/// Something that plays sound.
pub trait SoundOutput: Send {
    /// Starts it. From then on it asks `feed` for sound, all the time, until the `Opened` is dropped.
    fn open(&self, feed: Feed) -> Result<Opened, OutputError>;
}

pub struct Opened {
    /// Sound is mixed at the rate of the card, so it is worked on only once.
    pub rate: Rate,
    /// Lives as long as it plays.
    pub keep: Box<dyn Any>,
}

/// No sound card, but time goes on, so a comp can be played on a machine without one.
pub struct SilentOutput;

const TICK: Duration = Duration::from_millis(10);

struct Ticking {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SoundOutput for SilentOutput {
    fn open(&self, mut feed: Feed) -> Result<Opened, OutputError> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let rate = Rate::HZ_48000;
        let run = move || {
            let start = Instant::now();
            let mut buffer = [[0.0; 2]; 4800];
            let mut done = 0_u64;
            while !stopped.load(Ordering::Relaxed) {
                let due = (start.elapsed().as_secs_f64() * rate.per_second()) as u64;
                // After the computer slept: go on from here, do not run after the time that is gone.
                done = done.max(due.saturating_sub(buffer.len() as u64));
                let when = start + Duration::from_secs_f64(done as f64 / rate.per_second());
                let count = usize::try_from(due.saturating_sub(done)).unwrap_or(usize::MAX).min(buffer.len());
                let now: &mut [Stereo] = buffer.get_mut(..count).unwrap_or_default();
                feed.fill(now, rate, when);
                done += count as u64;
                std::thread::sleep(TICK);
            }
        };
        let thread = std::thread::Builder::new().name("silent output".to_owned()).spawn(run);
        let thread = thread.map_err(|e| OutputError(e.to_string()))?;
        Ok(Opened { rate, keep: Box::new(Ticking { stop, thread: Some(thread) }) })
    }
}

impl Drop for Ticking {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}
