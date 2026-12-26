//! What of the scenes is really used, so nothing else has to be made.

use crate::store::View;
use app_project::{Comp, CompId, LayerKind, Project, ScenePass, Span};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::Arc;

/// The frames of one scene that are seen in a film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneRun {
    pub file: Arc<Path>,
    pub(crate) view: View,
    pub passes: BTreeSet<ScenePass>,
    /// By the numbers they have in the scene, in order, each once.
    pub frames: Vec<i64>,
}

impl SceneRun {
    pub fn scene(&self) -> &str {
        &self.view.scene
    }

    /// `None` = the one the scene itself uses.
    pub fn camera(&self) -> Option<&str> {
        self.view.camera.as_deref()
    }

    /// The frames as he would type them: 12 to 40, 60 to 75.
    pub fn ranges(&self) -> Vec<RangeInclusive<i64>> {
        let mut out: Vec<RangeInclusive<i64>> = Vec::new();
        for frame in &self.frames {
            match out.last_mut() {
                Some(last) if *last.end() + 1 == *frame => *last = *last.start()..=*frame,
                _ => out.push(*frame..=*frame),
            }
        }
        out
    }
}

type Used = BTreeMap<(Arc<Path>, View), (BTreeSet<ScenePass>, BTreeSet<i64>)>;

/// Everything that is seen of scenes in this part of the comp, also in comps inside it, trimmed and cut as it is.
///
/// Scenes that come in only through nodes are not in it. The export has them made when it gets there.
pub fn runs(project: &Project, comp: CompId, range: Span) -> Vec<SceneRun> {
    let (mut used, mut seen) = (Used::new(), HashSet::new());
    if let Some(comp) = project.comp(comp) {
        for frame in range.start.0..range.end.0 {
            look(project, comp, frame, &mut used, &mut seen);
        }
    }
    let run = |((file, view), (passes, frames)): (_, (_, BTreeSet<i64>))| SceneRun {
        file,
        view,
        passes,
        frames: frames.into_iter().collect(),
    };
    used.into_iter().map(run).collect()
}

fn look(project: &Project, comp: &Comp, frame: i64, used: &mut Used, seen: &mut HashSet<(CompId, i64)>) {
    // The same comp may be used often, and is then looked at once.
    if !seen.insert((comp.id, frame)) {
        return;
    }
    let shown = comp.layers().filter(|l| l.span.start.0 <= frame && frame < l.span.end.0 && !comp.is_muted(l));
    for layer in shown {
        let seconds = layer.picture_time(frame as f64, comp.fps);
        match &layer.kind {
            LayerKind::Video { media } => {
                let Some(item) = project.media_item(*media) else { continue };
                let (Some(source), Some(at)) = (&item.scene, item.frame_at(seconds)) else { continue };
                let view = (Path::new(&item.path).into(), View::of(source));
                let (passes, frames) = used.entry(view).or_default();
                passes.insert(source.pass);
                frames.insert(source.first + at.0);
            }
            LayerKind::Comp { comp: inner } => {
                let Some(inner) = project.comp(*inner) else { continue };
                let at = inner.frame_inside(seconds);
                if inner.range.holds(at) {
                    // As the engine does it.
                    look(project, inner, (at + 1e-6).floor() as i64, used, seen);
                }
            }
            _ => {}
        }
    }
}
