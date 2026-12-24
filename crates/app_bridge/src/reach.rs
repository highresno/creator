//! Reaches the app, and starts it when it is closed.

use app_line::for_ai::{self, About, Answer};
use serde_json::Value;
use std::io;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A cold start with a large project.
const START_WITHIN: Duration = Duration::from_secs(60);
const LOOK_EVERY: Duration = Duration::from_millis(200);

pub(crate) struct Reach<Start> {
    folder: PathBuf,
    start: Start,
    /// Held by the one that starts the app: others wait for it instead of starting it too.
    starting: Mutex<()>,
}

impl<Start: Fn(&Path) -> io::Result<()>> Reach<Start> {
    pub fn new(folder: &Path, start: Start) -> Self {
        Self { folder: folder.to_path_buf(), start, starting: Mutex::default() }
    }

    pub fn about(&self) -> Option<About> {
        About::read(&self.folder).ok()
    }

    /// `is_wanted` is shown the line when it is open, and says whether the answer is still wanted.
    pub fn use_tool(&self, tool: &str, args: Value, is_wanted: &dyn Fn(&TcpStream) -> bool) -> Answer {
        let Some(about) = self.about() else {
            return Answer::error("The app has not been connected yet. Ask the user to do it in the app's settings.");
        };
        let name = &about.name;
        if !about.is_on {
            return Answer::error(format!(
                "The user has turned this off. Ask them to turn it on in the settings of {name} if they want it."
            ));
        }
        let mut line = match self.open(&about, tool, args) {
            Ok(line) => line,
            Err(why) => return Answer::error(format!("{name} could not be reached: {why}")),
        };
        if !is_wanted(&line) {
            return Answer::error("canceled");
        }
        for_ai::answer(&mut line).unwrap_or_else(|_| {
            Answer::error(format!(
                "{name} closed before it answered. The change may or may not have been made: read the project again first."
            ))
        })
    }

    fn open(&self, about: &About, tool: &str, args: Value) -> io::Result<TcpStream> {
        let call = |args| for_ai::call(&self.folder, tool, args);
        if let Ok(line) = call(args.clone()) {
            return Ok(line);
        }
        let _only = self.starting.lock().unwrap_or_else(PoisonError::into_inner);
        if let Ok(line) = call(args.clone()) {
            return Ok(line);
        }
        (self.start)(&about.program)?;
        let began = Instant::now();
        loop {
            std::thread::sleep(LOOK_EVERY);
            match call(args.clone()) {
                Err(_) if began.elapsed() < START_WITHIN => {}
                Err(_) => return Err(io::Error::other("it was started, but does not answer")),
                line => return line,
            }
        }
    }
}

/// Starts the app so that it stays open when the AI's program ends.
pub fn start(program: &Path) -> io::Result<()> {
    if !program.is_file() {
        return Err(io::Error::other("it is not where it was. Ask the user to open it once"));
    }
    // What the AI's program starts is ended with it. What the file explorer starts is not.
    let mut run = if cfg!(windows) { Command::new("explorer") } else { Command::new(program) };
    if cfg!(windows) {
        run.arg(program);
    }
    run.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(drop)
}
