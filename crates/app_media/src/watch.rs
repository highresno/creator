use crate::MediaError;
use crate::files::Wake;
use crate::sequence::Sequence;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

/// So often the disk is asked. A missing disk can take long to answer, so it is on a thread of its own.
const EVERY: Duration = Duration::from_secs(2);

/// Notices files that go missing, come back or are changed. Without its thread it looks when it is told which files.
#[derive(Default)]
pub(crate) struct Watch {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    files: BTreeMap<PathBuf, Seen>,
    changed: Vec<PathBuf>,
    /// Goes up when the disk is not as it was.
    round: u64,
    /// New files nobody has looked for yet.
    is_new: bool,
    closing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Seen {
    #[default]
    NotYet,
    Missing,
    There(Option<SystemTime>, u64),
}

impl Watch {
    pub fn start(wake: Wake) -> Result<Self, MediaError> {
        let shared = Arc::<Shared>::default();
        let own = shared.clone();
        let worker = crate::thread("watch files", move || own.work(&wake))?;
        Ok(Self { shared, worker: Some(worker) })
    }

    pub fn these(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let mut state = self.shared.lock();
        let mut before = std::mem::take(&mut state.files);
        state.files = paths.into_iter().map(|p| before.remove_entry(&p).unwrap_or((p, Seen::NotYet))).collect();
        state.is_new = state.files.values().any(|s| *s == Seen::NotYet);
        let is_new = state.is_new;
        drop(state);
        if is_new && self.worker.is_none() {
            self.shared.look();
        } else if is_new {
            self.shared.changed.notify_all();
        }
    }

    pub fn is_missing(&self, path: &Path) -> bool {
        self.shared.lock().files.get(path) == Some(&Seen::Missing)
    }

    pub fn round(&self) -> u64 {
        self.shared.lock().round
    }

    pub fn take_changed(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.shared.lock().changed)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.shared.lock().closing = true;
        self.shared.changed.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self, wake: &Wake) {
        let mut state = self.lock();
        while !state.closing {
            if !state.is_new {
                state = self.changed.wait_timeout(state, EVERY).unwrap_or_else(PoisonError::into_inner).0;
                if state.closing {
                    return;
                }
            }
            state.is_new = false;
            drop(state);
            if self.look() {
                wake();
            }
            state = self.lock();
        }
    }

    /// Asks the disk about every file, without holding anybody up. Says whether something is different.
    fn look(&self) -> bool {
        let paths: Vec<PathBuf> = self.lock().files.keys().cloned().collect();
        let seen: Vec<_> = paths.into_iter().map(|p| (see(&p), p)).collect();
        let mut guard = self.lock();
        let state = &mut *guard;
        let mut different = false;
        for (now, path) in seen {
            let Some(before) = state.files.get_mut(&path) else { continue };
            let was = std::mem::replace(before, now);
            if was != now && was != Seen::NotYet {
                state.changed.push(path);
            }
            different |= was != now;
        }
        state.round += u64::from(different);
        different
    }
}

fn see(path: &Path) -> Seen {
    let Some(sequence) = Sequence::of(path) else { return see_file(path) };
    // Not every picture every time: when one comes, goes or is written over, the first, the last or the folder changes.
    let ends = [see_file(&sequence.picture(0)), see_file(&sequence.picture(sequence.frames() - 1))];
    let folder = path.parent().and_then(|f| f.metadata().ok()?.modified().ok());
    match ends {
        [Seen::There(first, bytes), Seen::There(last, more)] => Seen::There(folder.max(first).max(last), bytes + more),
        _ => Seen::Missing,
    }
}

fn see_file(path: &Path) -> Seen {
    match path.metadata() {
        Ok(facts) if facts.is_file() => Seen::There(facts.modified().ok(), facts.len()),
        _ => Seen::Missing,
    }
}
