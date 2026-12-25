//! Old work is never thrown away: where it is put, and how the app gets past a project that it can not open.

use app_format::EXTENSION;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many files that were written over are kept as they were.
const EARLIER: usize = 100;

/// Stands in the app's folder from the start until the app has run for a while, with how many times it has begun since.
pub const STARTING: &str = "starting";
/// The app may stop so many times on the way up with a project. The next time it starts without it.
pub const TRIES: u32 = 2;
/// Counts this start. 1 = the last one went well.
pub fn begins(folder: &Path) -> u32 {
    let file = folder.join(STARTING);
    let before = fs::read_to_string(&file).ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0_u32);
    let now = if before > TRIES { 1 } else { before + 1 };
    if let Err(why) = fs::create_dir_all(folder).and_then(|()| fs::write(&file, now.to_string())) {
        log::error!("the start could not be marked: {why}");
    }
    now
}

/// The project can be opened, so nothing is wrong with it.
pub fn is_up(folder: &Path) {
    _ = fs::remove_file(folder.join(STARTING));
}

fn stamp() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis())
}

fn stamped(file: &Path) -> String {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{}-{name}", stamp())
}

/// Moved, never removed: it can be opened again if the wrong one was chosen.
pub fn set_aside(folder: &Path, file: &Path) {
    let kept = folder.join("recovered");
    let moved = fs::create_dir_all(&kept).and_then(|()| fs::rename(file, kept.join(stamped(file))));
    if let Err(why) = moved {
        log::error!("{} could not be set aside: {why}", file.display());
    }
}

/// A copy of the file before it is written over. A full disk here must never stop his file from being written, so the
/// copy is then beside the file, and at worst there is none.
pub fn keep_earlier(folder: &Path, file: &Path) {
    let copy = |to: &Path| {
        fs::copy(file, to).inspect_err(|_| {
            // Half a copy only takes room.
            _ = fs::remove_file(to);
        })
    };
    if let Err(why) = fs::create_dir_all(folder).and_then(|()| copy(&folder.join(stamped(file)))) {
        log::error!("the file as it was could not be kept in the app's folder: {why}");
        if let Err(why) = copy(&file.with_extension(format!("earlier.{EXTENSION}"))) {
            log::error!("nor beside it: {why}");
        }
        return;
    }
    let mut kept: Vec<_> = fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).collect();
    kept.sort();
    let too_many = kept.len().saturating_sub(EARLIER);
    kept.iter().take(too_many).for_each(|old| _ = fs::remove_file(old));
}
