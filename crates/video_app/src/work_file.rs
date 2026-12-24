//! His work is there again when he opens the app, also after a crash.

use app_format::{Autosave, EXTENSION, FileError};
use app_project::Store;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub struct WorkFile {
    folder: PathBuf,
    autosave: Option<Autosave>,
    failed: Arc<AtomicBool>,
}

impl WorkFile {
    /// Finds what he was working on, and starts writing down what he does from here.
    pub fn open(folder: &Path) -> (Self, Store) {
        let (last, left) = (last(folder), folder.join("autosave"));
        let saved = fs::metadata(&last).and_then(|m| m.modified()).ok();
        let mut found = None;
        for work in Autosave::left_behind(&left) {
            match work.project {
                Ok(opened) if found.is_none() && saved.is_none_or(|s| work.changed > s) => {
                    log::warn!("the app did not close the normal way last time: went on from {}", work.file.display());
                    found = Some(opened.store);
                }
                Ok(_) => {}
                Err(why) => log::error!("{} can not be opened: {why}", work.file.display()),
            }
            set_aside(folder, &work.file);
        }
        let store = found.or_else(|| open_last(folder, &last)).unwrap_or_default();
        let autosave = Autosave::start(&left, &store);
        let autosave = autosave.inspect_err(|e| log::error!("no autosave: {e}")).ok();
        (Self { folder: folder.to_path_buf(), autosave, failed: Arc::default() }, store)
    }

    /// Every frame. Writing happens on another thread, so the window never waits for the disk.
    pub fn keep(&mut self, store: &Store) {
        let Some(autosave) = &mut self.autosave else { return };
        if self.failed.swap(false, Ordering::Relaxed) {
            autosave.failed();
        }
        let Some(work) = autosave.due(store, None, Instant::now()) else { return };
        let failed = Arc::clone(&self.failed);
        std::thread::spawn(move || {
            if let Err(why) = work.write() {
                log::error!("autosave failed: {why}");
                failed.store(true, Ordering::Relaxed);
            }
        });
    }

    /// The app closes. The autosave is only let go of when the work is safe.
    pub fn close(&mut self, store: &Store) {
        let project = store.project();
        let done = app_format::save(project, &last(&self.folder)).and_then(|()| match self.autosave.take() {
            Some(autosave) => autosave.finish(),
            None => Ok(()),
        });
        match done {
            Ok(()) => log::info!("closed, the work is saved"),
            Err(why) => log::error!("could not save on the way out: {why}"),
        }
    }
}

fn last(folder: &Path) -> PathBuf {
    folder.join(format!("last.{EXTENSION}"))
}

fn open_last(folder: &Path, last: &Path) -> Option<Store> {
    if !last.exists() {
        return None;
    }
    let opened: Result<_, FileError> = app_format::open(last);
    match opened {
        Ok(opened) => Some(opened.store),
        Err(why) => {
            log::error!("the last project can not be opened: {why}");
            // Never write over something that could not be read.
            set_aside(folder, last);
            None
        }
    }
}

/// Moved, never removed: it can be opened again if the wrong one was chosen.
fn set_aside(folder: &Path, file: &Path) {
    let kept = folder.join("recovered");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis());
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let moved = fs::create_dir_all(&kept).and_then(|()| fs::rename(file, kept.join(format!("{stamp}-{name}"))));
    if let Err(why) = moved {
        log::error!("{} could not be set aside: {why}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::{Name, Place};
    use app_time::{Fps, Frame};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("video_app_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn add_comp(store: &mut Store) {
        let name = Name::Word("test".into());
        store.edit("test", Place::default(), |e| Ok(e.add_comp(name, [10, 10], Fps::FPS_25, Frame(5)))).unwrap();
    }

    #[test]
    fn work_is_there_again_the_next_time() {
        let folder = folder("again");
        let (mut file, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        file.close(&store);
        let (_, store) = WorkFile::open(&folder);
        assert_eq!(store.project().comps().count(), 1);
    }

    #[test]
    fn a_file_that_can_not_be_read_is_kept() {
        let folder = folder("broken");
        fs::create_dir_all(&folder).unwrap();
        fs::write(last(&folder), "half a proj").unwrap();
        let (mut file, store) = WorkFile::open(&folder);
        file.close(&store);
        let kept: Vec<_> = fs::read_dir(folder.join("recovered")).unwrap().collect();
        let kept = fs::read_to_string(kept[0].as_ref().unwrap().path()).unwrap();
        assert_eq!(kept, "half a proj");
    }

    #[test]
    fn work_from_a_crash_is_what_opens() {
        let folder = folder("crash");
        let (_, mut store) = WorkFile::open(&folder);
        add_comp(&mut store);
        // The file a crashed app leaves: written, and nobody holds its lock.
        let text = app_format::write(store.project()).unwrap();
        fs::write(folder.join("autosave").join(format!("work-1.{EXTENSION}")), text).unwrap();
        let (_, store) = WorkFile::open(&folder);
        assert_eq!(store.project().comps().count(), 1);
    }
}
