//! What the panels want to know from the link. Nothing here waits unless it says so.

use crate::fault::SceneFault;
use crate::install::install_addon;
use crate::link::SceneLink;
use crate::runs::SceneRun;
use app_media::Picture;
use app_project::MediaItem;
use app_time::Frame;
use std::path::Path;
use std::sync::Arc;

/// How far the frames a film needs of one scene are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunState {
    pub run: SceneRun,
    /// So many are not made as finals.
    pub left: usize,
    pub fault: Option<SceneFault>,
    /// Pictures and libraries the file uses that are not on the disk.
    pub missing: Vec<String>,
}

impl RunState {
    /// The 3D program can go on with it.
    pub fn can_be_made(&self) -> bool {
        self.left > 0 && self.fault.is_none()
    }
}

/// A picture that is being made, for one who waits.
#[derive(Debug, Clone, PartialEq)]
pub struct Making {
    pub scene: String,
    pub frame: i64,
    pub seconds: f64,
}

impl SceneLink {
    /// For small pictures in lists: the picture if it is here, else it is made after all that the viewer needs.
    pub fn glance(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, SceneFault>> {
        self.look_at(item, frame, false)
    }

    /// What went wrong since this was asked last: in which scene, and what.
    pub fn take_news(&self) -> Vec<(String, SceneFault)> {
        std::mem::take(&mut self.shared.lock().news)
    }

    /// What files use that is not on the disk, since this was asked last.
    pub fn take_missing(&self) -> Vec<(Arc<Path>, Vec<String>)> {
        std::mem::take(&mut self.shared.lock().new_missing)
    }

    /// The picture the 3D program is at now. A picture may take an hour, so nobody but he can say when it is too long.
    pub fn making(&self) -> Option<Making> {
        let state = self.shared.lock();
        let (shot, since) = state.making.as_ref()?;
        Some(Making { scene: shot.view.scene.clone(), frame: shot.frame, seconds: since.elapsed().as_secs_f64() })
    }

    /// Goes through what a film needs. Asks the disk, so not on the thread of the window.
    pub fn look_over(&self, runs: Vec<SceneRun>) -> Vec<RunState> {
        let left = self.not_made(&runs);
        let one = |run: SceneRun| {
            let is_it = |l: &&SceneRun| l.file == run.file && l.view == run.view;
            let left = left.iter().find(is_it).map_or(0, |l| l.frames.len());
            let fault = if left > 0 { self.shared.lock().fault_of(&run.file, &run.view) } else { None };
            let missing = self.shared.lock().missing.get(&run.file).cloned().unwrap_or_default();
            RunState { run, left, fault, missing }
        };
        runs.into_iter().map(one).collect()
    }

    /// Puts the add-on into the 3D program he works in. Takes some seconds.
    pub fn install_addon(&self) -> Result<(), SceneFault> {
        let program = self.shared.program().ok_or(SceneFault::NoProgram)?;
        install_addon(&program, &self.shared.setup.folder)
    }
}
