//! All the app has of files on his disks, in one place: the pictures, the light copies, small pictures for lists, which
//! files are missing, and looking into new ones. The disk is never waited for by whoever draws the window.

use crate::copies::{CopyState, LightCopies};
use crate::details::{Details, look_into};
use crate::error::MediaError;
use crate::pool::MediaPool;
use crate::sequence::{files_of, holes_in};
use crate::small::SmallPictures;
use crate::watch::Watch;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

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
    /// The folders it lay in, from the one that was asked about and down. Empty when it was asked about itself.
    pub folders: Vec<String>,
    /// The numbers of the pictures that are not there: see [`holes_in`].
    pub holes: String,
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
    looker: Option<Sender<(u64, Ask, Vec<PathBuf>)>>,
    found: Sender<(u64, Looked<Ask>)>,
    looked: Receiver<(u64, Looked<Ask>)>,
    /// Goes up when nobody wants the answers to what was asked before.
    asking: u64,
    round: AtomicU64,
    /// The round each file was read again in.
    rounds: Mutex<BTreeMap<PathBuf, u64>>,
}

struct Hub {
    pool: Arc<MediaPool>,
    copies: Option<Arc<LightCopies>>,
    small: SmallPictures,
}

impl<Ask> Default for Files<Ask> {
    fn default() -> Self {
        let (found, looked) = channel();
        Self {
            hub: None,
            watch: Watch::default(),
            looker: None,
            found,
            looked,
            asking: 0,
            round: AtomicU64::default(),
            rounds: Mutex::default(),
        }
    }
}

impl<Ask: Send + 'static> Files<Ask> {
    /// `copies` = the app's own folder for light copies; without one the originals are watched. `most_bytes` is the
    /// memory for decoded pictures.
    pub fn start(copies: Option<&Path>, most_bytes: usize, wake: Wake) -> Result<Self, MediaError> {
        let copies = copies.map(|folder| LightCopies::new(folder, MOST_COPIES)).transpose()?.map(Arc::new);
        let pool = Arc::new(MediaPool::new(most_bytes, copies.clone())?);
        let arrived = wake.clone();
        pool.on_arrival(move || arrived());
        let small = SmallPictures::start(pool.clone(), wake.clone())?;
        let mut files = Self { hub: Some(Hub { pool, copies, small }), ..Self::default() };
        files.watch = Watch::start(wake.clone())?;
        let (ask, asked) = channel::<(u64, Ask, Vec<PathBuf>)>();
        let found = files.found.clone();
        let old_copies = files.copies().cloned();
        crate::thread("new files", move || {
            if let Some(Err(why)) = old_copies.map(|c| c.tidy(MOST_COPIES)) {
                log::warn!("old light copies stay: {why}");
            }
            for (asking, ask, paths) in asked {
                let files = find(&paths);
                if found.send((asking, Looked { ask, files })).is_err() {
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
                let _ = looker.send((self.asking, ask, paths));
            }
            None => {
                let _ = self.found.send((self.asking, Looked { ask, files: find(&paths) }));
            }
        }
    }

    pub fn take_looked(&mut self) -> Option<Looked<Ask>> {
        let asking = self.asking;
        self.looked.try_iter().find(|(asked, _)| *asked == asking).map(|(_, looked)| looked)
    }

    /// Another project is open: files that are still being looked into were for the one before.
    pub fn drop_asked(&mut self) {
        self.asking += 1;
    }

    /// Lets go of the pictures of all other files, when another project is open.
    pub fn keep_only(&self, wanted: impl Fn(&Path) -> bool) {
        if let Some(pool) = self.pool() {
            pool.keep_only(wanted);
        }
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
        let paths: Vec<_> = paths.into_iter().collect();
        self.pool().into_iter().for_each(|pool| pool.own_these(paths.iter().cloned().collect()));
        self.watch.these(paths);
        self.changed()
    }

    /// What was changed on the disk since last time, of the files that are watched already.
    pub fn changed(&mut self) -> Vec<PathBuf> {
        let changed = self.watch.take_changed();
        changed.iter().for_each(|path| self.forget(path));
        changed
    }

    /// Reads a file again from the disk.
    pub fn forget(&self, path: &Path) {
        let round = self.round.fetch_add(1, Ordering::Relaxed) + 1;
        self.rounds.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned(), round);
        if let Some(hub) = &self.hub {
            hub.pool.forget(path);
            hub.small.forget(path);
        }
    }

    /// Closes all in these files and folders, so that they can be moved. Nothing in them is read until [`Files::release`].
    pub fn hold(&self, paths: &[PathBuf]) {
        self.pool().into_iter().for_each(|pool| pool.hold(paths));
    }

    pub fn release(&self) {
        self.pool().into_iter().for_each(|pool| pool.release());
    }

    /// Another number means that a file is no longer as it was: what is on screen is drawn again.
    pub fn round(&self) -> u64 {
        self.round.load(Ordering::Relaxed)
    }

    /// The same for one file.
    pub fn round_of(&self, path: &Path) -> u64 {
        self.rounds.lock().unwrap_or_else(PoisonError::into_inner).get(path).copied().unwrap_or(0)
    }

    /// Another number means that a file went missing, came back or was seen for the first time.
    pub fn disk_round(&self) -> u64 {
        self.watch.round()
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
            all_in(path, &[], &mut inside);
            found.extend(inside.into_iter().map(|(p, f)| look(&p, f)).filter(|f| f.details.is_ok()));
        } else {
            found.push(look(path, Vec::new()));
        }
    }
    found
}

fn look(path: &Path, folders: Vec<String>) -> Found {
    let bytes = files_of(path).iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    Found { path: path.to_owned(), bytes, details: look_into(path), folders, holes: holes_in(path) }
}

/// With the folders each lies in, `above` first.
fn all_in(folder: &Path, above: &[String], out: &mut Vec<(PathBuf, Vec<String>)>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut folders = above.to_vec();
    // A whole disk has no name.
    folders.extend(folder.file_name().map(|n| n.to_string_lossy().into_owned()));
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let is_hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if is_hidden {
            continue;
        }
        if !path.is_dir() {
            out.push((path, folders.clone()));
        } else if folders.len() <= DEEPEST && !path.is_symlink() {
            all_in(&path, &folders, out);
        }
    }
}
