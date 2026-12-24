//! Which pictures the AI wants to see. Whoever has a graphics card makes them.

use crate::Refusal;
use crate::change::When;
use crate::refs::Names;
use app_commands::App;
use app_project::{CompId, LayerId, Project};
use app_time::Frame;
use serde::Deserialize;
use serde_json::Value as Json;
use std::collections::BTreeSet;
use std::sync::Arc;

/// So many in one call. More would only fill the head of the AI.
const MOST: usize = 8;
/// The longest side, in pixels.
const USUAL: u32 = 960;
const LARGEST: u32 = 2048;
const LEAST: u32 = 64;

/// Frames of one comp, from the project as it was when they were asked for.
pub struct Pictures {
    pub project: Arc<Project>,
    pub comp: CompId,
    /// These alone. `None` = all of them.
    pub layers: Option<BTreeSet<LayerId>>,
    pub frames: Vec<Wanted>,
    /// No side longer than this.
    pub longest: u32,
}

pub struct Wanted {
    pub frame: Frame,
    /// What it is a picture of, in words.
    pub about: String,
}

#[derive(Deserialize)]
struct Args {
    #[serde(default)]
    frames: Vec<When>,
    layers: Option<Vec<String>>,
    size: Option<u32>,
}

pub fn look(app: &App, args: &Json) -> Result<Pictures, Refusal> {
    let asked = Args::deserialize(args).map_err(|why| why.to_string())?;
    let comp = app.comp().ok_or("there is no comp open. Say which one in comp")?;
    let project = app.store.project();
    let frames = asked.frames.iter().map(|w| w.frame(Some(comp.fps))).collect::<Result<Vec<_>, _>>()?;
    let frames = if frames.is_empty() { vec![app.session.frame] } else { frames };
    if frames.len() > MOST {
        return Err(format!("no more than {MOST} frames at a time"));
    }
    if let Some(early) = frames.iter().find(|f| f.0 < 0) {
        return Err(format!("there is no frame {}: the first is 0", early.0));
    }
    let names = Names::default();
    let layers = asked.layers.map(|all| all.iter().map(|l| names.layer(project, l)).collect::<Result<_, _>>());
    let about = |frame: &Frame| {
        let outside = if comp.range.contains(*frame) { "" } else { ", outside the part that is played" };
        format!("frame {} ({:.2} s{outside})", frame.0, comp.fps.seconds(*frame))
    };
    Ok(Pictures {
        project: app.store.without_held(),
        comp: comp.id,
        layers: layers.transpose()?,
        frames: frames.iter().map(|f| Wanted { frame: *f, about: about(f) }).collect(),
        longest: asked.size.unwrap_or(USUAL).clamp(LEAST, LARGEST),
    })
}
