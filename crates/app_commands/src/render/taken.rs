//! Which names are taken in the folders films go to, so that the list says what each file will be called. A drive can be
//! slow or far away, so it is looked at on another thread, and only for as long as somebody asks. When a film is asked
//! for the disk itself is asked once more.

use app_browse::Wake;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// So long what was seen counts.
const FRESH: Duration = Duration::from_secs(2);

/// The names in a folder, in small letters.
type Names = HashSet<String>;

pub struct Taken {
    known: HashMap<PathBuf, (Instant, Names)>,
    looking: HashSet<PathBuf>,
    send: Sender<(PathBuf, Names)>,
    seen: Receiver<(PathBuf, Names)>,
    wake: Wake,
    /// Another number when something is new.
    pub(super) turn: u64,
}

impl Default for Taken {
    fn default() -> Self {
        Self::new(Arc::new(|| {}))
    }
}

fn small(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

impl Taken {
    /// `wake` draws the window again when something is new.
    pub fn new(wake: Wake) -> Self {
        let (send, seen) = channel();
        Self { known: HashMap::new(), looking: HashSet::new(), send, seen, wake, turn: 0 }
    }

    /// As far as it is known.
    pub(super) fn has(&self, path: &Path) -> bool {
        path.parent().and_then(|f| self.known.get(f)).is_some_and(|(_, names)| names.contains(&small(path)))
    }

    /// Each frame: looks into these folders when it is some time since.
    pub(super) fn look<'a>(&mut self, folders: impl IntoIterator<Item = &'a Path>) {
        for (folder, names) in self.seen.try_iter() {
            self.looking.remove(&folder);
            if self.known.get(&folder).is_none_or(|(_, before)| *before != names) {
                self.turn += 1;
            }
            self.known.insert(folder, (Instant::now(), names));
        }
        for folder in folders {
            let is_fresh = self.known.get(folder).is_some_and(|(at, _)| at.elapsed() < FRESH);
            if is_fresh || !folder.is_absolute() || !self.looking.insert(folder.to_path_buf()) {
                continue;
            }
            let (folder, send, wake) = (folder.to_path_buf(), self.send.clone(), Arc::clone(&self.wake));
            std::thread::spawn(move || {
                let all = std::fs::read_dir(&folder).into_iter().flatten().filter_map(Result::ok);
                let names = all.map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
                if send.send((folder, names)).is_ok() {
                    wake();
                }
            });
        }
    }
}
