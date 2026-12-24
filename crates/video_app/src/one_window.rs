//! The app is open once. Two of them would write over each other's work, and an update could not take the place of a
//! program that another window still runs. Opening it again brings forward the one that is there.

use app_ui_kit::Context;
use eframe::egui::ViewportCommand;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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

/// The app closes: it does not come forward any more, and the next one waits until it is gone.
#[derive(Clone, Default)]
pub struct Leaving(Arc<AtomicBool>);

impl Leaving {
    pub fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl OneWindow {
    /// `None` = the app is open already and has come forward.
    pub fn open(folder: &Path) -> Option<Self> {
        Self::open_within(folder, PATIENCE)
    }

    fn open_within(folder: &Path, patience: Duration) -> Option<Self> {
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
                has_asked = fs::write(&asked, "").is_ok();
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
                if !stop.0.load(Ordering::Relaxed) && self.asked.exists() && fs::remove_file(&self.asked).is_ok() {
                    forward();
                }
            }
        });
        leaving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_second_one_brings_the_first_forward_and_waits_for_one_that_leaves() {
        let folder = std::env::temp_dir().join(format!("video_app_one_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let first = OneWindow::open(&folder).unwrap();
        let came = Arc::new(AtomicUsize::new(0));
        let count = came.clone();
        let leaving = first.watch_with(move || _ = count.fetch_add(1, Ordering::Relaxed));
        assert!(OneWindow::open(&folder).is_none());
        assert_eq!(came.load(Ordering::Relaxed), 1);
        leaving.now();
        assert!(OneWindow::open_within(&folder, Duration::from_millis(500)).is_none(), "it still runs");
        assert_eq!(came.load(Ordering::Relaxed), 1);
    }
}
