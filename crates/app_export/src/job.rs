use crate::error::ExportError;
use crate::plan::{ExportPlan, Holes, PictureSource};
use crate::write::write;
use app_audio::SoundSource;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;

/// The pictures are made on this thread too, and a long graph needs this much: see `app_render::STACK`.
const STACK: usize = 32 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportState {
    /// So many of the frames are in the file.
    Working {
        done: i64,
        all: i64,
    },
    /// All of them are. The film is played through, and so many are as they were sent.
    Checking {
        done: i64,
        all: i64,
    },
    /// The film is here. Not always the wanted name: see `FilmWriter::finish`.
    Done(PathBuf),
    Failed(ExportError),
}

/// A film being made in the background. When it is dropped it stops, and nothing is left on the disk.
/// That waits for the picture being made, so not on the thread of the window: `cancel` and look at `state` first.
pub struct Export {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    holes: Vec<Holes>,
}

struct Shared {
    progress: Progress,
    result: OnceLock<Result<PathBuf, ExportError>>,
}

#[derive(Default)]
pub(crate) struct Progress {
    done: AtomicI64,
    all: i64,
    checking: AtomicBool,
    canceled: AtomicBool,
}

impl Progress {
    /// An error when he has canceled.
    pub fn check(&self) -> Result<(), ExportError> {
        if self.canceled.load(Ordering::Relaxed) { Err(ExportError::Canceled) } else { Ok(()) }
    }

    pub fn done(&self, frames: i64) {
        self.done.store(frames, Ordering::Relaxed);
    }

    /// It begins from the first picture again, to look at them.
    pub fn checks(&self) {
        self.done(0);
        self.checking.store(true, Ordering::Relaxed);
    }
}

impl Export {
    /// `sounds` is `FileSounds::strict()`, or damaged sound becomes silence in the film.
    ///
    /// Answers at once when the plan can not be carried out. It looks at the disk, so not from the thread of the window
    /// when files may be on a slow one.
    pub fn start(
        plan: ExportPlan,
        mut pictures: Box<dyn PictureSource>,
        sounds: Arc<dyn SoundSource>,
    ) -> Result<Self, ExportError> {
        let mut checked = plan.check()?;
        let holes = std::mem::take(&mut checked.holes);
        let all = checked.frames;
        let progress = Progress { all, ..Progress::default() };
        let shared = Arc::new(Shared { progress, result: OnceLock::new() });
        let theirs = Arc::clone(&shared);
        let work = move || {
            let result = write(&plan, checked, &mut *pictures, sounds, &theirs.progress);
            let _ = theirs.result.set(result);
        };
        let worker = std::thread::Builder::new().name("export".into()).stack_size(STACK).spawn(work);
        let worker = worker.map_err(|_| ExportError::Stopped)?;
        Ok(Self { shared, worker: Some(worker), holes })
    }

    /// The films in it where some pictures are not there. He is to know before it is done.
    pub fn holes(&self) -> &[Holes] {
        &self.holes
    }

    pub fn state(&self) -> ExportState {
        // Asked in this order: a worker that ends in between has left its result.
        let ended = self.worker.as_ref().is_none_or(JoinHandle::is_finished);
        match self.shared.result.get() {
            Some(Ok(path)) => ExportState::Done(path.clone()),
            Some(Err(error)) => ExportState::Failed(error.clone()),
            None if ended => ExportState::Failed(ExportError::Stopped),
            None => {
                let progress = &self.shared.progress;
                let is_checking = progress.checking.load(Ordering::Relaxed);
                let (done, all) = (progress.done.load(Ordering::Relaxed), progress.all);
                if is_checking { ExportState::Checking { done, all } } else { ExportState::Working { done, all } }
            }
        }
    }

    /// Stops after the picture that is being made. A film that was in the same place is untouched.
    pub fn cancel(&self) {
        self.shared.progress.canceled.store(true, Ordering::Relaxed);
    }

    /// Waits until it is over. For tools and tests; the window asks `state`.
    pub fn wait(mut self) -> Result<PathBuf, ExportError> {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.shared.result.get().cloned().unwrap_or(Err(ExportError::Stopped))
    }
}

impl Drop for Export {
    fn drop(&mut self) {
        self.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
