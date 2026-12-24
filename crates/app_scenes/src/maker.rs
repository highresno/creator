//! The 3D program without a window: started when it is needed, asked one thing at a time, started again when it dies.

use crate::fault::SceneFault;
use crate::hub::{Hub, MakerLine};
use crate::program::SceneProgram;
use crate::wire::Said;
use app_line::send;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Child;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// A big program with many add-ons on a cold disk.
const START_WITHIN: Duration = Duration::from_secs(120);
/// How soon it is noticed that nobody wants the answer any more.
const LOOK_EVERY: Duration = Duration::from_millis(50);

pub(crate) struct Maker {
    child: Child,
    line: MakerLine,
    next: u64,
}

#[derive(Debug)]
pub(crate) enum MakerFault {
    /// It said no, and is ready for the next.
    Refused(SceneFault),
    /// It died.
    Gone,
    /// We stopped it.
    Stopped,
}

impl Maker {
    pub fn start(
        hub: &Hub,
        program: &SceneProgram,
        script: &Path,
        log: &Path,
        stop: impl Fn() -> bool,
    ) -> Result<Self, SceneFault> {
        let calls = hub.expect_maker();
        let about = |why: String| SceneFault::NotStarted(format!("{}: {why}", program.path().display()));
        let mut child = program.start(script, &hub.way_in(), log).map_err(|e| about(e.to_string()))?;
        let began = Instant::now();
        let fault = loop {
            match calls.recv_timeout(LOOK_EVERY) {
                Ok(line) => return Ok(Self { child, line, next: 1 }),
                Err(RecvTimeoutError::Disconnected) => break about("it did not call in".to_owned()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if stop() {
                break SceneFault::Canceled;
            }
            if let Ok(Some(end)) = child.try_wait() {
                break about(format!("it ended with {end}. What it said is in {}", log.display()));
            }
            if began.elapsed() > START_WITHIN {
                break about("it did not call in".to_owned());
            }
        };
        end(&mut child);
        Err(fault)
    }

    /// Waits for the answer, however long a picture takes. `ask` is an object.
    pub fn ask(&mut self, mut ask: Value, stop: impl Fn() -> bool) -> Result<Value, MakerFault> {
        let id = self.next;
        self.next += 1;
        if let Some(ask) = ask.as_object_mut() {
            ask.insert("id".to_owned(), json!(id));
        }
        send(&mut self.line.to, &ask).map_err(|_| MakerFault::Gone)?;
        loop {
            match self.line.said.recv_timeout(LOOK_EVERY) {
                Ok(Said::Done { id: of, answer }) if of == id => return Ok(answer),
                Ok(Said::Failed { id: of, code, about }) if of == id => {
                    return Err(MakerFault::Refused(SceneFault::of(&code, about)));
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(MakerFault::Gone),
                Err(RecvTimeoutError::Timeout) if stop() => return Err(MakerFault::Stopped),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Drop for Maker {
    fn drop(&mut self) {
        end(&mut self.child);
    }
}

fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
