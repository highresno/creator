//! Makes pictures on a thread of its own. The window asks for the newest and never waits; what it did not get to before
//! something newer was asked for is dropped.

use crate::recorded::Texture;
use crate::{Gpu, RenderError, Renderer, SeenNode, Shot, Small, SmallPicture, Sources};
use app_project::Project;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What the window wants to show.
#[derive(Clone)]
pub struct Job {
    pub project: Arc<Project>,
    pub shot: Shot,
    pub sources: Sources,
}

#[derive(Clone)]
pub struct Finished {
    pub shot: Shot,
    pub picture: Result<Arc<Texture>, RenderError>,
    /// Pictures of files were not here yet. Ask again when one has come.
    pub is_waiting: bool,
    /// One of them has nothing at all to show yet: the picture before this one is better.
    pub has_hole: bool,
    /// What the watched nodes gave.
    pub nodes: Vec<SeenNode>,
    /// Until the card was done with it.
    pub took: Duration,
}

/// Small pictures for lists. They are made when nothing else is asked for.
#[derive(Clone)]
pub struct SmallJob {
    pub project: Arc<Project>,
    pub sources: Sources,
    /// With how large each should be.
    pub wanted: Vec<(Small, u32)>,
}

#[derive(Clone)]
pub struct FinishedSmall {
    pub of: Small,
    /// `None` = there is nothing to show.
    pub picture: Result<Option<SmallPicture>, RenderError>,
    /// Its file was not here yet.
    pub is_waiting: bool,
}

enum Work {
    Shown(Box<Job>),
    Small(SmallJob, (Small, u32)),
}

enum Made {
    Shown(Box<Finished>),
    Small(FinishedSmall),
}

fn make(renderer: &mut Renderer, work: Work) -> Made {
    let job = match work {
        Work::Shown(job) => *job,
        Work::Small(job, (of, side)) => {
            let picture = renderer.small(&job.project, of, side, &job.sources);
            return Made::Small(FinishedSmall { of, picture, is_waiting: renderer.is_waiting() });
        }
    };
    let started = Instant::now();
    let picture = renderer.shown(&job.project, &job.shot, &job.sources);
    // Else pictures pile up on the card, and the window waits behind them.
    renderer.passes.wait_for_card();
    let (is_waiting, has_hole) = (renderer.is_waiting(), renderer.has_hole());
    let nodes = renderer.seen_nodes().unwrap_or_else(|why| {
        log::error!("no pictures of nodes: {why}");
        Vec::new()
    });
    let took = started.elapsed();
    Made::Shown(Box::new(Finished { nodes, shot: job.shot, picture, is_waiting, has_hole, took }))
}

/// What is said when a small picture (`Ok`) or the one on screen could not be made at all.
fn broke_down(of: Result<Small, Shot>) -> Made {
    let why = RenderError::Card("the drawing broke down".to_owned());
    match of {
        Ok(of) => Made::Small(FinishedSmall { of, picture: Err(why), is_waiting: false }),
        Err(shot) => Made::Shown(Box::new(Finished {
            shot,
            picture: Err(why),
            is_waiting: false,
            has_hole: false,
            nodes: Vec::new(),
            took: Duration::ZERO,
        })),
    }
}

#[derive(Default)]
struct Desk {
    small: Option<SmallJob>,
    finished_small: Vec<FinishedSmall>,
    job: Option<Job>,
    finished: Option<Finished>,
    is_at_work: bool,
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
            let mut renderer = Renderer::new(gpu.clone());
            while let Some(work) = next_work(&at_work) {
                let of = match &work {
                    Work::Shown(job) => Err(job.shot.clone()),
                    Work::Small(_, (of, _)) => Ok(*of),
                };
                // A picture that breaks the drawing down costs that picture. The next one gets a drawer in good order.
                let made = catch_unwind(AssertUnwindSafe(|| make(&mut renderer, work))).unwrap_or_else(|_| {
                    renderer = Renderer::new(gpu.clone());
                    broke_down(of)
                });
                match made {
                    Made::Shown(finished) => at_work.desk().finished = Some(*finished),
                    Made::Small(finished) => at_work.desk().finished_small.push(finished),
                }
                ready();
            }
        };
        let thread = std::thread::Builder::new().name("engine".to_owned()).stack_size(crate::STACK).spawn(work)?;
        Ok(Self { shared, thread: Some(thread) })
    }

    pub fn ask(&self, job: Job) {
        self.shared.desk().job = Some(job);
        self.shared.bell.notify_one();
    }

    /// Everything asked for has been made and fetched.
    pub fn is_idle(&self) -> bool {
        let desk = self.shared.desk();
        !desk.is_at_work && desk.job.is_none() && desk.finished.is_none()
    }

    /// Takes the place of the small pictures that were asked for before.
    pub fn ask_small(&self, job: SmallJob) {
        self.shared.desk().small = Some(job);
        self.shared.bell.notify_one();
    }

    /// Those that have been made since last time.
    pub fn finished_small(&self) -> Vec<FinishedSmall> {
        std::mem::take(&mut self.shared.desk().finished_small)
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

fn next_work(shared: &Shared) -> Option<Work> {
    let mut desk = shared.desk();
    desk.is_at_work = false;
    loop {
        if desk.closing {
            return None;
        }
        if let Some(job) = desk.job.take() {
            desk.is_at_work = true;
            return Some(Work::Shown(Box::new(job)));
        }
        let next = desk.small.as_mut().and_then(|job| job.wanted.pop());
        if let (Some(of), Some(job)) = (next, &desk.small) {
            return Some(Work::Small(job.clone(), of));
        }
        desk.small = None;
        desk = shared.bell.wait(desk).unwrap_or_else(PoisonError::into_inner);
    }
}
