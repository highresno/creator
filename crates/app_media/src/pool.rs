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
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Places in one file that are read at the same time, for a film that is on screen more than once.
const READERS_EACH: usize = 3;
/// Files that something is remembered about.
const FILES_KNOWN: usize = 24;
/// A film nobody has looked at for so long is closed: a reader has many pictures in memory.
const OPEN_FOR: Duration = Duration::from_secs(20);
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

/// One for the whole app. Can be asked from any thread. Dropping it waits for the pictures that are being read.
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
    /// Told each time a picture is here.
    listeners: Mutex<Vec<Listener>>,
}

type Listener = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct State {
    cache: HashMap<Want, Kept>,
    bytes: usize,
    clock: u64,
    wishes: VecDeque<(Want, Keep)>,
    /// Being read right now.
    busy: HashSet<Want>,
    files: HashMap<(Arc<Path>, Purpose), OpenFile>,
    closing: bool,
}

struct Kept {
    answer: Answer,
    used: u64,
}

struct Idle {
    reader: PictureReader,
    since: Instant,
}

#[derive(Default)]
struct OpenFile {
    /// When it was opened. What a reader brings home to a file that was forgotten meanwhile is not kept.
    born: u64,
    details: Option<Arc<Details>>,
    /// What the readers read: the film itself or its light copy.
    source: PathBuf,
    idle: Vec<Idle>,
    /// How many are out reading.
    out: usize,
    used: u64,
}

impl MediaPool {
    /// `most_bytes` is the memory for decoded pictures. The readers that are kept open may take as much again. Without `copies` the viewer reads the originals too.
    pub fn new(most_bytes: usize, copies: Option<Arc<LightCopies>>) -> Result<Self, MediaError> {
        let shared = Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            copies,
            most_bytes,
            listeners: Mutex::default(),
        };
        let shared = Arc::new(shared);
        let mut pool = Self { shared, workers: Vec::new() };
        for n in 0..WORKERS {
            let own = pool.shared.clone();
            pool.workers.push(crate::thread(&format!("pictures {n}"), move || own.work())?);
        }
        Ok(pool)
    }

    /// The picture if it is here already. If not it is fetched before everything else; ask again.
    pub fn peek(&self, want: &Want) -> Option<Answer> {
        self.wish(want, Keep::Whole)
    }

    /// The same for a list, where each film shows one picture: those before it are not kept for stepping back.
    pub fn peek_one(&self, want: &Want) -> Option<Answer> {
        self.wish(want, Keep::One)
    }

    fn wish(&self, want: &Want, keep: Keep) -> Option<Answer> {
        let mut state = self.shared.lock();
        let answer = state.kept(want);
        if answer.is_none() && !state.busy.contains(want) {
            state.wishes.retain(|(w, _)| w != want);
            state.wishes.push_front((want.clone(), keep));
            self.shared.changed.notify_all();
        }
        answer
    }

    /// Called, from the thread that read it, each time a picture is here: what is on screen can be drawn again.
    pub fn on_arrival(&self, listener: impl Fn() + Send + Sync + 'static) {
        self.shared.listeners().push(Arc::new(listener));
    }

    /// The picture, however long it takes. Not for the thread that draws the window.
    pub fn get(&self, want: &Want) -> Answer {
        self.shared.get(want, Keep::Whole)
    }

    /// The same for one who makes something small of it. The whole picture is not kept: a list of films would take the
    /// room of those he works on.
    pub(crate) fn glance(&self, want: &Want) -> Answer {
        self.shared.get(want, Keep::Nothing)
    }

    /// What will soon be asked for, in that order. Takes the place of what was wished before.
    pub fn prepare(&self, wants: impl IntoIterator<Item = Want>) {
        let mut state = self.shared.lock();
        let wishes = wants.into_iter().filter(|w| !state.cache.contains_key(w)).map(|w| (w, Keep::Whole)).collect();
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

impl State {
    /// Closes the readers that were not used for longest, until the rest fits.
    fn close_readers(&mut self, most_bytes: usize) {
        let now = Instant::now();
        let mut all: Vec<(Instant, usize)> = Vec::new();
        for file in self.files.values_mut() {
            file.idle.retain(|i| now.duration_since(i.since) < OPEN_FOR);
            all.extend(file.idle.iter().map(|i| (i.since, i.reader.memory())));
        }
        all.sort_by(|a, b| b.cmp(a));
        let mut sum = 0;
        let fits = |(_, bytes): &&(Instant, usize)| {
            sum += bytes;
            sum <= most_bytes
        };
        // The newest always stays: he is looking at it.
        let kept = all.iter().take_while(fits).count().max(1);
        if let Some((oldest, _)) = all.get(kept - 1) {
            self.files.values_mut().for_each(|f| f.idle.retain(|i| i.since >= *oldest));
        }
    }
}

/// Whether the pictures that were read stay in memory for the next one who asks.
#[derive(Clone, Copy, PartialEq)]
enum Keep {
    /// And those that were decoded on the way to it.
    Whole,
    One,
    Nothing,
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

    fn listeners(&self) -> MutexGuard<'_, Vec<Listener>> {
        self.listeners.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, want: &Want, keep: Keep) -> Answer {
        let mut state = self.lock();
        loop {
            if let Some(answer) = state.kept(want) {
                return answer;
            }
            if let Some(job) = self.begin(&mut state, want) {
                drop(state);
                return self.read(want, job, keep);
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
            wishes.retain(|(w, _)| !state.cache.contains_key(w));
            let mut found = None;
            for (want, keep) in wishes {
                if found.is_none()
                    && let Some(job) = self.begin(&mut state, &want)
                {
                    found = Some((want, job, keep));
                } else {
                    state.wishes.push_back((want, keep));
                }
            }
            if let Some((want, job, keep)) = found {
                drop(state);
                let _ = self.read(&want, job, keep);
                state = self.lock();
            } else if state.files.values().any(|f| !f.idle.is_empty()) {
                let waited = self.changed.wait_timeout(state, OPEN_FOR / 4).unwrap_or_else(PoisonError::into_inner);
                state = waited.0;
                state.close_readers(self.most_bytes);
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
        let key = (want.path.clone(), want.purpose);
        if !state.files.contains_key(&key) {
            close_oldest(&mut state.files);
        }
        let file = state.files.entry(key).or_insert_with(|| OpenFile { born: clock, ..OpenFile::default() });
        file.used = clock;
        if file.source != source {
            // The light copy came: go over to it. What is decoded already stays good.
            file.idle.clear();
            file.source.clone_from(&source);
        }
        let near = file.idle.iter().position(|i| i.reader.is_near(want.frame));
        let place = near.or((file.idle.len() + file.out >= READERS_EACH && !file.idle.is_empty()).then_some(0));
        if place.is_none() && file.out >= READERS_EACH {
            return None;
        }
        file.out += 1;
        let reader = place.map(|i| file.idle.remove(i).reader);
        let (details, born) = (file.details.clone(), file.born);
        state.busy.insert(want.clone());
        Some(Job { details, source, reader, born })
    }

    fn read(&self, want: &Want, mut job: Job, keep: Keep) -> Answer {
        let mut passed = VecDeque::new();
        // A decoder that breaks down on a damaged file costs this picture. Without an answer others would wait for ever.
        let reading = AssertUnwindSafe(|| self.read_either(want, &mut job, &mut passed));
        let answer = catch_unwind(reading).unwrap_or_else(|_| {
            job.reader = None;
            Err(MediaError::Damaged(format!("{}: the decoder broke down", want.path.display())))
        });

        let mut guard = self.lock();
        let state = &mut *guard;
        state.busy.remove(want);
        let file = state.files.get_mut(&(want.path.clone(), want.purpose));
        if let Some(file) = file.filter(|f| f.born == job.born) {
            file.out = file.out.saturating_sub(1);
            file.details = job.details;
            if file.source == job.source {
                file.idle.extend(job.reader.map(|reader| Idle { reader, since: Instant::now() }));
            }
            if keep == Keep::Whole {
                for (frame, picture) in passed {
                    state.keep(Want { frame, ..want.clone() }, Ok(picture), self.most_bytes);
                }
            }
            if keep != Keep::Nothing || answer.is_err() {
                state.keep(want.clone(), answer.clone(), self.most_bytes);
            }
            state.close_readers(self.most_bytes);
        }
        drop(guard);
        self.changed.notify_all();
        let listeners = self.listeners().clone();
        listeners.iter().for_each(|tell| tell());
        answer
    }

    /// The light copy is only a help: when it is gone or broken, the film itself is read and gets a new one.
    fn read_either(&self, want: &Want, job: &mut Job, passed: &mut VecDeque<(Frame, Arc<Picture>)>) -> Answer {
        let answer = self.read_file(want, job, passed);
        if answer.is_ok() || *job.source == *want.path {
            return answer;
        }
        if let Some(copies) = &self.copies {
            copies.forget(&want.path);
            copies.want(&want.path);
        }
        passed.clear();
        (job.reader, job.source) = (None, want.path.to_path_buf());
        self.read_file(want, job, passed)
    }

    fn read_file(&self, want: &Want, job: &mut Job, passed: &mut VecDeque<(Frame, Arc<Picture>)>) -> Answer {
        let details = match &job.details {
            Some(details) => details.clone(),
            None => {
                let details = Arc::new(look_into(&want.path)?);
                if let (Purpose::Watch, Some(copies), MediaKind::Video) =
                    (want.purpose, &self.copies, details.facts.kind)
                    // A copy has no room for light above white.
                    && details.color_profile != Some("linear")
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
                let reader = match want.purpose {
                    Purpose::Watch => PictureReader::open(&job.source, fps)?,
                    Purpose::Export => PictureReader::open_strict(&job.source, fps, facts.frames)?,
                };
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
    while files.len() >= FILES_KNOWN {
        let idle = files.iter().filter(|(_, f)| f.out == 0).min_by_key(|(_, f)| f.used);
        let Some(oldest) = idle.map(|(key, _)| key.clone()) else { return };
        files.remove(&oldest);
    }
}
