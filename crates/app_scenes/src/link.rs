//! The one thing the app has of 3D scenes. It never keeps anybody waiting who did not ask for that, and everything else
//! in the app works the same when there is no 3D program, when it is closed and when it crashes.

use crate::fault::SceneFault;
use crate::hub::Hub;
use crate::look::SceneFacts;
use crate::program::SceneProgram;
use crate::read::holds;
use crate::runs::SceneRun;
use crate::state::{Shot, Source, State, Wish};
use crate::store::{Quality, Store, View};
use crate::tracks::Tracks;
use crate::wire::Said;
use crate::work;
use app_media::Picture;
use app_project::{MediaItem, Project, SceneSource};
use app_time::Frame;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// Where everything lies, and what may be used.
#[derive(Debug, Clone)]
pub struct SceneSetup {
    /// The app's own folder for scenes: it holds nothing else.
    pub folder: PathBuf,
    /// Where the add-on looks for running apps: [`crate::signs_folder`]. `None` = open programs can not call in.
    pub signs: Option<PathBuf>,
    /// `None` = the one he works in, else the newest that is installed.
    pub program: Option<SceneProgram>,
    /// The memory for pictures.
    pub most_bytes: usize,
}

/// How far the finals are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FinalsState {
    pub waiting: usize,
    pub done: usize,
    pub failed: usize,
}

type Listener = Arc<dyn Fn() + Send + Sync>;

pub struct SceneLink {
    pub(crate) shared: Arc<Shared>,
    hub: Option<Arc<Hub>>,
    threads: Vec<JoinHandle<()>>,
}

pub(crate) struct Shared {
    state: Mutex<State>,
    pub changed: Condvar,
    errands: Mutex<Vec<Errand>>,
    listeners: Mutex<Vec<Listener>>,
    pub store: Store,
    pub setup: SceneSetup,
}

/// A question that is not about a picture. It goes before all pictures.
pub(crate) struct Errand {
    pub file: Arc<Path>,
    pub ask: Value,
    pub answer: Sender<Result<Value, SceneFault>>,
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn errands(&self) -> MutexGuard<'_, Vec<Errand>> {
        self.errands.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn wait<'a>(&self, state: MutexGuard<'a, State>, most: Duration) -> MutexGuard<'a, State> {
        self.changed.wait_timeout(state, most).unwrap_or_else(PoisonError::into_inner).0
    }

    /// Something came, or it is known that it will not come. Not while the state is held.
    pub fn tell(&self) {
        self.changed.notify_all();
        let listeners = self.listeners.lock().unwrap_or_else(PoisonError::into_inner).clone();
        listeners.iter().for_each(|tell| tell());
    }

    /// The file as it is from now on. What was made from the state before is let go when nobody can ask for it again.
    pub fn moved_on(&self, state: &mut State, file: &Path, change: impl FnOnce(&mut Source)) {
        let Some(source) = state.sources.get_mut(file) else { return };
        let before = source.now().cloned();
        let old_live = source.live.as_ref().map(|(s, _)| s.clone());
        change(source);
        source.is_looked = true;
        let (after, live) = (source.now().cloned(), source.live.as_ref().map(|(s, _)| s.clone()));
        if let Some(gone) = old_live.filter(|old| Some(old) != live.as_ref())
            && !state.is_pinned(file, &gone)
        {
            state.forget_state(file, &gone);
            self.store.drop_state(file, &gone);
        }
        if before != after {
            state.round += 1;
        }
    }
}

impl SceneLink {
    pub fn start(setup: SceneSetup) -> std::io::Result<Self> {
        let store = Store::open(&setup.folder)?;
        let script = work::write_scripts(&setup.folder)?;
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            errands: Mutex::default(),
            listeners: Mutex::default(),
            store,
            setup,
        });
        let own = shared.clone();
        let hear = Box::new(move |id, said| hear(&own, id, said));
        let hub = Arc::new(Hub::open(shared.setup.signs.as_deref(), &shared.store.copies, hear)?);
        let mut link = Self { shared, hub: Some(hub.clone()), threads: Vec::new() };
        for n in 0..work::READERS {
            let own = link.shared.clone();
            link.thread(&format!("scene pictures {n}"), move || work::read(&own))?;
        }
        let own = link.shared.clone();
        link.thread("scene files", move || work::watch(&own))?;
        let own = link.shared.clone();
        link.thread("scene maker", move || work::make(&own, &hub, &script))?;
        Ok(link)
    }

    fn thread(&mut self, name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
        self.threads.push(std::thread::Builder::new().name(name.to_owned()).spawn(work)?);
        Ok(())
    }

    /// Called, from a thread of the link, each time a picture is here or will not come.
    pub fn on_arrival(&self, listener: impl Fn() + Send + Sync + 'static) {
        self.shared.listeners.lock().unwrap_or_else(PoisonError::into_inner).push(Arc::new(listener));
    }

    /// Another number: a scene was changed or a better picture is ready. What is on screen is drawn again.
    pub fn round(&self) -> u64 {
        self.shared.lock().round
    }

    /// The scenes of the project. The 3D program he works in tells about changes in these, and in no other file.
    pub fn follow(&self, project: &Project) {
        let scenes = project.media().filter(|m| m.scene.is_some());
        let mut files: Vec<Arc<Path>> = scenes.map(|m| Path::new(&m.path).into()).collect();
        files.sort();
        files.dedup();
        let mut state = self.shared.lock();
        for file in &files {
            state.sources.entry(file.clone()).or_default();
        }
        drop(state);
        self.shared.changed.notify_all();
        if let Some(hub) = &self.hub {
            hub.watch(files.iter().map(|f| f.to_string_lossy().into_owned()).collect());
        }
    }

    /// The picture if it is here. If not it is made before everything else; ask again. `frame` counts from 0.
    pub(crate) fn peek(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, SceneFault>> {
        self.look_at(item, frame, true)
    }

    pub(crate) fn look_at(
        &self,
        item: &MediaItem,
        frame: Frame,
        is_first: bool,
    ) -> Option<Result<Arc<Picture>, SceneFault>> {
        let wish = wish_of(item, frame, None)?;
        let mut state = self.shared.lock();
        state.know(&wish);
        if let Some(picture) = state.found(&wish) {
            return Some(Ok(picture));
        }
        if let Some(fault) = state.fault(&wish) {
            return Some(Err(fault));
        }
        if if is_first { state.wishes.front() == Some(&wish) } else { state.wishes.contains(&wish) } {
            return None;
        }
        if is_first {
            state.wishes.retain(|w| *w != wish);
            state.wishes.push_front(wish);
        } else {
            state.wishes.push_back(wish);
        }
        self.shared.changed.notify_all();
        None
    }

    /// What will soon be asked for, in that order. Takes the place of what was wished before.
    pub(crate) fn prepare(&self, wants: &[(Arc<MediaItem>, Frame)]) {
        let wishes: Vec<_> = wants.iter().filter_map(|(item, frame)| wish_of(item, *frame, None)).collect();
        let mut state = self.shared.lock();
        wishes.iter().for_each(|w| state.know(w));
        state.wishes = wishes.into();
        drop(state);
        self.shared.changed.notify_all();
    }

    /// The finished picture of exactly this state, however long it takes. Not for the thread of the window.
    pub(crate) fn get(&self, item: &MediaItem, frame: Frame, pin: &Arc<str>) -> Result<Arc<Picture>, SceneFault> {
        let wish = wish_of(item, frame, Some(pin.clone())).ok_or(SceneFault::Canceled)?;
        let mut state = self.shared.lock();
        state.know(&wish);
        let interrupts = state.interrupts;
        state.urgent.push(wish.clone());
        self.shared.changed.notify_all();
        let answer = loop {
            if let Some(picture) = state.found(&wish) {
                break Ok(picture);
            }
            if let Some(fault) = state.fault(&wish) {
                break Err(fault);
            }
            if state.is_closing || state.interrupts != interrupts {
                break Err(SceneFault::Canceled);
            }
            state = self.shared.wait(state, Duration::from_secs(1));
        };
        if let Some(at) = state.urgent.iter().position(|w| *w == wish) {
            state.urgent.remove(at);
        }
        answer
    }

    /// Holds on to the file as it is now, so a film does not get two versions of it.
    pub(crate) fn pin(&self, file: &Arc<Path>) -> Result<Arc<str>, SceneFault> {
        let mut state = self.shared.lock();
        state.sources.entry(file.clone()).or_default();
        self.shared.changed.notify_all();
        loop {
            if state.is_closing {
                return Err(SceneFault::Canceled);
            }
            if state.sources.get(file).is_some_and(|s| s.is_looked) {
                break;
            }
            state = self.shared.wait(state, Duration::from_secs(1));
        }
        if let Some((pinned, count)) = state.pins.get_mut(file) {
            *count += 1;
            return Ok(pinned.clone());
        }
        let now = state.sources.get(file).and_then(Source::now).cloned();
        let now = now.ok_or_else(|| SceneFault::Missing(file.display().to_string()))?;
        state.pins.insert(file.clone(), (now.clone(), 1));
        Ok(now)
    }

    pub(crate) fn unpin(&self, file: &Path) {
        let mut state = self.shared.lock();
        let Some((_, count)) = state.pins.get_mut(file) else { return };
        *count -= 1;
        if *count > 0 {
            return;
        }
        if let Some((old, _)) = state.pins.remove(file) {
            let source = state.sources.get(file);
            let is_used = source.is_some_and(|s| s.now() == Some(&old) || s.disk.as_ref() == Some(&old));
            if !is_used && !old.starts_with('d') {
                state.forget_state(file, &old);
                self.shared.store.drop_state(file, &old);
            }
        }
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Which of these are not on the disk yet as finals. Asks the disk, so not on the thread of the window.
    pub fn not_made(&self, runs: &[SceneRun]) -> Vec<SceneRun> {
        let mut left = Vec::new();
        for run in runs {
            let Some(now) = self.state_of(&run.file) else {
                left.push(run.clone());
                continue;
            };
            let frames = run.frames.iter().copied();
            let frames: Vec<_> = frames.filter(|f| !self.is_made(run, &final_shot(run, &now, *f))).collect();
            if !frames.is_empty() {
                left.push(SceneRun { frames, ..run.clone() });
            }
        }
        left
    }

    /// It is on the disk with all that is wanted of it. One that was just made can not be had with more.
    fn is_made(&self, run: &SceneRun, shot: &Shot) -> bool {
        let path = self.shared.store.path(shot);
        path.is_file() && (holds(&path, &run.passes) || self.shared.lock().fresh.contains(shot))
    }

    /// Makes these ready as they will be in the film, whenever nothing else is asked for. The viewer goes over to them
    /// one by one. Takes the place of what was asked for before. Asks the disk, so not on the thread of the window.
    pub fn make_finals(&self, runs: &[SceneRun]) {
        self.shared.store.tidy_up();
        let mut shots = Vec::new();
        for run in self.not_made(runs) {
            let now = self.state_of(&run.file).unwrap_or_else(|| "none".into());
            shots.extend(run.frames.iter().map(|f| final_shot(&run, &now, *f)));
        }
        let mut state = self.shared.lock();
        for run in runs {
            state.passes.entry((run.file.clone(), run.view.clone())).or_default().extend(&run.passes);
        }
        state.finals = shots.into();
        (state.finals_done, state.finals_failed) = (0, 0);
        drop(state);
        self.shared.changed.notify_all();
    }

    pub fn finals(&self) -> FinalsState {
        let state = self.shared.lock();
        FinalsState { waiting: state.finals.len(), done: state.finals_done, failed: state.finals_failed }
    }

    /// Those that were to be made ready wait no longer. What a film waits for goes on.
    pub fn drop_finals(&self) {
        self.shared.lock().finals.clear();
    }

    /// Stops at once, also in the middle of a picture. Whoever waits for one is told so.
    pub fn interrupt(&self) {
        let mut state = self.shared.lock();
        state.interrupts += 1;
        state.finals.clear();
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Forgets what went wrong and tries again: he has put it right, or installed the program.
    pub fn retry(&self) {
        let mut state = self.shared.lock();
        state.no_program = None;
        state.faults.clear();
        state.crashes.clear();
        state.never.clear();
        state.round += 1;
        drop(state);
        self.shared.tell();
    }

    /// The 3D program is at something, so a question must wait for its turn.
    pub fn is_busy(&self) -> bool {
        self.shared.lock().making.is_some() || !self.shared.errands().is_empty()
    }

    /// The scenes in a file. Waits for the 3D program, so not on the thread of the window.
    pub fn look_into(&self, file: &Path) -> Result<Vec<SceneFacts>, SceneFault> {
        let answer = self.ask(file, serde_json::json!({ "do": "scenes" }))?;
        SceneFacts::all_of(answer)
    }

    /// Where the camera and the empties of a scene are in each of its frames. Waits, as `look_into`.
    pub fn tracks(&self, item: &MediaItem) -> Result<Tracks, SceneFault> {
        let (Some(source), Some(fps)) = (&item.scene, item.facts.fps) else {
            return Err(SceneFault::NoScene(item.path.clone()));
        };
        let last = source.first + (fps.frame_at(item.facts.seconds).0 - 1).max(0);
        let ask = serde_json::json!({
            "do": "tracks", "scene": source.scene, "camera": source.camera, "first": source.first, "last": last,
        });
        Tracks::of(self.ask(Path::new(&item.path), ask)?)
    }

    fn ask(&self, file: &Path, ask: Value) -> Result<Value, SceneFault> {
        let (answer, answered) = std::sync::mpsc::channel();
        self.shared.lock().sources.entry(file.into()).or_default();
        self.shared.errands().push(Errand { file: file.into(), ask, answer });
        self.shared.changed.notify_all();
        answered.recv().unwrap_or(Err(SceneFault::Canceled))
    }

    /// Waits until the disk has been asked about it, which is soon.
    fn state_of(&self, file: &Arc<Path>) -> Option<Arc<str>> {
        let pin = self.pin(file).ok()?;
        self.unpin(file);
        Some(pin)
    }
}

impl Drop for SceneLink {
    fn drop(&mut self) {
        self.shared.lock().is_closing = true;
        self.shared.changed.notify_all();
        self.shared.errands().clear();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        self.hub = None;
    }
}

impl State {
    /// From now on the file is looked after, and this pass comes along whenever the scene is made.
    fn know(&mut self, wish: &Wish) {
        if !self.sources.contains_key(&wish.file) {
            self.sources.insert(wish.file.clone(), Source::default());
        }
        self.passes.entry((wish.file.clone(), wish.view.clone())).or_default().insert(wish.pass);
    }
}

fn wish_of(item: &MediaItem, frame: Frame, strict: Option<Arc<str>>) -> Option<Wish> {
    let source: &SceneSource = item.scene.as_ref()?;
    let (file, frame) = (Path::new(&item.path).into(), source.first + frame.0);
    Some(Wish { file, view: View::of(source), pass: source.pass, frame, strict })
}

fn final_shot(run: &SceneRun, state: &Arc<str>, frame: i64) -> Shot {
    Shot { file: run.file.clone(), state: state.clone(), view: run.view.clone(), frame, quality: Quality::Final }
}

/// From a program he works in.
fn hear(shared: &Shared, id: u64, said: Option<Said>) {
    let mut state = shared.lock();
    match said {
        Some(Said::Hello { path, .. }) => {
            // The same version as he works in can open all he saves.
            if let Some(path) = path.filter(|p| p.is_file()) {
                state.told_program = Some(path);
                state.no_program = None;
                state.round += 1;
            }
        }
        Some(Said::Changed { file, state: new }) => {
            // Its name becomes part of a path: it is what the add-on makes and nothing else.
            let is_ours = new.starts_with('e') && new.bytes().all(|b| b.is_ascii_hexdigit());
            if !is_ours || !shared.store.copy(&new).is_file() {
                log::warn!("an open scene has changed, but its copy is not here: {}", file.display());
                return;
            }
            shared.moved_on(&mut state, &file, |s| s.live = Some((new.into(), id)));
        }
        Some(Said::Saved { file, state: same }) => {
            let disk = crate::store::state_on_disk(&file).map(Arc::<str>::from);
            let live = state.sources.get(&*file).and_then(|s| s.live.clone()).map(|(live, _)| live);
            if let (Some(live), Some(disk)) = (live.filter(|l| Some(&**l) == same.as_deref()), &disk)
                && !state.is_pinned(&file, &live)
            {
                shared.store.becomes(&file, &live, disk);
            }
            shared.moved_on(&mut state, &file, |s| (s.disk, s.live) = (disk, None));
        }
        Some(Said::Left { file }) => shared.moved_on(&mut state, &file, |s| s.live = None),
        Some(Said::Done { .. } | Said::Failed { .. }) => {}
        None => {
            let ended = |s: &Source| s.live.as_ref().is_some_and(|(_, from)| *from == id);
            let files: Vec<_> = state.sources.iter().filter(|(_, s)| ended(s)).map(|(f, _)| f.clone()).collect();
            for file in files {
                shared.moved_on(&mut state, &file, |s| s.live = None);
            }
        }
    }
    drop(state);
    shared.tell();
}
