//! Finds the edges before anybody looks at them. It goes through the frames as an export does, but nothing is drawn
//! except what the model needs.

use super::MatteLink;
use super::wants::{Place, wants};
use crate::{CutoutLink, WithCutouts};
use app_media::MediaError;
use app_project::{CompId, ItemId, Project};
use app_render::{Gpu, MediaPictures, RenderError, Renderer, STACK, Shot, Sources};
use app_time::Frame;
use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Something he still tries out is not made: only what has stood so long.
const STANDS: Duration = Duration::from_secs(1);
/// So often it is seen if something that was missing has come.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// With nothing to do for so long the graphics card has its memory back.
const REST: Duration = Duration::from_secs(60);
/// How long the app waits for the thread to end when it closes.
const PATIENCE: Duration = Duration::from_secs(5);

/// The thread that does it.
pub struct MatteMaker {
    shared: Arc<Shared>,
    mattes: Arc<MatteLink>,
    keeper: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    told: Option<Told>,
    /// Another number for each time something else is wanted.
    round: u64,
    since: Option<Instant>,
    hold: bool,
    is_closing: bool,
}

#[derive(Clone)]
struct Told {
    project: Arc<Project>,
    media_round: u64,
    /// The files themselves, never light copies.
    sources: Sources,
    at: Option<(CompId, Frame)>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl MatteMaker {
    pub fn start(link: Arc<CutoutLink>, gpu: Gpu) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let mattes = link.mattes().clone();
        let mut keeper = Keeper::new(shared.clone(), link, gpu);
        let thread = std::thread::Builder::new().name("mattes".to_owned()).stack_size(STACK);
        let keeper = thread.spawn(move || keeper.work())?;
        Ok(Self { shared, mattes, keeper: Some(keeper) })
    }

    /// What there is now, and where he looks. `files` must be those an export gets. `hold`: the card is needed for
    /// something else. Another `media_round` = the files may have changed.
    pub fn follow(
        &self,
        (project, media_round): (&Arc<Project>, u64),
        sources: Sources,
        at: Option<(CompId, Frame)>,
        hold: bool,
    ) {
        let mut state = self.shared.lock();
        state.told = Some(Told { project: project.clone(), media_round, sources, at });
        state.round += 1;
        (state.since, state.hold) = (Some(Instant::now()), hold);
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Only that the card is needed: he drags something.
    pub fn hold(&self) {
        self.shared.lock().hold = true;
    }
}

impl Drop for MatteMaker {
    fn drop(&mut self) {
        self.shared.lock().is_closing = true;
        self.shared.changed.notify_all();
        self.mattes.interrupt();
        // It may wait for a film on a drive that is gone. Then the app closes without it.
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
            if self.keeper.as_ref().is_none_or(JoinHandle::is_finished) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

struct Keeper {
    shared: Arc<Shared>,
    link: Arc<CutoutLink>,
    gpu: Gpu,
    /// Only while there is something to do.
    renderer: Option<Renderer>,
    round: u64,
    /// What is not looked at yet, the last one first.
    left: Vec<Place>,
    items: Vec<ItemId>,
    /// What has been looked at in this project with these files.
    done: HashSet<Place>,
    of: Option<(Arc<Project>, u64)>,
}

enum Done {
    Yes,
    /// Something it is made from is not here yet.
    Later,
}

impl Keeper {
    fn new(shared: Arc<Shared>, link: Arc<CutoutLink>, gpu: Gpu) -> Self {
        let (renderer, round, left, items, done, of) = Default::default();
        Self { shared, link, gpu, renderer, round, left, items, done, of }
    }

    fn work(&mut self) {
        let mut last_work = Instant::now();
        loop {
            let state = self.shared.lock();
            if state.is_closing {
                return;
            }
            let stands = state.since.is_some_and(|since| since.elapsed() >= STANDS);
            let told = state.told.clone().filter(|_| stands && !state.hold);
            let round = state.round;
            drop(state);
            if let Some(told) = told {
                if self.round != round {
                    self.round = round;
                    (self.left, self.items) = wants(&told.project, told.at);
                    let is_same = |(project, files): &(Arc<Project>, u64)| {
                        Arc::ptr_eq(project, &told.project) && *files == told.media_round
                    };
                    if !self.of.as_ref().is_some_and(is_same) {
                        self.done.clear();
                        self.of = Some((told.project.clone(), told.media_round));
                    }
                    self.left.retain(|place| !self.done.contains(place));
                    self.left.reverse();
                }
                if !self.link.mattes().is_hopeless()
                    && let Some(place) = self.left.pop()
                {
                    match self.make(&told, place) {
                        Ok(Done::Yes) => {
                            self.done.insert(place);
                        }
                        Ok(Done::Later) => {
                            self.left.insert(0, place);
                            // The others may have to wait for the same.
                            self.pause(LOOK_AGAIN);
                        }
                        Err(RenderError::File { error: MediaError::Canceled, .. }) => self.left.push(place),
                        // What the model said is known to the link, and told there.
                        Err(why) => {
                            log::warn!("no edge for {place:?}: {why}");
                            // It is the model, and he may have it tried again.
                            if self.link.mattes().is_hopeless() {
                                self.left.push(place);
                            }
                        }
                    }
                    last_work = Instant::now();
                    continue;
                }
            }
            if self.renderer.is_some() && last_work.elapsed() > REST {
                self.renderer = None;
                self.link.mattes().rest(self.items.iter().copied());
            }
            self.pause(STANDS / 2);
        }
    }

    fn pause(&self, time: Duration) {
        let state = self.shared.lock();
        if !state.is_closing {
            drop(self.shared.changed.wait_timeout(state, time));
        }
    }

    fn make(&mut self, told: &Told, (comp, layer, frame): Place) -> Result<Done, RenderError> {
        let shot = Shot { solo: Some(BTreeSet::from([layer])), ..Shot::new(comp, frame.0 as f64) };
        let renderer = self.renderer.get_or_insert_with(|| Renderer::new(self.gpu.clone()));
        let files = told.sources.media.clone();
        let there: Arc<dyn MediaPictures> = Arc::new(WithCutouts::there(files, self.link.clone()));
        match renderer.no_hair(&told.project, &shot, &Sources { media: there, ..told.sources.clone() })? {
            None => Ok(Done::Later),
            Some(missing) if missing.is_empty() => Ok(Done::Yes),
            // It is only written down how the picture is drawn, and nobody looks at it: what is drawn is for the model.
            Some(_) => renderer.light(&told.project, &shot, &told.sources).map(|_| Done::Yes),
        }
    }
}
