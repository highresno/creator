//! The one thing the app has of the tracker: jobs go in, and what is found comes out, a few frames at a time. One job is
//! done at once, on a thread of its own.

use crate::gray::{Film, Gray};
use crate::left_out::LeftOut;
use crate::run::{Told, Work, run};
use crate::surface::{Pictures, Sight, Subject};
use app_media::{MediaError, PictureReader};
use app_project::LayerId;
use app_time::{Fps, Frame};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// Going back in a film means starting from an earlier place each time. So many are then read at once, or fewer when
/// they are large.
const BLOCK: i64 = 12;
/// About so many numbers may lie ready.
const ROOM: f64 = 80e6;

pub struct Job {
    pub trace: LayerId,
    pub film: PathBuf,
    pub fps: Fps,
    pub size: [u32; 2],
    pub subject: Subject,
    pub work: Work,
    pub left_out: Option<LeftOut>,
}

/// What came of the job with this number.
#[derive(Debug, Clone, PartialEq)]
pub struct News {
    pub job: u64,
    pub trace: LayerId,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Told(Told),
    /// It is over: all is found, or he stopped it.
    Done,
    /// The film can not be read.
    Fault(MediaError),
}

#[derive(Default)]
struct State {
    waiting: VecDeque<(u64, Job)>,
    doing: Option<(u64, LayerId)>,
    stopped: bool,
    last: u64,
    news: Vec<News>,
    is_closing: bool,
}

type Listener = Box<dyn Fn() + Send + Sync>;

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    listener: Listener,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `false` = it is to stop.
    fn tell(&self, news: News) -> bool {
        let mut state = self.lock();
        state.news.push(news);
        let goes_on = !state.stopped && !state.is_closing;
        drop(state);
        (self.listener)();
        goes_on
    }
}

pub struct TraceLink {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl TraceLink {
    /// `listener` is called, from a thread of the link, each time there is news.
    pub fn start(listener: impl Fn() + Send + Sync + 'static) -> std::io::Result<Self> {
        let shared =
            Arc::new(Shared { state: Mutex::default(), changed: Condvar::new(), listener: Box::new(listener) });
        let own = shared.clone();
        let worker = std::thread::Builder::new().name("traces".to_owned()).spawn(move || work(&own))?;
        Ok(Self { shared, worker: Some(worker) })
    }

    /// What this trace was busy with is stopped. Gives the number of the new job.
    pub fn begin(&self, job: Job) -> u64 {
        let trace = job.trace;
        self.stop(trace);
        let mut state = self.shared.lock();
        state.last += 1;
        let number = state.last;
        state.waiting.push_back((number, job));
        drop(state);
        self.shared.changed.notify_all();
        number
    }

    pub fn stop(&self, trace: LayerId) {
        let mut state = self.shared.lock();
        let gone: Vec<_> = state.waiting.iter().filter(|(_, job)| job.trace == trace).map(|(n, _)| *n).collect();
        state.waiting.retain(|(_, job)| job.trace != trace);
        state.news.extend(gone.into_iter().map(|job| News { job, trace, what: What::Done }));
        state.stopped |= state.doing.is_some_and(|(_, doing)| doing == trace);
    }

    pub fn take_news(&self) -> Vec<News> {
        std::mem::take(&mut self.shared.lock().news)
    }
}

impl Drop for TraceLink {
    fn drop(&mut self) {
        self.shared.lock().is_closing = true;
        self.shared.changed.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn work(shared: &Shared) {
    loop {
        let mut state = shared.lock();
        let (number, job) = loop {
            if state.is_closing {
                return;
            }
            if let Some(next) = state.waiting.pop_front() {
                break next;
            }
            state = shared.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        };
        (state.doing, state.stopped) = (Some((number, job.trace)), false);
        drop(state);
        let trace = job.trace;
        let news = |what| News { job: number, trace, what };
        let result = Reel::open(job.film, job.fps, job.size, job.left_out).and_then(|mut reel| {
            run(&job.subject, job.size.map(f64::from), job.work, &mut reel, &mut |told| {
                shared.tell(news(What::Told(told)))
            })
        });
        shared.lock().doing = None;
        shared.tell(news(result.map_or_else(What::Fault, |()| What::Done)));
    }
}

/// The film from the disk, in light and dark.
struct Reel {
    reader: PictureReader,
    size: [f64; 2],
    left_out: Option<LeftOut>,
    kept: BTreeMap<i64, Arc<Sight>>,
    block: i64,
    last: i64,
}

impl Reel {
    fn open(film: PathBuf, fps: Fps, size: [u32; 2], left_out: Option<LeftOut>) -> Result<Self, MediaError> {
        let reader = PictureReader::open(&film, fps)?;
        let size = size.map(f64::from);
        let block = ((ROOM / (size[0] * size[1]).max(1.0)) as i64).clamp(3, BLOCK);
        Ok(Self { reader, size, left_out, kept: BTreeMap::new(), block, last: 0 })
    }
}

impl Pictures for Reel {
    type Fault = MediaError;

    fn sight(&mut self, frame: i64) -> Result<Arc<Sight>, MediaError> {
        if let Some(sight) = self.kept.get(&frame) {
            self.last = frame;
            return Ok(sight.clone());
        }
        // One step back from where it was: those before that come next.
        let first = if frame == self.last - 1 { (frame - self.block + 1).max(0) } else { frame };
        self.kept.clear();
        self.last = frame;
        for at in first..=frame {
            let picture = self.reader.picture(Frame(at))?;
            let film = Film::new(Gray::of(&picture), self.size);
            let hidden = self.left_out.as_ref().and_then(|left_out| left_out.at(at));
            self.kept.insert(at, Arc::new(Sight { film, hidden }));
        }
        self.kept.get(&frame).cloned().ok_or(MediaError::Canceled)
    }
}
