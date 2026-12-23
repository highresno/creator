//! Work is written down while it goes on, so a crash costs seconds. One running app = one autosave file; it is removed
//! when the app closes the normal way, so whatever is left at start is from a crash.

use crate::file::{read, write, write_whole};
use crate::{EXTENSION, FileError, Opened};
use app_project::{Project, Store};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How long a change may wait before it is written.
const WAIT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Autosave {
    file: PathBuf,
    saved: u64,
    waiting: Option<Instant>,
}

/// Work left behind by an app that did not close the normal way.
#[derive(Debug)]
pub struct Recovered {
    pub file: PathBuf,
    pub changed: SystemTime,
    pub project: Result<Opened, FileError>,
}

impl Autosave {
    /// `folder` is the app's own; `session` must differ between apps running at once (the process id).
    pub fn start(folder: &Path, session: u32, store: &Store) -> Result<Self, FileError> {
        fs::create_dir_all(folder)?;
        let file = folder.join(format!("session-{session}.{EXTENSION}"));
        Ok(Self { file, saved: store.revision(), waiting: None })
    }

    /// Call it every frame. `Some` = this project should be written now, with [`Autosave::write`], on another thread:
    /// the window never waits for the disk.
    pub fn due(&mut self, store: &Store, now: Instant) -> Option<std::sync::Arc<Project>> {
        if store.revision() == self.saved || store.is_dragging() {
            return None;
        }
        let since = *self.waiting.get_or_insert(now);
        if now.duration_since(since) < WAIT {
            return None;
        }
        self.saved = store.revision();
        self.waiting = None;
        Some(store.project().clone())
    }

    /// The write did not work (full disk, for example): try again soon.
    pub fn failed(&mut self) {
        self.saved = self.saved.wrapping_sub(1);
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn write(file: &Path, project: &Project) -> Result<(), FileError> {
        write_whole(file, &write(project)?)
    }

    /// The app closes the normal way: nothing to recover.
    pub fn finish(self) -> Result<(), FileError> {
        match fs::remove_file(&self.file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// What crashed apps left behind, newest first. `running` tells which sessions are still alive.
    /// Nothing is removed here: that is for the person to decide.
    pub fn left_behind(folder: &Path, running: impl Fn(u32) -> bool) -> Vec<Recovered> {
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        let mut found: Vec<Recovered> = entries
            .filter_map(|e| {
                let entry = e.ok()?;
                let file = entry.path();
                let name = file.file_stem()?.to_str()?;
                let session: u32 = name.strip_prefix("session-")?.parse().ok()?;
                if file.extension()?.to_str()? != EXTENSION || running(session) {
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
