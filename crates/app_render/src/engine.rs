//! Makes pictures on a thread of its own. The window asks for the newest and never waits; what it did not get to before
//! something newer was asked for is dropped.

use crate::pool::Texture;
use crate::{Gpu, MediaPictures, RenderError, Renderer, Shot};
use app_project::{Expressions, Project};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What the window wants to show.
#[derive(Clone)]
pub struct Job {
    pub project: Arc<Project>,
    pub shot: Shot,
    pub media: Arc<dyn MediaPictures + Send + Sync>,
    pub expressions: Option<Arc<dyn Expressions + Send + Sync>>,
}

#[derive(Clone)]
pub struct Finished {
    pub shot: Shot,
    pub picture: Result<Arc<Texture>, RenderError>,
    pub took: Duration,
}

#[derive(Default)]
struct Desk {
    job: Option<Job>,
    finished: Option<Finished>,
    closing: bool,
}

struct Shared {
    desk: Mutex<Desk>,
    bell: Condvar,
}

impl Shared {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Engine {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// `ready` is called on the engine's thread each time a picture is finished.
    pub fn start(gpu: Gpu, ready: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let shared = Arc::new(Shared { desk: Mutex::default(), bell: Condvar::new() });
        let at_work = shared.clone();
        let work = move || {
            let mut renderer = Renderer::new(gpu);
            while let Some(job) = next_job(&at_work) {
                let started = Instant::now();
                let expressions = job.expressions.as_ref().map(|e| e.as_ref() as &dyn Expressions);
                let picture = renderer.shown(&job.project, job.shot, job.media.as_ref(), expressions);
                let finished = Finished { shot: job.shot, picture, took: started.elapsed() };
                at_work.desk().finished = Some(finished);
                ready();
            }
        };
        let thread = std::thread::Builder::new().name("engine".to_owned()).spawn(work)?;
        Ok(Self { shared, thread: Some(thread) })
    }

    pub fn ask(&self, job: Job) {
        self.shared.desk().job = Some(job);
        self.shared.bell.notify_one();
    }

    /// The newest finished picture, once.
    pub fn finished(&self) -> Option<Finished> {
        self.shared.desk().finished.take()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shared.desk().closing = true;
        self.shared.bell.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn next_job(shared: &Shared) -> Option<Job> {
    let mut desk = shared.desk();
    loop {
        if desk.closing {
            return None;
        }
        if let Some(job) = desk.job.take() {
            return Some(job);
        }
        desk = shared.bell.wait(desk).unwrap_or_else(PoisonError::into_inner);
    }
}
