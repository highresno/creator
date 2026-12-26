//! The first time Experimental runs it gets a copy of his work and settings from Stable, and a quick build gets one from
//! Experimental. After that they have nothing to do with each other.

use crate::half_films::BEGUN;
use crate::work_file::take_work_along;
use crate::{AI_FOLDER, CLEAN_FOLDER, CUTOUTS_FOLDER, SCENES_FOLDER, SURVEYS_FOLDER};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Files that can be made again, or are in use, stay behind.
const STAY: [&str; 13] = [
    AI_FOLDER,
    "light_copies",
    SCENES_FOLDER,
    CUTOUTS_FOLDER,
    CLEAN_FOLDER,
    SURVEYS_FOLDER,
    "autosave",
    "log.txt",
    "log.before.txt",
    "app.lock",
    "come_forward",
    "starting",
    // The film the other one is making now is not this one's to clear away.
    BEGUN,
];

/// The one it is copied from may be running, and its files change meanwhile.
const TRIES: usize = 3;

/// Does nothing when `folder` is there already, or when there is nothing to copy.
pub fn begin_with_a_copy(folder: &Path, from: &Path) -> std::io::Result<()> {
    if folder.exists() || folder == from || !from.is_dir() {
        return Ok(());
    }
    // Whole or not at all, else it would go on with half of it for ever. Its own name: it may be started twice at once.
    let half = folder.with_extension(format!("new{}", std::process::id()));
    let copy = || {
        clear(&half)?;
        copy_all(from, &half)?;
        take_work_along(from, &half);
        std::fs::rename(&half, folder)
    };
    let mut done = copy();
    for _ in 1..TRIES {
        if done.is_ok() || folder.exists() {
            break;
        }
        done = copy();
    }
    if folder.exists() { clear(&half) } else { done }
}

/// The files that lie in the app's folder itself and are his: the work he has open, how it looks, his settings.
pub fn files_that_matter(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let his = all.filter(|e| !STAY.iter().any(|s| e.file_name() == *s) && e.path().is_file());
    his.map(|e| e.path()).filter(|p| p.extension().is_none_or(|e| e != "saving")).collect()
}

fn clear(folder: &Path) -> std::io::Result<()> {
    if folder.exists() { std::fs::remove_dir_all(folder) } else { Ok(()) }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (path, new) = (entry.path(), to.join(entry.file_name()));
        let is_half_written = path.extension().is_some_and(|e| e == "saving");
        if is_half_written || STAY.iter().any(|s| entry.file_name() == *s) {
            continue;
        }
        if path.is_dir() {
            copy_all(&path, &new)?;
        } else if let Err(why) = std::fs::copy(&path, &new)
            && why.kind() != ErrorKind::NotFound
        {
            return Err(why);
        }
    }
    Ok(())
}
