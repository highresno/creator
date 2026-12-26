//! The drives of the computer. Each is asked on a thread of its own: one that is gone may take half a minute to say so.

use crate::Wake;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Drive {
    pub path: PathBuf,
    /// `D:`
    pub letter: String,
    /// What he has called it. May be empty.
    pub name: String,
    /// In bytes. `None` = not known.
    pub free: Option<u64>,
    pub is_offline: bool,
}

/// The room left on the drive a folder is on, in bytes. `None` = not known. Asks the drive, so not on the thread of the
/// window.
pub fn free_on(folder: &std::path::Path) -> Option<u64> {
    system::free_on(folder)
}

/// One that has not answered by then is taken for gone, until it does.
const LATE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Drives {
    pub list: Vec<Drive>,
    answers: Option<(Receiver<Answer>, Instant)>,
    waits: Vec<PathBuf>,
}

enum Answer {
    /// All there are, before any of them has said anything.
    All(Vec<Drive>),
    One(Drive),
    /// A slot without a card in it.
    Empty(PathBuf),
}

impl Drives {
    /// Asks again. What was known stays until there is something new.
    pub fn look(&mut self, wake: &Wake) {
        let (send, answers) = channel();
        self.answers = Some((answers, Instant::now()));
        let wake = wake.clone();
        std::thread::spawn(move || {
            let all = system::all();
            // Nobody listens any more: he has asked again, or the window is closed.
            _ = send.send(Answer::All(all.clone()));
            wake();
            for drive in all {
                let (send, wake): (Sender<Answer>, Wake) = (send.clone(), wake.clone());
                std::thread::spawn(move || {
                    let path = drive.path.clone();
                    _ = send.send(system::ask(drive).map_or(Answer::Empty(path), Answer::One));
                    wake();
                });
            }
        });
    }

    pub fn take(&mut self) {
        let Some((answers, asked)) = &self.answers else { return };
        for answer in answers.try_iter() {
            match answer {
                Answer::All(all) => {
                    self.waits = all.iter().map(|d| d.path.clone()).collect();
                    let known = |new: Drive| self.list.iter().find(|d| d.path == new.path).cloned().unwrap_or(new);
                    self.list = all.into_iter().map(known).collect();
                }
                Answer::One(drive) => {
                    self.waits.retain(|p| *p != drive.path);
                    self.list.iter_mut().filter(|d| d.path == drive.path).for_each(|d| *d = drive.clone());
                }
                Answer::Empty(path) => {
                    self.waits.retain(|p| *p != path);
                    self.list.retain(|d| d.path != path);
                }
            }
        }
        if asked.elapsed() > LATE {
            let late = |d: &&mut Drive| self.waits.contains(&d.path);
            self.list.iter_mut().filter(late).for_each(|d| d.is_offline = true);
        }
    }

    /// Some have not answered yet: look again soon.
    pub fn is_waiting(&self) -> bool {
        self.answers.as_ref().is_some_and(|(_, asked)| asked.elapsed() <= LATE) && !self.waits.is_empty()
    }
}

#[cfg(windows)]
mod system {
    use super::Drive;
    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use winsafe::{self as w, co};

    fn drive(letter: char) -> Drive {
        let letter = format!("{letter}:");
        Drive { path: PathBuf::from(format!("{letter}\\")), letter, ..Drive::default() }
    }

    pub fn all() -> Vec<Drive> {
        let there = w::GetLogicalDrives();
        let mut letters: BTreeSet<char> =
            ('A'..='Z').enumerate().filter(|(n, _)| there & (1 << n) != 0).map(|(_, letter)| letter).collect();
        letters.extend(remembered());
        letters.into_iter().map(drive).collect()
    }

    /// Network drives he has given a letter, also those that are not connected now.
    fn remembered() -> Vec<char> {
        let (options, rights) = (co::REG_OPTION::default(), co::KEY::READ);
        let Ok(key) = w::HKEY::CURRENT_USER.RegOpenKeyEx(Some("Network"), options, rights) else { return Vec::new() };
        let Ok(names) = key.RegEnumKeyEx() else { return Vec::new() };
        names.flatten().filter_map(|name| name.chars().next()).map(|c| c.to_ascii_uppercase()).collect()
    }

    /// `\\server\films` is called `films`.
    fn network_name(letter: &str) -> Option<String> {
        let key = format!("Network\\{}", letter.trim_end_matches(':'));
        let path = w::HKEY::CURRENT_USER.RegGetValue(Some(&key), Some("RemotePath"), co::RRF::RT_REG_SZ).ok()?;
        let w::RegistryValue::Sz(path) = path else { return None };
        path.rsplit('\\').next().filter(|n| !n.is_empty()).map(str::to_owned)
    }

    pub fn free_on(folder: &std::path::Path) -> Option<u64> {
        let mut free = 0;
        w::GetDiskFreeSpaceEx(Some(&folder.to_string_lossy()), Some(&mut free), None, None).ok()?;
        Some(free)
    }

    /// `None` = there is nothing in it.
    pub fn ask(drive: Drive) -> Option<Drive> {
        let root = drive.path.to_string_lossy().into_owned();
        let kind = w::GetDriveType(Some(&root));
        let mut name = String::new();
        let is_there = w::GetVolumeInformation(Some(&root), Some(&mut name), None, None, None, None).is_ok();
        if !is_there && [co::DRIVE::REMOVABLE, co::DRIVE::CDROM].contains(&kind) {
            return None;
        }
        let mut free = 0;
        let knows = is_there && w::GetDiskFreeSpaceEx(Some(&root), Some(&mut free), None, None).is_ok();
        let name = network_name(&drive.letter).unwrap_or(name);
        Some(Drive { name, free: knows.then_some(free), is_offline: !is_there, ..drive })
    }
}

#[cfg(not(windows))]
mod system {
    use super::Drive;
    use std::path::{Path, PathBuf};

    pub fn free_on(_: &Path) -> Option<u64> {
        None
    }

    pub fn all() -> Vec<Drive> {
        vec![Drive { path: PathBuf::from("/"), letter: "/".to_owned(), ..Drive::default() }]
    }

    pub fn ask(drive: Drive) -> Option<Drive> {
        let is_offline = !drive.path.is_dir();
        Some(Drive { is_offline, ..drive })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn the_drive_with_the_system_is_there() {
        let mut drives = Drives::default();
        drives.look(&(Arc::new(|| {}) as Wake));
        let began = Instant::now();
        while (drives.list.is_empty() || drives.is_waiting()) && began.elapsed() < Duration::from_secs(20) {
            drives.take();
            std::thread::sleep(Duration::from_millis(5));
        }
        let here = std::env::temp_dir();
        let own = drives.list.iter().find(|d| crate::below(&here, &d.path)).unwrap();
        assert!(!own.is_offline && (own.free.is_some() || !cfg!(windows)), "{own:?}");
    }
}
