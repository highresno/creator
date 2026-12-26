//! Old work is never thrown away: where it is put, and how the app gets past a project that it can not open.

use app_format::EXTENSION;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// So many of the last times a project was written over are all kept. Of those before them the first of each day is.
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

/// A copy of the project in the file before it is written over, without what goes along with it, among the others of the same project. A full disk here must never stop
/// his file from being written, so the copy is then beside the file, and at worst there is none.
pub fn keep_earlier(folder: &Path, file: &Path) {
    if !file.exists() {
        return;
    }
    let folder = folder.join(own_name(file));
    let copy = |to: &Path| {
        app_format::bytes_of(file).and_then(|bytes| fs::write(to, bytes)).inspect_err(|_| {
            // Half a copy only takes room.
            _ = fs::remove_file(to);
        })
    };
    if let Err(why) = fs::create_dir_all(&folder).and_then(|()| copy(&folder.join(stamped(file)))) {
        log::error!("the file as it was could not be kept in the app's folder: {why}");
        if let Err(why) = copy(&file.with_extension(format!("earlier.{EXTENSION}"))) {
            log::error!("nor beside it: {why}");
        }
        return;
    }
    thin_out(&folder);
}

/// One folder for each project. Two of one name in different places are not the same one.
fn own_name(file: &Path) -> String {
    let name = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{name} {:08x}", crc32fast::hash(file.to_string_lossy().as_bytes()))
}

fn thin_out(folder: &Path) {
    let day = |file: &Path| {
        let name = file.file_name()?.to_str()?;
        name.split_once('-')?.0.parse::<u128>().ok().map(|time| time / 86_400_000)
    };
    let mut kept: Vec<_> = fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).collect();
    kept.sort();
    let old = &kept[..kept.len().saturating_sub(EARLIER)];
    for (before, file) in old.iter().zip(old.iter().skip(1)) {
        if day(file).is_some() && day(before) == day(file) {
            _ = fs::remove_file(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_project_has_its_own_earlier_files_and_old_days_keep_one() {
        let folder = std::env::temp_dir().join(format!("video_app_earlier_{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let earlier = folder.join("earlier");
        let count = |file: &Path| fs::read_dir(earlier.join(own_name(file))).unwrap().count();
        let (big, small) = (folder.join("a").join("film.create"), folder.join("b").join("film.create"));
        for file in [&big, &small] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "a project").unwrap();
        }
        let own = earlier.join(own_name(&big));
        fs::create_dir_all(&own).unwrap();
        // Three days long ago, each with fifty.
        for (day, n) in (0..3_u64).flat_map(|day| (0..50_u64).map(move |n| (day, n))) {
            let time = (20_000 + day) * 86_400_000 + n * 300_000;
            fs::write(own.join(format!("{time}-film.create")), "older").unwrap();
        }
        keep_earlier(&earlier, &big);
        assert_eq!(count(&big), 102, "the last hundred, and one of each day before them");
        for _ in 0..3 {
            keep_earlier(&earlier, &small);
        }
        assert_eq!(count(&big), 102, "another project takes nothing from it");
        assert!(count(&small) >= 1);
        fs::remove_dir_all(&folder).unwrap();
    }
}
