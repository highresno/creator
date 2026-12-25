//! A film is written as `film.mov.part` until it is whole. When the app is stopped in the middle that file is left, large
//! and with a name he does not know. So the app notes which film it is making, and takes its half away the next time.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The name of the note.
pub const BEGUN: &str = "film_begun";

/// The note: the film, and under it the half ones that were there before this one began. Those are not ours.
#[derive(Debug, Default)]
pub struct HalfFilms(Mutex<Option<PathBuf>>);

impl HalfFilms {
    pub fn open(folder: Option<PathBuf>) -> Self {
        Self(Mutex::new(folder.map(|f| f.join(BEGUN))))
    }

    /// Looks at the disk, so not from the thread of the window.
    pub fn begins(&self, film: &Path) {
        self.with_note(|note| {
            let mut lines = vec![film.to_string_lossy().into_owned()];
            lines.extend(halves_of(film).iter().map(|h| h.to_string_lossy().into_owned()));
            let text: String = lines.iter().flat_map(|line| line.chars().chain(['\n'])).collect();
            if let Err(why) = fs::write(note, text) {
                log::warn!("the film that is made could not be noted: {why}");
            }
        });
    }

    /// Whole or stopped: nothing half is left of it.
    pub fn is_over(&self) {
        self.with_note(|note| _ = fs::remove_file(note));
    }

    /// Of a film the app never got to the end of.
    pub fn take_away(&self) {
        self.with_note(|note| {
            let Ok(noted) = fs::read_to_string(note) else { return };
            let mut lines = noted.lines().map(PathBuf::from);
            let Some(film) = lines.next() else { return };
            let others: Vec<PathBuf> = lines.collect();
            for half in halves_of(&film).into_iter().filter(|h| !others.contains(h)) {
                match fs::remove_file(&half) {
                    Ok(()) => log::info!("{} was half done when the app stopped", half.display()),
                    Err(why) => log::warn!("{} could not be taken away: {why}", half.display()),
                }
            }
            _ = fs::remove_file(note);
        });
    }

    /// One at a time: a film that begins waits until the last one is swept away.
    fn with_note(&self, work: impl FnOnce(&Path)) {
        let note = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(note) = &*note {
            work(note);
        }
    }
}

/// `film.mov.part`, `film.mov.2.part` and so on, as `app_media` names them.
fn halves_of(film: &Path) -> Vec<PathBuf> {
    let (Some(folder), Some(name)) = (film.parent(), film.file_name()) else { return Vec::new() };
    let start = format!("{}.", name.to_string_lossy());
    let is_half = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let middle = name.strip_prefix(&start).and_then(|n| n.strip_suffix("part"));
        middle.is_some_and(|m| m.is_empty() || m.strip_suffix('.').is_some_and(|n| n.parse::<u32>().is_ok()))
    };
    fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).filter(is_half).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_half_film_the_app_left_itself_goes() {
        let folder = std::env::temp_dir().join(format!("video_app_half_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let film = folder.join("Comp 1.mov");
        let write = |name: &str| fs::write(folder.join(name), "x").unwrap();
        write("Comp 1.mov.part");
        write("Comp 1.mov.backup.part");
        HalfFilms::open(Some(folder.clone())).begins(&film);
        write("Comp 1.mov.2.part");
        write("Comp 2.mov.part");
        // The app stops here, and starts again.
        HalfFilms::open(Some(folder.clone())).take_away();
        let mut left: Vec<_> = fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["Comp 1.mov.backup.part", "Comp 1.mov.part", "Comp 2.mov.part"]);
        let _ = fs::remove_dir_all(&folder);
    }
}
