//! What happened, in a file beside his work: what was run, what failed, which graphics card. So a fault he sees can be
//! found afterwards without him having to explain it.

use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

struct LogFile {
    file: Mutex<File>,
    started: Instant,
}

impl Log for LogFile {
    fn enabled(&self, about: &Metadata<'_>) -> bool {
        // Ours, and only warnings from what we build on.
        let ours = about.target().starts_with("app_") || about.target().starts_with("video_app");
        about.level() <= if ours { LevelFilter::Info } else { LevelFilter::Warn }
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            let seconds = self.started.elapsed().as_secs_f64();
            let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
            // A log that can not be written has nowhere to say so.
            let _ = writeln!(file, "{seconds:9.3} {:5} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

/// `log.txt` is this run, `log.before.txt` the one before it: after a crash he has usually started again.
pub fn write_log_in(folder: &Path) {
    let now = folder.join("log.txt");
    let opened = fs::create_dir_all(folder).and_then(|()| {
        let _ = fs::rename(&now, folder.join("log.before.txt"));
        File::create(&now)
    });
    let Ok(file) = opened else { return };
    let logger = LogFile { file: Mutex::new(file), started: Instant::now() };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(LevelFilter::Info);
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |what| {
            log::error!("crashed: {what}");
            usual(what);
        }));
        log::info!("version {}", env!("CARGO_PKG_VERSION"));
    }
}
