use crate::fault::SceneFault;
use app_project::{FileAbout, MediaFacts, MediaKind, NewMedia, ScenePass, SceneSource};
use app_time::{Fps, Frame};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

/// What there is to know about a scene before it goes into the project.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SceneFacts {
    pub name: String,
    pub cameras: Vec<String>,
    pub size: [u32; 2],
    /// As a fraction.
    pub fps: Fps,
    /// The first and the last frame, both shown.
    pub first: i64,
    pub last: i64,
    /// One sees through where there is nothing.
    pub clear: bool,
    /// In Blender he sees it through AgX.
    #[serde(default)]
    pub agx: bool,
}

impl SceneFacts {
    pub(crate) fn all_of(answer: Value) -> Result<Vec<Self>, SceneFault> {
        #[derive(Deserialize)]
        struct Answer {
            scenes: Vec<SceneFacts>,
        }
        let answer: Result<Answer, _> = serde_json::from_value(answer);
        answer.map(|a| a.scenes).map_err(|e| SceneFault::Failed(e.to_string()))
    }

    /// As `Edit::add_scenes` takes it. `camera` = `None`: the one the scene itself uses.
    pub fn media(&self, file: &Path, camera: Option<String>, pass: ScenePass) -> (NewMedia, SceneSource) {
        let frames = Frame((self.last - self.first + 1).max(1));
        let facts = MediaFacts {
            kind: MediaKind::Video,
            size: self.size,
            fps: Some(self.fps),
            seconds: self.fps.seconds(frames),
            has_sound: false,
        };
        let about = FileAbout {
            format: "scene".to_owned(),
            alpha: self.clear && pass == ScenePass::Picture,
            bytes: file.metadata().map_or(0, |m| m.len()),
            sound: None,
        };
        let path = file.to_string_lossy().into_owned();
        let new = NewMedia { path, facts, about, color_profile: Some("linear".into()) };
        (new, SceneSource { scene: self.name.clone(), camera, pass, first: self.first })
    }
}
