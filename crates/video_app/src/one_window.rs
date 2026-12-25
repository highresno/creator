//! The app is open once. Two of them would write over each other's work, and an update could not take the place of a
//! program that another window still runs. Opening it again brings forward the one that is there.

use app_ui_kit::Context;
use eframe::egui::ViewportCommand;
use std::fs::{self, File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(200);
/// One that closes may still be writing.
const PATIENCE: Duration = Duration::from_secs(20);

pub struct OneWindow {
    /// The system lets go of it when the app ends, in whatever way. `None` = the disk gave no lock.
    lock: Option<File>,
    /// There while another start asks this one to come forward.
    asked: PathBuf,
}

/// Between the window and the one who watches for other starts. When the app closes it does not come forward any more,
/// and the next one waits until it is gone.
#[derive(Clone, Default)]
pub struct Leaving {
    is_leaving: Arc<AtomicBool>,
    /// The files other starts were for.
    files: Arc<Mutex<Vec<PathBuf>>>,
}

impl Leaving {
    pub fn now(&self) {
        self.is_leaving.store(true, Ordering::Relaxed);
    }

    /// What he has opened with the app from outside since last time.
    pub fn take_files(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.files.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl OneWindow {
    /// `None` = the app is open already and has come forward.
    /// `files` = what he wants to open. The one that is open gets them.
    pub fn open(folder: &Path, files: &[PathBuf]) -> Option<Self> {
        Self::open_within(folder, files, PATIENCE)
    }

    fn open_within(folder: &Path, files: &[PathBuf], patience: Duration) -> Option<Self> {
        let asked = folder.join("come_forward");
        let file = fs::create_dir_all(folder).and_then(|()| File::create(folder.join("app.lock")));
        let Ok(file) = file else { return Some(Self { lock: None, asked }) };
        let began = Instant::now();
        let mut has_asked = false;
        loop {
            match file.try_lock() {
                Ok(()) => {
                    let _ = fs::remove_file(&asked);
                    return Some(Self { lock: Some(file), asked });
                }
                Err(TryLockError::Error(_)) => return Some(Self { lock: None, asked }),
                Err(TryLockError::WouldBlock) => {}
            }
            if !has_asked {
                has_asked = ask(&asked, files).is_ok();
            } else if !asked.exists() {
                return None;
            }
            if began.elapsed() > patience {
                return None;
            }
            std::thread::sleep(LOOK);
        }
    }

    /// From now on it comes forward when it is asked to.
    pub fn watch(self, ctx: &Context) -> Leaving {
        let ctx = ctx.clone();
        self.watch_with(move || {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        })
    }

    fn watch_with(self, forward: impl Fn() + Send + 'static) -> Leaving {
        let leaving = Leaving::default();
        let stop = leaving.clone();
        std::thread::spawn(move || {
            // Held here until the app has ended.
            let _lock = self.lock;
            loop {
                std::thread::sleep(LOOK);
                if stop.is_leaving.load(Ordering::Relaxed) || !self.asked.exists() {
                    continue;
                }
                let files = fs::read_to_string(&self.asked).unwrap_or_default();
                if fs::remove_file(&self.asked).is_ok() {
                    let files = files.lines().filter(|l| !l.is_empty()).map(PathBuf::from);
                    stop.files.lock().unwrap_or_else(PoisonError::into_inner).extend(files);
                    forward();
                }
            }
        });
        leaving
    }
}

/// Whole at once, so that the other never reads half of it. One file on each line.
fn ask(asked: &Path, files: &[PathBuf]) -> std::io::Result<()> {
    let half = asked.with_extension("new");
    let mut file = File::create(&half)?;
    files.iter().try_for_each(|f| writeln!(file, "{}", f.display()))?;
    fs::rename(half, asked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_second_one_brings_the_first_forward_and_waits_for_one_that_leaves() {
        let folder = std::env::temp_dir().join(format!("video_app_one_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let first = OneWindow::open(&folder, &[]).unwrap();
        let came = Arc::new(AtomicUsize::new(0));
        let count = came.clone();
        let leaving = first.watch_with(move || _ = count.fetch_add(1, Ordering::Relaxed));
        let film = PathBuf::from("/films/my film.create");
        assert!(OneWindow::open(&folder, std::slice::from_ref(&film)).is_none());
        // The second one goes as soon as its question is taken, and the first may not have read it to the end yet.
        let began = Instant::now();
        while came.load(Ordering::Relaxed) == 0 && began.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!((leaving.take_files(), leaving.take_files()), (vec![film], Vec::new()));
        assert_eq!(came.load(Ordering::Relaxed), 1);
        leaving.now();
        assert!(OneWindow::open_within(&folder, &[], Duration::from_millis(500)).is_none(), "it still runs");
        assert_eq!(came.load(Ordering::Relaxed), 1);
    }
}
