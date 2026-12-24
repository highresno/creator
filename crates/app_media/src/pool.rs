//! Pictures from many files for the whole app: a cache, readers that are kept open, and threads that read ahead.

use crate::copies::LightCopies;
use crate::details::{Details, look_into};
use crate::error::MediaError;
use crate::picture::Picture;
use crate::reader::PictureReader;
use crate::still::read_still;
use app_project::MediaKind;
use app_time::Frame;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// Places in one file that are read at the same time, for a film that is on screen more than once.
const READERS_EACH: usize = 3;
/// Files that are kept open.
const FILES_OPEN: usize = 24;
const WORKERS: usize = 2;
/// Of the pictures decoded on the way to the wanted one, so many are kept: he may well step back.
const KEPT_ON_THE_WAY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Purpose {
    /// The light copy when there is one, and the picture before when one is broken.
    Watch,
    /// Always the original, and an error when anything is wrong with it.
    Export,
}

/// A picture somebody wants. `frame` counts in the file's own rate (`MediaFacts::fps`); a still picture has only 0.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Want {
    pub path: Arc<Path>,
    pub frame: Frame,
    pub purpose: Purpose,
}

type Answer = Result<Arc<Picture>, MediaError>;

/// One for the whole app. Can be asked from any thread.
pub struct MediaPool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

struct Shared {
    state: Mutex<State>,
    /// There are new wishes, or a reader came free.
    changed: Condvar,
    copies: Option<Arc<LightCopies>>,
    most_bytes: usize,
}

#[derive(Default)]
struct State {
    cache: HashMap<Want, Kept>,
    bytes: usize,
    clock: u64,
    wishes: VecDeque<Want>,
    /// Being read right now.
    busy: HashSet<Want>,
    files: HashMap<(Arc<Path>, Purpose), OpenFile>,
    closing: bool,
}

struct Kept {
    answer: Answer,
    used: u64,
}

#[derive(Default)]
struct OpenFile {
    /// When it was opened. What a reader brings home to a file that was forgotten meanwhile is not kept.
    born: u64,
    details: Option<Arc<Details>>,
    /// What the readers read: the film itself or its light copy.
    source: PathBuf,
    idle: Vec<PictureReader>,
    /// How many are out reading.
    out: usize,
    used: u64,
}

impl MediaPool {
    /// `most_bytes` is the memory for decoded pictures. Without `copies` the viewer reads the originals too.
    pub fn new(most_bytes: usize, copies: Option<Arc<LightCopies>>) -> Result<Self, MediaError> {
        let shared = Arc::new(Shared { state: Mutex::default(), changed: Condvar::new(), copies, most_bytes });
        let mut pool = Self { shared, workers: Vec::new() };
        for n in 0..WORKERS {
            let own = pool.shared.clone();
            let worker = std::thread::Builder::new().name(format!("pictures {n}")).spawn(move || own.work());
            pool.workers.push(worker.map_err(|e| MediaError::Disk(format!("a thread for pictures: {e}")))?);
        }
        Ok(pool)
    }

    /// The picture if it is here already. If not it is fetched before everything else; ask again.
    pub fn peek(&self, want: &Want) -> Option<Answer> {
        let mut state = self.shared.lock();
        let answer = state.kept(want);
        if answer.is_none() && !state.busy.contains(want) {
            state.wishes.retain(|w| w != want);
            state.wishes.push_front(want.clone());
            self.shared.changed.notify_all();
        }
        answer
    }

    /// The picture, however long it takes. Not for the thread that draws the window.
    pub fn get(&self, want: &Want) -> Answer {
        self.shared.get(want)
    }

    /// What will soon be asked for, in that order. Takes the place of what was wished before.
    pub fn prepare(&self, wants: impl IntoIterator<Item = Want>) {
        let mut state = self.shared.lock();
        let wishes = wants.into_iter().filter(|w| !state.cache.contains_key(w)).collect();
        state.wishes = wishes;
        self.shared.changed.notify_all();
    }

    /// Lets go of a file: it was changed or replaced, or could not be read and is back.
    pub fn forget(&self, path: &Path) {
        let mut state = self.shared.lock();
        state.files.retain(|(p, _), _| **p != *path);
        state.cache.retain(|w, _| *w.path != *path);
        state.bytes = state.cache.values().map(Kept::bytes).sum();
        drop(state);
        if let Some(copies) = &self.shared.copies {
            copies.forget(path);
        }
    }
}

impl Drop for MediaPool {
    fn drop(&mut self) {
        self.shared.lock().closing = true;
        self.shared.changed.notify_all();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

impl Kept {
    fn bytes(&self) -> usize {
        self.answer.as_ref().map_or(0, |p| p.bytes())
    }
}

impl State {
    fn kept(&mut self, want: &Want) -> Option<Answer> {
        self.clock += 1;
        let kept = self.cache.get_mut(want)?;
        kept.used = self.clock;
        Some(kept.answer.clone())
    }

    fn keep(&mut self, want: Want, answer: Answer, most_bytes: usize) {
        self.clock += 1;
        let kept = Kept { answer, used: self.clock };
        self.bytes += kept.bytes();
        if let Some(old) = self.cache.insert(want, kept) {
            self.bytes -= old.bytes();
        }
        while self.bytes > most_bytes && self.cache.len() > 1 {
            let oldest = self.cache.iter().min_by_key(|(_, k)| k.used).map(|(w, _)| w.clone());
            if let Some(old) = oldest.and_then(|w| self.cache.remove(&w)) {
                self.bytes -= old.bytes();
            }
        }
    }
}

/// What it takes to read one picture, worked out while the state is locked.
struct Job {
    details: Option<Arc<Details>>,
    source: PathBuf,
    reader: Option<PictureReader>,
    born: u64,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, want: &Want) -> Answer {
        let mut state = self.lock();
        loop {
            if let Some(answer) = state.kept(want) {
                return answer;
            }
            if let Some(job) = self.begin(&mut state, want) {
                drop(state);
                return self.read(want, job);
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn work(&self) {
        let mut state = self.lock();
        loop {
            if state.closing {
                return;
            }
            // The first wish that can be read now. One that waits for a reader does not hold up the others.
            let mut wishes = std::mem::take(&mut state.wishes);
            wishes.retain(|w| !state.cache.contains_key(w));
            let mut found = None;
            for want in wishes {
                if found.is_none()
                    && let Some(job) = self.begin(&mut state, &want)
                {
                    found = Some((want, job));
                } else {
                    state.wishes.push_back(want);
                }
            }
            if let Some((want, job)) = found {
                drop(state);
                let _ = self.read(&want, job);
                state = self.lock();
            } else {
                state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    /// Takes the reader that comes there soonest. `None`: somebody reads this already, or is on the way there.
    fn begin(&self, state: &mut State, want: &Want) -> Option<Job> {
        let on_the_way = state.busy.iter().any(|b| {
            b.path == want.path && b.purpose == want.purpose && (0..READERS_NEAR).contains(&(want.frame.0 - b.frame.0))
        });
        if on_the_way {
            return None;
        }
        let light = match want.purpose {
            Purpose::Watch => self.copies.as_ref().and_then(|c| c.ready(&want.path)),
            Purpose::Export => None,
        };
        let source = light.unwrap_or_else(|| want.path.to_path_buf());
        state.clock += 1;
        let clock = state.clock;
        close_oldest(&mut state.files);
        let file = state
            .files
            .entry((want.path.clone(), want.purpose))
            .or_insert_with(|| OpenFile { born: clock, ..OpenFile::default() });
        file.used = clock;
        if file.source != source {
            // The light copy came: go over to it. What is decoded already stays good.
            file.idle.clear();
            file.source.clone_from(&source);
        }
        let near = file.idle.iter().position(|r| r.is_near(want.frame));
        let place = near.or((file.idle.len() + file.out >= READERS_EACH && !file.idle.is_empty()).then_some(0));
        if place.is_none() && file.out >= READERS_EACH {
            return None;
        }
        file.out += 1;
        let reader = place.map(|i| file.idle.remove(i));
        let (details, born) = (file.details.clone(), file.born);
        state.busy.insert(want.clone());
        Some(Job { details, source, reader, born })
    }

    fn read(&self, want: &Want, mut job: Job) -> Answer {
        let mut passed = VecDeque::new();
        let answer = self.read_file(want, &mut job, &mut passed);

        let mut guard = self.lock();
        let state = &mut *guard;
        state.busy.remove(want);
        let file = state.files.get_mut(&(want.path.clone(), want.purpose));
        if let Some(file) = file.filter(|f| f.born == job.born) {
            file.out = file.out.saturating_sub(1);
            file.details = job.details;
            if file.source == job.source {
                file.idle.extend(job.reader);
            }
            for (frame, picture) in passed {
                state.keep(Want { frame, ..want.clone() }, Ok(picture), self.most_bytes);
            }
            state.keep(want.clone(), answer.clone(), self.most_bytes);
        }
        drop(guard);
        self.changed.notify_all();
        answer
    }

    fn read_file(&self, want: &Want, job: &mut Job, passed: &mut VecDeque<(Frame, Arc<Picture>)>) -> Answer {
        let details = match &job.details {
            Some(details) => details.clone(),
            None => {
                let details = Arc::new(look_into(&want.path)?);
                if let (Purpose::Watch, Some(copies), MediaKind::Video) =
                    (want.purpose, &self.copies, details.facts.kind)
                {
                    copies.want(&want.path);
                }
                job.details.insert(details).clone()
            }
        };
        let (Some(facts), Some(fps)) = (&details.picture, details.facts.fps) else {
            return read_still(&want.path).map(Arc::new);
        };
        let reader = match &mut job.reader {
            Some(reader) => reader,
            none => {
                let reader = PictureReader::open(&job.source, fps)?;
                let reader = if want.purpose == Purpose::Export { reader.strict() } else { reader };
                let is_copy = *job.source != *want.path;
                none.insert(if is_copy { reader.coded_as(facts.coding) } else { reader })
            }
        };
        let frame = Frame(want.frame.0.clamp(0, (facts.frames - 1).max(0)));
        reader.picture_with(frame, |frame, picture| {
            passed.push_back((frame, picture.clone()));
            if passed.len() > KEPT_ON_THE_WAY {
                passed.pop_front();
            }
        })
    }
}

/// A picture so little ahead of one that is being read comes from the same reader next.
const READERS_NEAR: i64 = 3;

fn close_oldest(files: &mut HashMap<(Arc<Path>, Purpose), OpenFile>) {
    while files.len() >= FILES_OPEN {
        let idle = files.iter().filter(|(_, f)| f.out == 0).min_by_key(|(_, f)| f.used);
        let Some(oldest) = idle.map(|(key, _)| key.clone()) else { return };
        files.remove(&oldest);
    }
}
