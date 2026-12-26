//! The sound of real files, read by `app_media`.

use crate::source::SoundSource;
use app_browse::below;
use app_media::{MediaError, SoundFacts, SoundReader};
use app_project::MediaItem;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Open files kept for the next piece. Several clips of one file each get their own, as each reads on from its place.
const MOST_OPEN: usize = 64;
const MOST_OF_ONE: usize = 8;

/// Shared by all who need sound: one opens a file, and the others know what it is like.
#[derive(Default)]
pub struct FileSounds {
    inner: Mutex<Inner>,
    strict: bool,
}

#[derive(Default)]
struct Inner {
    /// By path. Also why a file could not be read, so the disk is not asked again for each piece.
    known: HashMap<String, Result<Arc<SoundFacts>, MediaError>>,
    /// Goes up when a file is forgotten: a reader opened before that is not kept.
    age: u64,
    /// The ones nobody reads from now, the longest unused first.
    idle: Vec<Idle>,
    /// Files in these are being moved, and Windows moves nothing that is open: they are closed after each piece.
    held: Vec<PathBuf>,
}

struct Idle {
    path: String,
    /// The sample moment it can go on from without a jump.
    next: i64,
    reader: SoundReader,
}

impl FileSounds {
    /// For export: a file that is damaged or cut off is an error instead of silence.
    pub fn strict() -> Self {
        Self { strict: true, ..Self::default() }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens a file and writes down what it is like. Nothing is locked meanwhile: a disk can be slow.
    fn open(&self, path: &str) -> Result<SoundReader, MediaError> {
        let reader =
            if self.strict { SoundReader::open_strict(Path::new(path)) } else { SoundReader::open(Path::new(path)) };
        let facts = reader.as_ref().map(|r| Arc::new(r.facts().clone())).map_err(Clone::clone);
        self.inner().known.insert(path.to_owned(), facts);
        reader
    }

    fn keep(&self, idle: Idle, age: u64) {
        let mut inner = self.inner();
        if inner.age != age || inner.is_held(&idle.path) {
            return;
        }
        let of_one = inner.idle.iter().filter(|i| i.path == idle.path).count();
        if of_one >= MOST_OF_ONE {
            let first = inner.idle.iter().position(|i| i.path == idle.path);
            first.map(|i| inner.idle.remove(i));
        } else if inner.idle.len() >= MOST_OPEN {
            inner.idle.remove(0);
        }
        inner.idle.push(idle);
    }

    /// Keeps nothing open in these files and folders, until it is told of others or none.
    pub fn hold(&self, paths: &[PathBuf]) {
        let mut inner = self.inner();
        if inner.held != paths {
            inner.held = paths.to_vec();
            let closed: Vec<_> = inner.idle.iter().map(|i| inner.is_held(&i.path)).collect();
            let mut closed = closed.into_iter();
            inner.idle.retain(|_| !closed.next().unwrap_or_default());
        }
    }
}

impl Inner {
    fn is_held(&self, path: &str) -> bool {
        self.held.iter().any(|held| below(Path::new(path), held))
    }

    /// The reader that is nearest before or at `first`. One that is far away is somebody else's place, as long as
    /// there may be more.
    fn take(&mut self, path: &str, first: i64, near: i64) -> Option<SoundReader> {
        let own = || self.idle.iter().enumerate().filter(|(_, i)| i.path == path);
        let (at, idle) = own().min_by_key(|(_, i)| i.next.abs_diff(first))?;
        let at = if idle.next.abs_diff(first) <= near.unsigned_abs() {
            at
        } else if own().count() >= MOST_OF_ONE {
            own().next()?.0
        } else {
            return None;
        };
        Some(self.idle.remove(at).reader)
    }
}

impl SoundSource for FileSounds {
    fn facts(&self, media: &MediaItem) -> Result<Arc<SoundFacts>, MediaError> {
        let known = self.inner().known.get(&media.path).cloned();
        if let Some(known) = known {
            return known;
        }
        let age = self.inner().age;
        let reader = self.open(&media.path)?;
        let facts = Arc::new(reader.facts().clone());
        self.keep(Idle { path: media.path.clone(), next: 0, reader }, age);
        Ok(facts)
    }

    fn read(&self, media: &MediaItem, first: i64, out: &mut [f32]) -> Result<(), MediaError> {
        let facts = self.facts(media)?;
        let (age, found) = {
            let mut inner = self.inner();
            (inner.age, inner.take(&media.path, first, i64::from(facts.rate)))
        };
        let mut reader = match found {
            Some(reader) => reader,
            None => self.open(&media.path)?,
        };
        if let Err(fault) = reader.read(first, out) {
            let mut inner = self.inner();
            if inner.age == age {
                inner.known.insert(media.path.clone(), Err(fault.clone()));
            }
            return Err(fault);
        }
        let next = first + (out.len() / facts.channels.len().max(1)) as i64;
        self.keep(Idle { path: media.path.clone(), next, reader }, age);
        Ok(())
    }

    fn forget(&self, media: &MediaItem) {
        let mut inner = self.inner();
        inner.age += 1;
        inner.known.remove(&media.path);
        inner.idle.retain(|i| i.path != media.path);
    }
}
