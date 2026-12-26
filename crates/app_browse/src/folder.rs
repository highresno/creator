//! Reads a folder on another thread, and all that lies below it when he searches.

use crate::{Item, SortBy, Trouble, Wake, sort};
use std::fs::{self, DirEntry, Metadata};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// More than this is of no use to him in one list.
pub const MOST: usize = 50_000;

/// What he has found so far is shown this soon, and then each time after twice as long.
const FIRST: Duration = Duration::from_millis(80);

/// Does a name fit what he searches for?
pub type Fits = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// What is to be read.
#[derive(Clone)]
pub struct Look {
    pub folder: PathBuf,
    pub by: SortBy,
    pub down: bool,
    /// Also what lies in the folders in it, however deep.
    pub below: bool,
    /// Only names that fit, here and below.
    pub fits: Option<Fits>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Reading,
    Done,
    /// There is more than [`MOST`].
    Cut,
    Failed(Trouble),
}

type Found = (Vec<Arc<Item>>, State);

/// One folder at a time. A new one is asked for before the last has answered when that is on a slow drive: its answer is
/// then never heard.
pub struct Reader {
    wake: Wake,
    /// In the order they are shown.
    pub items: Vec<Arc<Item>>,
    pub state: State,
    /// Goes up each time there is something else in `items`.
    pub round: u64,
    running: Option<(Receiver<Found>, Arc<AtomicBool>)>,
    /// He sees what was there until all has been read again.
    again: bool,
    began: Instant,
}

impl Reader {
    pub fn new(wake: Wake) -> Self {
        let began = Instant::now();
        Self { wake, items: Vec::new(), state: State::Done, round: 0, running: None, again: false, began }
    }

    /// `again` = the same as before, for something may have changed on the disk.
    pub fn read(&mut self, look: Look, again: bool) {
        self.stop();
        self.again = again && !matches!(self.state, State::Failed(_));
        if !self.again {
            self.items.clear();
            self.round += 1;
        }
        (self.state, self.began) = (State::Reading, Instant::now());
        let (send, found) = channel();
        let stopped = Arc::new(AtomicBool::new(false));
        self.running = Some((found, Arc::clone(&stopped)));
        let run = Run { stopped, wake: Arc::clone(&self.wake), send, look, found: Vec::new() };
        std::thread::spawn(move || run.all());
    }

    pub fn stop(&mut self) {
        if let Some((_, stopped)) = self.running.take() {
            stopped.store(true, Ordering::Relaxed);
        }
    }

    /// Takes in what has been found. `true` = there is something new.
    pub fn take(&mut self) -> bool {
        let Some((found, _)) = &self.running else { return false };
        let Some((items, state)) = found.try_iter().last() else { return false };
        if state != State::Reading {
            self.running = None;
        } else if self.again {
            return false;
        }
        self.state = state;
        self.items = items;
        self.round += 1;
        true
    }

    /// It has taken so long that he should know.
    pub fn is_slow(&self) -> bool {
        self.state == State::Reading && self.began.elapsed() > Duration::from_millis(400)
    }

    pub fn sort(&mut self, by: SortBy, down: bool) {
        sort(&mut self.items, by, down);
        self.round += 1;
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Run {
    stopped: Arc<AtomicBool>,
    wake: Wake,
    send: Sender<Found>,
    look: Look,
    found: Vec<Arc<Item>>,
}

impl Run {
    fn all(mut self) {
        let (mut wait, mut last) = (FIRST, Instant::now());
        let mut folders = vec![self.look.folder.clone()];
        let mut state = State::Done;
        let mut is_first = true;
        while let Some(folder) = folders.pop() {
            let entries = match fs::read_dir(&folder) {
                Ok(entries) => entries,
                Err(why) if is_first => return self.tell(State::Failed(Trouble::of(&why))),
                // One he may not look into is no reason to stop.
                Err(_) => continue,
            };
            is_first = false;
            for entry in entries.flatten() {
                if self.stopped.load(Ordering::Relaxed) {
                    return;
                }
                self.one(&entry, &mut folders);
                if last.elapsed() > wait {
                    self.tell(State::Reading);
                    (wait, last) = (wait * 2, Instant::now());
                }
            }
            if self.found.len() >= MOST {
                state = State::Cut;
                break;
            }
        }
        self.tell(state);
    }

    fn one(&mut self, entry: &DirEntry, folders: &mut Vec<PathBuf>) {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        let Ok(own) = entry.metadata() else { return };
        if is_hidden(&name, &own) || self.found.len() >= MOST {
            return;
        }
        let is_link = own.is_symlink();
        // What a link leads to may be gone.
        let about = if is_link { fs::metadata(&path).unwrap_or(own) } else { own };
        let goes_below = self.look.below || self.look.fits.is_some();
        // A link may lead back up, and then there would be no end.
        if about.is_dir() && goes_below && !is_link {
            folders.push(path.clone());
        }
        let is_wanted = match &self.look.fits {
            Some(fits) => fits(&name),
            None => !(self.look.below && about.is_dir()),
        };
        if is_wanted {
            self.found.push(Arc::new(Item::new(path, name, &about)));
        }
    }

    fn tell(&mut self, state: State) {
        sort(&mut self.found, self.look.by, self.look.down);
        // Nobody listens any more: he has gone on to another folder.
        _ = self.send.send((self.found.clone(), state));
        if !self.stopped.load(Ordering::Relaxed) {
            (self.wake)();
        }
    }
}

#[cfg(windows)]
fn is_hidden(name: &str, about: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    /// Hidden, or a part of Windows itself.
    const HIDDEN: u32 = 0x2 | 0x4;
    name.starts_with('.') || about.file_attributes() & HIDDEN != 0
}

#[cfg(not(windows))]
fn is_hidden(name: &str, _: &Metadata) -> bool {
    name.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(look: Look) -> Reader {
        let mut reader = Reader::new(Arc::new(|| {}));
        reader.read(look, false);
        while reader.state == State::Reading {
            reader.take();
            std::thread::sleep(Duration::from_millis(2));
        }
        reader
    }

    #[test]
    fn a_folder_is_read_and_what_is_below_is_found() {
        let folder = std::env::temp_dir().join(format!("app_browse_folder_{}", std::process::id()));
        fs::create_dir_all(folder.join("Day 2/sound")).unwrap();
        for name in ["b.mov", "a.mov", ".hidden", "Day 2/boat.mov", "Day 2/sound/boat.wav"] {
            fs::write(folder.join(name), "x").unwrap();
        }
        let look = Look { folder: folder.clone(), by: SortBy::Name, down: false, below: false, fits: None };
        let names = |r: &Reader| r.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&read(look.clone())), ["Day 2", "a.mov", "b.mov"]);
        assert_eq!(names(&read(Look { below: true, ..look.clone() })), ["a.mov", "b.mov", "boat.mov", "boat.wav"]);
        let fits: Fits = Arc::new(|name| name.contains("boat"));
        assert_eq!(names(&read(Look { fits: Some(fits), ..look.clone() })), ["boat.mov", "boat.wav"]);
        let gone = read(Look { folder: folder.join("gone"), ..look });
        assert_eq!(gone.state, State::Failed(Trouble::Gone));
        fs::remove_dir_all(&folder).unwrap();
    }
}
