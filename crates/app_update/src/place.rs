//! The change from one program to the next. The old program is copied aside, and that copy does the work while the app
//! is closed: puts the new one in place, starts it, and waits for it to say that it is up. If it never does, the old
//! one is put back and started.

use crate::before;
use crate::state::State;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use std::{fs, io};

/// The first word on the command line of the copy that does the work.
const FINISH: &str = "--finish-update";
/// Everything about updates lies in this folder beside the program.
const FOLDER: &str = "updates";
const UP: &str = "is_up";
/// A new version has this long to come up. A slow disk and a virus scanner may both be busy with it.
const TIME_TO_COME_UP: Duration = Duration::from_secs(45);
/// The old one writes his work down first, which may be much, on a disk that is slow.
const TIME_TO_CLOSE: Duration = Duration::from_secs(180);
const LOOK: Duration = Duration::from_millis(100);

pub(crate) fn folder_of(program: &Path) -> PathBuf {
    program.with_file_name(FOLDER)
}

/// Where the new program waits.
pub(crate) fn waiting(folder: &Path) -> PathBuf {
    folder.join("next.exe")
}

/// The app is up and works: what was changed stays.
pub fn is_up() {
    if let Ok(program) = std::env::current_exe() {
        let folder = folder_of(&program);
        if folder.is_dir()
            && let Err(why) = fs::write(folder.join(UP), "")
        {
            log::warn!("it could not be said that the app is up: {why}");
        }
    }
}

/// Starts the copy that does the rest. The app must close now. `his_work` = the files a new version may write to.
pub(crate) fn hand_over(program: &Path, his_work: &[PathBuf]) -> io::Result<()> {
    let folder = folder_of(program);
    before::tell(&folder, his_work);
    let old = folder.join("previous.exe");
    fs::copy(program, &old)?;
    Command::new(&old).arg(FINISH).arg(program).spawn().map(drop)
}

/// At the very start of the program. `true` = this was the copy, and its work is done.
pub fn finish() -> bool {
    let mut words = std::env::args_os().skip(1);
    if words.next().is_none_or(|w| w != FINISH) {
        return false;
    }
    if let (Some(program), Ok(old)) = (words.next(), std::env::current_exe()) {
        change(Path::new(&program), &old, TIME_TO_COME_UP);
    }
    true
}

/// The new one in, or the old one back. One of them always runs in the end.
fn change(program: &Path, old: &Path, time: Duration) {
    let folder = folder_of(program);
    let next = waiting(&folder);
    let _ = fs::remove_file(folder.join(UP));
    // As long as the old one is closing, Windows does not let go of its file.
    let placed = again_and_again(|| put(&next, program));
    // Not before the old one has let go of its file: it writes his work down on the way out. No copy, no new version.
    let copies = placed.and_then(|()| again_and_again(|| before::copy(&folder)));
    if let Err(why) = &copies {
        log::error!("his work could not be copied, or the new version not put in place: {why}");
    }
    let up = copies.is_ok() && comes_up(program, &folder, time);
    // Read now: the new one may have written in it as well.
    let mut state = State::read(&folder);
    if up {
        state.came_up();
    } else {
        let _ = again_and_again(|| put(old, program));
        match &copies {
            Ok(copies) => {
                state.did_not_come_up();
                if let Err(why) = before::put_back(copies) {
                    log::error!("not all of his work could be put back as it was: {why}");
                }
            }
            Err(_) => state.was_not_placed(),
        }
    }
    state.write(&folder);
    let _ = fs::remove_file(&next);
    if !up {
        let _ = Command::new(program).spawn();
    }
}

/// Whole or not at all, also when the power goes: there is always a program that can be started.
fn put(from: &Path, to: &Path) -> io::Result<()> {
    let new = to.with_extension("new");
    fs::copy(from, &new)?;
    fs::OpenOptions::new().write(true).open(&new)?.sync_all()?;
    fs::rename(&new, to)
}

fn again_and_again<T>(mut what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let began = Instant::now();
    loop {
        match what() {
            Err(why) if why.kind() != io::ErrorKind::NotFound && began.elapsed() < TIME_TO_CLOSE => {
                std::thread::sleep(LOOK)
            }
            done => return done,
        }
    }
}

fn comes_up(program: &Path, folder: &Path, time: Duration) -> bool {
    let Ok(mut child) = again_and_again(|| Command::new(program).spawn()) else { return false };
    let began = Instant::now();
    loop {
        if folder.join(UP).exists() {
            return true;
        }
        match child.try_wait() {
            Ok(None) if began.elapsed() < time => std::thread::sleep(LOOK),
            // He closed it at once himself.
            Ok(Some(status)) => return status.success(),
            _ => return stop(&mut child),
        }
    }
}

fn stop(child: &mut Child) -> bool {
    let _ = child.kill();
    let _ = child.wait();
    false
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Channel, Entry};
    use std::os::unix::fs::PermissionsExt;

    /// Programs here are small scripts that do what the real one would.
    fn script(path: &Path, does: &str) {
        fs::write(path, format!("#!/bin/sh\n{does}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `next` = what the new one does. Empty = it is gone.
    fn change_to(name: &str, next: &str) -> (State, String) {
        let folder = std::env::temp_dir().join(format!("app_update_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let updates = folder.join(FOLDER);
        fs::create_dir_all(&updates).unwrap();
        let (program, old) = (folder.join("app.exe"), updates.join("previous.exe"));
        let says = |what: &str| format!("echo {what} >> \"$(dirname \"$0\")/ran\"");
        script(&program, &says("old"));
        fs::copy(&program, &old).unwrap();
        if !next.is_empty() {
            let writes = "echo new | tr -d '\\n' > \"$(dirname \"$0\")/work\"";
            script(&waiting(&updates), &format!("{}\n{writes}\n{next}", says("new")));
        }
        let entry = Entry { commit: "c2".into(), channel: Channel::Experimental, at: 1, words: vec!["new".into()] };
        State { coming: Some(entry), ..State::default() }.write(&updates);
        fs::write(folder.join("work"), "old").unwrap();
        before::tell(&updates, &[folder.join("work")]);
        change(&program, &old, Duration::from_secs(1));
        // The last one that was started may still be writing.
        std::thread::sleep(Duration::from_millis(300));
        let ran = fs::read_to_string(folder.join("ran")).unwrap_or_default().replace('\n', " ");
        let state = State::read(&updates);
        let work = fs::read_to_string(folder.join("work")).unwrap();
        assert_eq!(work, if state.history.is_empty() { "old" } else { "new" }, "his work goes with the version");
        fs::remove_dir_all(&folder).unwrap();
        (state, ran)
    }

    #[test]
    fn a_new_version_that_comes_up_stays() {
        let (state, ran) = change_to("good", "touch \"$(dirname \"$0\")/updates/is_up\"; sleep 0.1");
        assert_eq!(ran, "new ");
        assert_eq!((state.history.len(), state.bad.len(), state.went_back), (1, 0, None));
    }

    #[test]
    fn after_a_crash_the_old_version_is_back_and_the_new_one_marked() {
        let (state, ran) = change_to("crash", "exit 3");
        assert_eq!(ran, "new old ");
        assert_eq!((state.history.len(), state.bad, state.went_back), (0, vec!["c2".into()], Some("c2".into())));
    }

    #[test]
    fn one_that_can_not_be_put_in_place_is_not_called_bad() {
        let (state, ran) = change_to("gone", "");
        assert_eq!((ran.as_str(), state.bad.len(), state.went_back, state.not_placed), ("old ", 0, None, true));
    }

    #[test]
    fn a_new_version_that_hangs_is_stopped() {
        let (state, ran) = change_to("hang", "exec sleep 60");
        assert_eq!((ran.as_str(), state.bad.len()), ("new old ", 1));
    }
}
