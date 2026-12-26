//! The one thing the app has of this: a film goes in, and how its camera moved comes out.

use crate::work::work;
use app_frames::FrameStore;
use app_media::MediaError;
use app_project::LayerId;
use app_project::content::Survey;
use app_solve::SolveFault;
use app_time::Fps;
use app_trace::LeftOut;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Points are small: this is some hundred films.
const MOST_BYTES: u64 = 2 << 30;
/// So much must have been done since he was told the last time.
const STEP: f64 = 0.004;

pub struct Job {
    pub survey: LayerId,
    pub film: PathBuf,
    pub fps: Fps,
    pub size: [u32; 2],
    /// The first and the last frame of the film that are used.
    pub frames: [i64; 2],
    pub left_out: Option<LeftOut>,
    /// What is known, and what he has said.
    pub known: Arc<Survey>,
    /// The size of the comp it is laid in.
    pub comp: [f64; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub enum SurveyFault {
    Media(MediaError),
    Solve(SolveFault),
}

impl From<MediaError> for SurveyFault {
    fn from(why: MediaError) -> Self {
        Self::Media(why)
    }
}

/// What came of the job with this number.
#[derive(Debug, Clone, PartialEq)]
pub struct News {
    pub job: u64,
    pub survey: LayerId,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// How far it is, from 0 to 1.
    Part(f64),
    Done(Arc<Survey>),
    Fault(SurveyFault),
}

#[derive(Default)]
struct State {
    last: u64,
    doing: BTreeMap<LayerId, Arc<AtomicBool>>,
    news: Vec<News>,
}

struct Shared {
    state: Mutex<State>,
    /// One film at a time: each of them takes all there is of the processor.
    turn: Mutex<()>,
    listener: Box<dyn Fn() + Send + Sync>,
    store: FrameStore,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, news: News) {
        self.lock().news.push(news);
        (self.listener)();
    }
}

pub struct SurveyLink(Arc<Shared>);

impl SurveyLink {
    /// `folder` holds what was followed. `listener` is called, from another thread, each time there is news.
    pub fn new(folder: impl Into<PathBuf>, listener: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(Shared {
            state: Mutex::default(),
            turn: Mutex::default(),
            listener: Box::new(listener),
            store: FrameStore::new(folder, Some(MOST_BYTES)),
        }))
    }

    /// What this one was busy with is stopped. Gives the number of the new job.
    pub fn begin(&self, job: Job) -> std::io::Result<u64> {
        let survey = job.survey;
        self.stop(survey);
        let stop = Arc::new(AtomicBool::new(false));
        let number = {
            let mut state = self.0.lock();
            state.last += 1;
            state.doing.insert(survey, stop.clone());
            state.last
        };
        let shared = self.0.clone();
        std::thread::Builder::new().name("survey".to_owned()).spawn(move || {
            let _turn = shared.turn.lock().unwrap_or_else(PoisonError::into_inner);
            let told = Mutex::new(-1.0);
            let tell = |part: f64| {
                let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
                if part - *told > STEP {
                    *told = part;
                    shared.tell(News { job: number, survey, what: What::Part(part) });
                }
                !stop.load(Ordering::Relaxed)
            };
            let what = match work(&job, &shared.store, &tell) {
                Ok(survey) => What::Done(Arc::new(survey)),
                Err(why) => What::Fault(why),
            };
            // Nobody waits for one that was stopped.
            if !stop.load(Ordering::Relaxed) {
                shared.tell(News { job: number, survey, what });
            }
        })?;
        Ok(number)
    }

    pub fn stop(&self, survey: LayerId) {
        if let Some(stop) = self.0.lock().doing.remove(&survey) {
            stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn take_news(&self) -> Vec<News> {
        std::mem::take(&mut self.0.lock().news)
    }
}

impl Drop for SurveyLink {
    fn drop(&mut self) {
        self.0.lock().doing.values().for_each(|stop| stop.store(true, Ordering::Relaxed));
    }
}
