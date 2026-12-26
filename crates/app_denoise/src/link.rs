//! The thread that makes clean copies while the card has nothing better to do.

use crate::state::{Known, PIECE, State, Want, Way, wants};
use app_frames::{FileMark, FrameStore, KeyMaker};
use app_media::{FilmColor, FilmKind, FilmSpec, FilmWriter, MediaPool, Squeeze, copy_size, files_of, look_into};
use app_project::{CompId, MediaItem, Project};
use app_render::{CLEANED, CleanAsk, Files, Gpu, Renderer, STACK};
use app_time::Frame;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Raise it when the files themselves are written another way.
const WRITTEN: u32 = 1;
/// The ending of a file, which is also its kind on the shelf.
const KIND: &str = "mov";
/// Something he still tries out is not made: only what has stood so long.
const STANDS: Duration = Duration::from_secs(2);
/// With nothing to do for so long the graphics card has its memory back.
const REST: Duration = Duration::from_secs(10);
/// After so many pieces the oldest go, when there is no room. In HD that is some 2 GB.
const TIDY: u32 = 40;
/// So often it is seen if there is room again.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
/// So much of the drive is left to everything else he does.
const LEFT_FREE: u64 = 20 << 30;
/// How long the app waits for the thread to end when it closes.
const PATIENCE: Duration = Duration::from_secs(5);

/// Where they lie, and how much of the disk they may take.
#[derive(Debug, Clone)]
pub struct CleanSetup {
    /// It holds nothing else.
    pub folder: PathBuf,
    pub most_bytes: u64,
}

/// The one thing the app has of clean copies. Nobody ever waits for it.
pub struct CleanLink {
    shared: Arc<Shared>,
    keeper: Option<JoinHandle<()>>,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    store: FrameStore,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>, time: Duration) -> MutexGuard<'a, State> {
        self.changed.wait_timeout(state, time).unwrap_or_else(PoisonError::into_inner).0
    }
}

impl CleanLink {
    pub fn start(setup: CleanSetup, gpu: Gpu, pool: Arc<MediaPool>) -> std::io::Result<Self> {
        let state = State {
            wants: Vec::new(),
            known: HashMap::new(),
            hold: false,
            media_round: 0,
            since: Instant::now(),
            is_full: false,
            is_closing: false,
        };
        let folder = setup.folder.clone();
        let store = FrameStore::new(setup.folder, Some(setup.most_bytes));
        let shared = Arc::new(Shared { state: Mutex::new(state), changed: Condvar::new(), store });
        let own = shared.clone();
        let (files, renderer) = (Files::to_export(pool.clone()), None);
        let work = move || Keeper { shared: own, gpu, files, pool, folder, renderer }.work();
        let keeper = std::thread::Builder::new().name("clean copies".to_owned()).stack_size(STACK).spawn(work)?;
        Ok(Self { shared, keeper: Some(keeper) })
    }

    /// The films of the project that are cleaned, and where he looks. `hold`: the card is needed for something else just
    /// now. Another `media_round` = the films may have changed.
    pub fn follow(&self, project: &Project, at: Option<(CompId, Frame)>, hold: bool, media_round: u64) {
        let wants = wants(project, at);
        let mut state = self.shared.lock();
        if state.media_round != media_round {
            state.media_round = media_round;
            state.known.clear();
        }
        if state.wants != wants {
            state.since = Instant::now();
        }
        (state.wants, state.hold) = (wants, hold);
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Only that the card is needed: he drags something, and the project is not what it will be.
    pub fn hold(&self) {
        self.shared.lock().hold = true;
    }

    /// Everything that is wanted is made, or can not be.
    pub fn is_done(&self) -> bool {
        let state = self.shared.lock();
        state.unknown().is_none() && state.next().is_none()
    }

    /// The film a clean picture is in, and which frame of it.
    pub(crate) fn place(&self, ask: &CleanAsk<'_>) -> Option<(PathBuf, Frame)> {
        self.shared.lock().place(&Way::new(ask.item, ask.cleaning), ask.frame.0)
    }

    /// The same for all the ways this film is cleaned in now.
    pub(crate) fn places(&self, item: &MediaItem, frame: Frame) -> Vec<(PathBuf, Frame)> {
        let state = self.shared.lock();
        let ways: HashSet<&Way> = state.wants.iter().map(|want| &want.way).filter(|w| w.path == item.path).collect();
        ways.into_iter().filter_map(|way| state.place(way, frame.0)).collect()
    }

    /// It is gone or broken, and is made again.
    pub(crate) fn lost(&self, ask: &CleanAsk<'_>) {
        let mut state = self.shared.lock();
        if let Some(known) = state.known.get_mut(&Way::new(ask.item, ask.cleaning)) {
            known.made.remove(&(ask.frame.0.div_euclid(PIECE) * PIECE));
        }
        drop(state);
        self.shared.changed.notify_all();
    }
}

impl Drop for CleanLink {
    fn drop(&mut self) {
        self.shared.lock().is_closing = true;
        self.shared.changed.notify_all();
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
    gpu: Gpu,
    files: Files,
    pool: Arc<MediaPool>,
    folder: PathBuf,
    /// Only while there is something to do: it has many pictures in the memory of the card.
    renderer: Option<Renderer>,
}

/// What became of a piece.
enum Made {
    Film(PathBuf),
    /// Nobody wants it any more.
    Left,
    Failed(String),
}

impl Keeper {
    fn work(mut self) {
        if let Err(why) = self.shared.store.clear_parts() {
            log::warn!("half clean copies stay: {why}");
        }
        self.tidy();
        let (mut last_work, mut last_tidy, mut pieces) = (Instant::now(), Instant::now(), 0);
        loop {
            let state = self.shared.lock();
            if state.is_closing {
                return;
            }
            if let Some(want) = state.unknown() {
                let round = state.media_round;
                drop(state);
                let known = self.look_up(&want);
                let mut state = self.shared.lock();
                if state.media_round == round {
                    state.known.insert(want.way, known);
                }
                continue;
            }
            if state.is_full && last_tidy.elapsed() >= LOOK_AGAIN {
                drop(state);
                self.tidy();
                last_tidy = Instant::now();
                continue;
            }
            let stands = state.since.elapsed();
            let next = if state.hold || state.is_full || stands < STANDS { None } else { state.next() };
            if let Some((want, start)) = next {
                let key = state.known.get(&want.way).and_then(|known| known.key.clone()).unwrap_or_default();
                drop(state);
                let made = self.make(&want, start, &key);
                self.keep(&want.way, start, made);
                (last_work, pieces) = (Instant::now(), pieces + 1);
                if pieces % TIDY == 0 || !self.has_space() {
                    self.tidy();
                    last_tidy = Instant::now();
                }
                continue;
            }
            if self.renderer.is_some() && last_work.elapsed() > REST {
                drop(state);
                self.renderer = None;
                self.tidy();
                continue;
            }
            let time = if self.renderer.is_some() { REST } else { LOOK_AGAIN };
            let time = STANDS.checked_sub(stands).map_or(time, |left| left.min(time));
            // A little longer, so that it is over then.
            drop(self.shared.wait(state, time + Duration::from_millis(10)));
        }
    }

    /// Asks the disk what there is of it.
    fn look_up(&self, want: &Want) -> Known {
        let path = PathBuf::from(&want.item.path);
        // A clean copy has no room for what is see-through. Such a film is seldom filmed.
        let has_alpha = |d: app_media::Details| d.picture.is_none_or(|p| p.alpha);
        let is_whole = look_into(&path).map(has_alpha).is_ok_and(|alpha| !alpha);
        let Some(mark) = FileMark::of_all(&files_of(&path)).ok().filter(|_| is_whole) else {
            return Known::default();
        };
        let c = want.cleaning;
        let size = copy_size(want.item.facts.size).map(i64::from);
        let key =
            KeyMaker::new("denoise", CLEANED).whole(i64::from(WRITTEN)).whole(size[0]).whole(size[1]).whole(PIECE);
        let key = key.file(&mark).number(c.strength).number(c.color).number(c.detail).whole(c.frames).done();
        let shelf = self.shared.store.shelf(&key);
        shelf.used();
        let frames = shelf.frames(KIND).inspect_err(|e| log::warn!("clean copies: {e}")).unwrap_or_default();
        let place = |frame| Some((frame, shelf.place(frame, KIND).ok()?));
        Known { key: Some(key), made: frames.into_iter().filter_map(place).collect(), broken: BTreeSet::new() }
    }

    /// The drive has room for more than this. When that is not known, it has.
    fn has_space(&self) -> bool {
        app_browse::free_on(&self.folder).is_none_or(|free| free > LEFT_FREE)
    }

    fn keep(&self, way: &Way, start: i64, made: Made) {
        let mut state = self.shared.lock();
        let Some(known) = state.known.get_mut(way) else { return };
        match made {
            Made::Film(path) => {
                // One that was broken may have lain there.
                self.pool.forget(&path);
                known.made.insert(start, path);
            }
            Made::Failed(why) => {
                log::warn!("no clean copy of {} from frame {start}: {why}", way.path);
                known.broken.insert(start);
            }
            Made::Left => {}
        }
    }

    /// Waits while the card is needed. Not when it is not wanted any more.
    fn may_go_on(&mut self, way: &Way, start: i64) -> bool {
        let shared = self.shared.clone();
        let (mut state, began) = (shared.lock(), Instant::now());
        loop {
            if state.is_closing || !state.is_wanted(way, start) || !state.known.contains_key(way) {
                return false;
            }
            if !state.hold {
                return true;
            }
            if began.elapsed() > REST {
                // What plays has use for the memory of the card.
                self.renderer = None;
            }
            state = shared.wait(state, REST);
        }
    }

    fn make(&mut self, want: &Want, start: i64, key: &str) -> Made {
        self.written(want, start, key).unwrap_or_else(Made::Failed)
    }

    fn written(&mut self, want: &Want, start: i64, key: &str) -> Result<Made, String> {
        let item = &want.item;
        let (Some(fps), Some(last)) = (item.facts.fps, item.frame_at(f64::MAX)) else { return Ok(Made::Left) };
        let place = self.shared.store.shelf(key).place(start, KIND).map_err(|e| e.to_string())?;
        // It is only played, so it need not be larger than a light copy: when he stands still he sees the film itself.
        // The colour is only a label: it is read with the profile of its film.
        let (kind, color) = (FilmKind::Prores422Hq, FilmColor::Rec709);
        let (squeeze, size) = (Squeeze::default(), copy_size(item.facts.size));
        let spec = FilmSpec { size, fps, kind, alpha: false, color, sound: None, squeeze, deep: true };
        let mut film = FilmWriter::create(&place, &spec, true).map_err(|e| e.to_string())?;
        for frame in start..=last.0.min(start + PIECE - 1) {
            if !self.may_go_on(&want.way, start) {
                return Ok(Made::Left);
            }
            let renderer = self.renderer.get_or_insert_with(|| Renderer::new(self.gpu.clone()));
            let picture = renderer.clean_frame(&self.files, (item, Frame(frame)), want.cleaning, spec.size);
            film.push(&picture.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        film.finish().map(Made::Film).map_err(|e| e.to_string())
    }

    /// Lets the oldest go, but none of those that are used now.
    fn tidy(&self) {
        let mut state = self.shared.lock();
        let State { wants, known, .. } = &mut *state;
        known.retain(|way, _| wants.iter().any(|want| want.way == *way));
        let kept = known.values().filter_map(|known| known.key.clone()).collect();
        drop(state);
        let has_room = self.shared.store.tidy(&kept).unwrap_or_else(|why| {
            log::warn!("old clean copies could not be cleared: {why}");
            false
        });
        self.shared.lock().is_full = !has_room || !self.has_space();
    }
}
