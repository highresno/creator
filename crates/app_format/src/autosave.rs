//! Work is written down while it goes on, so a crash costs seconds. One running app = one autosave file; it is removed
//! when the app closes the normal way, so whatever is left at start is from a crash.

use crate::file::{read, write_whole, write_work};
use crate::{EXTENSION, FileError, Opened};
use app_project::{Project, Store};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// How long a change may wait before it is written.
const WAIT: Duration = Duration::from_secs(5);

const TIME_TO_LET_GO: Duration = Duration::from_millis(500);

#[derive(Debug)]
pub struct Autosave {
    file: PathBuf,
    /// Held for as long as the app runs. The system lets go of it when the app dies, in whatever way.
    lock: File,
    saved: u64,
    waiting: Option<Instant>,
}

/// Something to write down. Give it to another thread and call `write` there: the window never waits for the disk.
#[derive(Debug, Clone)]
pub struct Work {
    file: PathBuf,
    project: Arc<Project>,
    work_on: Option<PathBuf>,
}

/// Work left behind by an app that did not close the normal way.
#[derive(Debug)]
pub struct Recovered {
    pub file: PathBuf,
    pub changed: SystemTime,
    pub project: Result<Opened, FileError>,
}

impl Autosave {
    /// `folder` is the app's own.
    pub fn start(folder: &Path, store: &Store) -> Result<Self, FileError> {
        fs::create_dir_all(folder)?;
        let mut number = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_nanos());
        loop {
            let file = folder.join(format!("work-{number}.{EXTENSION}"));
            match File::create_new(lock_of(&file)) {
                Ok(lock) => {
                    lock.lock()?;
                    return Ok(Self { file, lock, saved: store.revision(), waiting: None });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Call it every frame. `Some` = this should be written now. `work_on` = the project file, if there is one yet.
    pub fn due(&mut self, store: &Store, work_on: Option<&Path>, now: Instant) -> Option<Work> {
        if store.revision() == self.saved || store.is_dragging() {
            return None;
        }
        let since = *self.waiting.get_or_insert(now);
        if now.duration_since(since) < WAIT {
            return None;
        }
        self.saved = store.revision();
        self.waiting = None;
        let work_on = work_on.map(Path::to_path_buf);
        Some(Work { file: self.file.clone(), project: Arc::clone(store.project()), work_on })
    }

    /// Something is not written yet.
    pub fn is_behind(&self, store: &Store) -> bool {
        store.revision() != self.saved
    }

    /// The write did not work (full disk, for example): try again soon.
    pub fn failed(&mut self) {
        self.saved = self.saved.wrapping_sub(1);
    }

    /// The app closes the normal way: nothing to recover.
    pub fn finish(self) -> Result<(), FileError> {
        let lock = lock_of(&self.file);
        drop(self.lock);
        for file in [&self.file, &lock] {
            match fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        Ok(())
    }

    /// What crashed apps left behind, newest first. Work of an app that still runs is not among it.
    /// Nothing is removed here: that is for the person to decide.
    pub fn left_behind(folder: &Path) -> Vec<Recovered> {
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        let mut found: Vec<Recovered> = entries
            .filter_map(|e| {
                let entry = e.ok()?;
                let file = entry.path();
                if file.extension()?.to_str()? != EXTENSION || is_running(&file) {
                    return None;
                }
                let changed = entry.metadata().ok()?.modified().ok()?;
                let project = fs::read_to_string(&file).map_err(FileError::from).and_then(|t| read(&t));
                Some(Recovered { file, changed, project })
            })
            .collect();
        found.sort_by_key(|r| std::cmp::Reverse(r.changed));
        found
    }
}

impl Work {
    pub fn write(&self) -> Result<(), FileError> {
        write_whole(&self.file, &write_work(&self.project, self.work_on.as_deref())?)
    }
}

fn lock_of(file: &Path) -> PathBuf {
    file.with_extension("lock")
}

/// Windows may take a moment to let go of the lock of an app that has just died.
fn is_running(file: &Path) -> bool {
    let Ok(lock) = File::open(lock_of(file)) else { return false };
    let began = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return false,
            Err(_) if began.elapsed() > TIME_TO_LET_GO => return true,
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}
