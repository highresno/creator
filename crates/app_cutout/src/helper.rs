//! The helper: this same program, started a second time without a window. The models are large, and what they do on the
//! graphics card can fail. Here it takes nothing with it, and everything it held is free again when it ends.
//!
//! It is told what to do in lines on its standard input, and answers in lines on its standard output. When the input
//! ends, the app is gone, and so is the helper.

use crate::fault::CutoutFault;
use crate::fetch::{self, Needs};
use crate::run::{Job, MatteJob, Models, Places};
use app_frames::FrameStore;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What the program is started with to be a helper.
pub(crate) const FLAG: &str = "--cutout-helper";
/// The longest side of what it works on.
pub(crate) const LONGEST: u32 = 1920;

/// To the helper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Told {
    /// First of all, and once.
    Places { frames: PathBuf, runtime: PathBuf, models: PathBuf, longest: u32 },
    /// Instead of what it was doing.
    Job(Box<Job>),
    /// The same, for the edge of one picture.
    Matte(MatteJob),
    /// Nothing is wanted.
    Rest,
    /// Do not use the graphics card just now, or do again.
    Hold(bool),
}

/// From the helper, with the number of the job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Said {
    Fetching {
        job: u64,
        bytes: u64,
        all: u64,
    },
    /// The models are being read.
    Loading {
        job: u64,
    },
    Made {
        job: u64,
        frame: i64,
    },
    Done {
        job: u64,
    },
    Failed {
        job: u64,
        code: String,
        about: String,
    },
}

enum Work {
    Cutout(Box<Job>),
    Matte(MatteJob),
}

impl Work {
    fn id(&self) -> u64 {
        match self {
            Self::Cutout(job) => job.id,
            Self::Matte(job) => job.id,
        }
    }

    fn needs(&self) -> Needs {
        match self {
            Self::Cutout(job) => Needs::Cutout(job.order.edge),
            Self::Matte(_) => Needs::Matte,
        }
    }
}

#[derive(Default)]
struct Inbox {
    state: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    places: Option<Places>,
    job: Option<Work>,
    /// The number of the last job there was. Another one means that the one before is not wanted.
    newest: u64,
    hold: bool,
    is_over: bool,
}

impl Inbox {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, Waiting>) -> MutexGuard<'a, Waiting> {
        self.changed.wait_timeout(state, Duration::from_secs(1)).unwrap_or_else(PoisonError::into_inner).0
    }

    fn take(&self, told: Told) {
        let mut state = self.lock();
        match told {
            Told::Places { frames, runtime, models, longest } => {
                let store = FrameStore::new(frames, None);
                state.places = Some(Places { store, runtime, models, longest });
            }
            Told::Job(job) => (state.newest, state.job) = (job.id, Some(Work::Cutout(job))),
            Told::Matte(job) => (state.newest, state.job) = (job.id, Some(Work::Matte(job))),
            Told::Rest => (state.newest, state.job) = (0, None),
            Told::Hold(hold) => state.hold = hold,
        }
    }

    /// `false` = this job is not wanted any more. Stands still while the card is needed for something else.
    fn go_on(&self, job: u64) -> bool {
        let mut state = self.lock();
        while state.hold && !state.is_over && state.newest == job {
            state = self.wait(state);
        }
        !state.is_over && state.newest == job
    }

    fn is_wanted(&self, job: u64) -> bool {
        let state = self.lock();
        !state.is_over && state.newest == job
    }

    fn next(&self) -> Option<(Places, Work)> {
        let mut state = self.lock();
        loop {
            if state.is_over {
                return None;
            }
            if let (Some(places), true) = (state.places.clone(), state.job.is_some())
                && let Some(job) = state.job.take()
            {
                return Some((places, job));
            }
            state = self.wait(state);
        }
    }
}

/// At the very start of the program. `true` = it was the helper, and its work is done.
pub fn help() -> bool {
    if std::env::args().nth(1).as_deref() != Some(FLAG) {
        return false;
    }
    let inbox = Arc::new(Inbox::default());
    let own = inbox.clone();
    let listening = std::thread::Builder::new().name("orders".to_owned()).spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match serde_json::from_str(&line) {
                Ok(told) => own.take(told),
                Err(why) => log::error!("the helper does not understand: {why}"),
            }
            own.changed.notify_all();
        }
        own.lock().is_over = true;
        own.changed.notify_all();
    });
    if listening.is_ok() {
        work(&inbox);
    }
    true
}

fn say(said: &Said) {
    let Ok(line) = serde_json::to_string(said) else { return };
    let mut out = std::io::stdout().lock();
    // Nobody listens any more: the input ends too, and with it the work.
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn work(inbox: &Inbox) {
    let mut models: Option<Models> = None;
    while let Some((places, job)) = inbox.next() {
        let id = job.id();
        match one(inbox, &mut models, &places, &job) {
            Ok(()) => say(&Said::Done { job: id }),
            Err(CutoutFault::Canceled) if !inbox.is_wanted(id) => {}
            Err(why) => {
                // Whoever waits for it must hear something.
                let why = if why == CutoutFault::Canceled { CutoutFault::Crashed } else { why };
                say(&Said::Failed { job: id, code: why.code().to_owned(), about: why.about().to_owned() });
            }
        }
    }
}

fn one(inbox: &Inbox, models: &mut Option<Models>, places: &Places, job: &Work) -> Result<(), CutoutFault> {
    let id = job.id();
    fetch::all_for(job.needs(), (&places.runtime, &places.models), &mut |bytes, all| {
        say(&Said::Fetching { job: id, bytes, all });
        inbox.go_on(id)
    })?;
    say(&Said::Loading { job: id });
    let models = match models {
        Some(models) => models,
        none => none.insert(Models::open(places)?),
    };
    let job = match job {
        Work::Cutout(job) => job,
        Work::Matte(job) => return models.matte(job),
    };
    models.run(job, &mut |made| {
        if let Some(frame) = made {
            say(&Said::Made { job: id, frame });
        }
        inbox.go_on(id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_job_is_done_instead_of_the_old_one() {
        let inbox = Inbox::default();
        inbox.lock().newest = 1;
        assert!(inbox.go_on(1));
        inbox.take(Told::Rest);
        assert!(!inbox.go_on(1));
        inbox.take(Told::Hold(true));
        assert!(!inbox.go_on(1), "it does not wait for what nobody wants");
        inbox.lock().is_over = true;
        assert!(inbox.next().is_none());
    }
}
