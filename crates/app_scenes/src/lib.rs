//! 3D scenes as media: live from the program they are made in, without rendering them first.
//!
//! A scene is a [`app_project::MediaItem`] with a `scene`, and layers show it like a film. [`WithScenes`] gives the
//! engine its pictures. A 3D program without a window, that the app starts for itself, makes them; the one he works in
//! only tells that something has changed. Nothing here is needed by the rest of the app: without the program the scenes
//! show what is on the disk already, or nothing. Why it is made like this: `docs/decisions/0015-scenes.md`.

mod desk;
mod fault;
mod hub;
mod install;
mod layers;
mod link;
mod look;
mod maker;
mod pictures;
mod program;
mod read;
mod runs;
mod state;
mod store;
mod tracks;
mod wire;
mod work;

pub use desk::{Making, RunState};
pub use fault::SceneFault;
pub use install::signs_folder;
pub use link::{FinalsState, SceneLink, SceneSetup};
pub use look::SceneFacts;
pub use pictures::WithScenes;
pub use program::SceneProgram;
pub use runs::{SceneRun, runs};
pub use tracks::{CameraPose, SceneSpace, Tracks};
