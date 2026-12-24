//! All the app has of files on his disks, in one place: the pictures, the light copies, small pictures for lists, which
//! files are missing, and looking into new ones. The disk is never waited for by whoever draws the window.

use crate::copies::{CopyState, LightCopies};
use crate::details::{Details, look_into};
use crate::error::MediaError;
use crate::pool::MediaPool;
use crate::small::SmallPictures;
use crate::watch::Watch;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Tells the window that there is something new to draw.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Files that were asked about with one [`Files::look_into`].
#[derive(Debug, Clone, PartialEq)]
pub struct Looked<Ask> {
    pub ask: Ask,
    pub files: Vec<Found>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub bytes: u64,
    pub details: Result<Details, MediaError>,
}

/// The room light copies may take on the disk.
const MOST_COPIES: u64 = 100 << 30;

/// `Ask` = what the app wants to do with files when they have been looked into.
///
/// The default has no threads: it looks at once and has no pictures. For tests, and for the time before the window.
pub struct Files<Ask> {
    hub: Option<Hub>,
    watch: Watch,
    /// To the thread that looks. It ends by itself when this is gone.
    looker: Option<Sender<(Ask, Vec<PathBuf>)>>,
    found: Sender<Looked<Ask>>,
    looked: Receiver<Looked<Ask>>,
    round: AtomicU64,
}

struct Hub {
    pool: Arc<MediaPool>,
    copies: Option<Arc<LightCopies>>,
    small: SmallPictures,
}

impl<Ask> Default for Files<Ask> {
    fn default() -> Self {
        let (found, looked) = channel();
        Self { hub: None, watch: Watch::default(), looker: None, found, looked, round: AtomicU64::default() }
    }
}

impl<Ask: Send + 'static> Files<Ask> {
    /// `copies` = the app's own folder for light copies; without one the originals are watched. `most_bytes` is the
    /// memory for decoded pictures.
    pub fn start(copies: Option<&Path>, most_bytes: usize, wake: Wake) -> Result<Self, MediaError> {
        let copies = copies.map(LightCopies::new).transpose()?.map(Arc::new);
        let pool = Arc::new(MediaPool::new(most_bytes, copies.clone())?);
        let arrived = wake.clone();
        pool.on_arrival(move || arrived());
        let small = SmallPictures::start(pool.clone(), wake.clone())?;
        let mut files = Self { hub: Some(Hub { pool, copies, small }), ..Self::default() };
        files.watch = Watch::start(wake.clone())?;
        let (ask, asked) = channel::<(Ask, Vec<PathBuf>)>();
        let found = files.found.clone();
        let old_copies = files.copies().cloned();
        crate::thread("new files", move || {
            if let Some(Err(why)) = old_copies.map(|c| c.tidy(MOST_COPIES)) {
                log::warn!("old light copies stay: {why}");
            }
            for (ask, paths) in asked {
                let files = find(&paths);
                if found.send(Looked { ask, files }).is_err() {
                    return;
                }
                wake();
            }
        })?;
        files.looker = Some(ask);
        Ok(files)
    }

    /// Finds out what these files are, and all in these folders. The answer comes from [`Files::take_looked`].
    pub fn look_into(&self, ask: Ask, paths: Vec<PathBuf>) {
        match &self.looker {
            Some(looker) => {
                let _ = looker.send((ask, paths));
            }
            None => {
                let _ = self.found.send(Looked { ask, files: find(&paths) });
            }
        }
    }

    pub fn take_looked(&mut self) -> Option<Looked<Ask>> {
        self.looked.try_recv().ok()
    }

    /// The decoded pictures of all films, for the engine and the panels. `None` without a window.
    pub fn pool(&self) -> Option<&Arc<MediaPool>> {
        self.hub.as_ref().map(|h| &h.pool)
    }

    pub fn small(&self) -> Option<&SmallPictures> {
        self.hub.as_ref().map(|h| &h.small)
    }

    pub fn copies(&self) -> Option<&Arc<LightCopies>> {
        self.hub.as_ref()?.copies.as_ref()
    }

    pub fn copy_state(&self, path: &Path) -> CopyState {
        self.copies().map_or(CopyState::Unknown, |c| c.state(path))
    }

    /// Keeps an eye on the files of the project. What was changed on the disk since last time is read again, and is what
    /// this gives.
    pub fn watch(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
        self.watch.these(paths);
        let changed = self.watch.take_changed();
        changed.iter().for_each(|path| self.forget(path));
        changed
    }

    /// Reads a file again from the disk.
    pub fn forget(&self, path: &Path) {
        self.round.fetch_add(1, Ordering::Relaxed);
        if let Some(hub) = &self.hub {
            hub.pool.forget(path);
            hub.small.forget(path);
        }
    }

    /// Another number means that a file is no longer as it was: what is on screen is drawn again.
    pub fn round(&self) -> u64 {
        self.round.load(Ordering::Relaxed)
    }

    /// Not where the project says it is. A file nobody has looked for yet is not called missing.
    pub fn is_missing(&self, path: &Path) -> bool {
        self.watch.is_missing(path)
    }
}

/// Deeper than this a folder is not searched: it would be a whole disk.
const DEEPEST: usize = 8;

fn find(paths: &[PathBuf]) -> Vec<Found> {
    let mut found = Vec::new();
    for path in paths {
        if path.is_dir() {
            // In a folder there is always something else too; only what can be used is taken from it.
            let mut inside = Vec::new();
            all_in(path, 0, &mut inside);
            found.extend(inside.iter().map(|p| look(p)).filter(|f| f.details.is_ok()));
        } else {
            found.push(look(path));
        }
    }
    found
}

fn look(path: &Path) -> Found {
    let bytes = path.metadata().map_or(0, |m| m.len());
    Found { path: path.to_owned(), bytes, details: look_into(path) }
}

fn all_in(folder: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let is_hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if is_hidden {
            continue;
        }
        if !path.is_dir() {
            out.push(path);
        } else if depth < DEEPEST && !path.is_symlink() {
            all_in(&path, depth + 1, out);
        }
    }
}
