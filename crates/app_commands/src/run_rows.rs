//! The row in the timeline of what is worked out frame by frame from where he has marked it: a cutout from his strokes,
//! a track from what he drew. One row, whatever it is that is worked out.

use crate::drawing::HINTS;
use crate::{App, CutoutMark, Reason, TraceLook};
use app_project::content::HintWay;
use app_project::schema::TRACED;
use app_project::{Address, Project, Thing};
use app_time::Frame;

/// How it went in a part of the clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunLook {
    /// It is there, but not from the last time.
    Older,
    Made,
    /// It is there and may be wrong.
    Unsure,
    /// There was nothing to see, so it is only filled in.
    Hidden,
}

/// Frames of the comp where it went the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunPart {
    pub look: RunLook,
    pub ends: [f64; 2],
}

/// What this row is about. `None` = it is another row.
pub fn run_of(at: &Address) -> Option<Thing> {
    match at.owner {
        Thing::Item(_) if at.param.as_str() == HINTS => Some(at.owner),
        Thing::Layer(_) if at.param.as_str() == TRACED => Some(at.owner),
        _ => None,
    }
}

/// A row that has no field and no stopwatch: such a one, or that with what he has put right by hand.
pub fn is_worked_out(project: &Project, at: &Address) -> bool {
    run_of(at).is_some() || project.is_fixes(at)
}

/// The commands that work it out from the playhead.
pub fn commands_of(of: Thing) -> [(&'static str, HintWay); 2] {
    let [back, forward] = match of {
        Thing::Layer(_) => ["trace.render_back", "trace.render_forward"],
        _ => ["cutout.render_back", "cutout.render_forward"],
    };
    [(back, HintWay::Back), (forward, HintWay::Forward)]
}

impl App {
    /// Where he has marked it, on the frames of the comp.
    pub fn run_marks(&self, of: Thing) -> Vec<CutoutMark> {
        match of {
            Thing::Item(cutout) => self.cutout_marks(cutout),
            Thing::Layer(trace) => self.trace_marks(trace),
            _ => Vec::new(),
        }
    }

    /// The marks before and after the playhead.
    pub fn run_marks_around(&self, of: Thing) -> [Option<Frame>; 2] {
        match of {
            Thing::Item(cutout) => self.marks_around(cutout),
            Thing::Layer(trace) => self.repairs_around(trace),
            _ => [None; 2],
        }
    }

    /// What there is of it by now. Later ones lie over the earlier.
    pub fn run_parts(&self, of: Thing) -> Vec<RunPart> {
        match of {
            Thing::Item(cutout) => {
                let all = self.cutout_made(cutout).into_iter().zip([RunLook::Older, RunLook::Made]);
                all.flat_map(|(parts, look)| parts.into_iter().map(move |ends| RunPart { look, ends })).collect()
            }
            Thing::Layer(trace) => {
                let look = |look| match look {
                    TraceLook::Sure => RunLook::Made,
                    TraceLook::Unsure => RunLook::Unsure,
                    TraceLook::Hidden => RunLook::Hidden,
                };
                self.trace_parts(trace).into_iter().map(|p| RunPart { look: look(p.look), ends: p.ends }).collect()
            }
            _ => Vec::new(),
        }
    }

    /// What would be worked out from the playhead, that way.
    pub fn run_reach(&self, of: Thing, way: HintWay) -> Option<[f64; 2]> {
        match of {
            Thing::Item(cutout) => self.cutout_reach(cutout, way),
            Thing::Layer(trace) => self.trace_reach(trace, way),
            _ => None,
        }
    }

    /// Why it can not be worked out from the playhead.
    pub fn why_no_run(&self, of: Thing, way: HintWay) -> Option<Reason> {
        match of {
            Thing::Item(cutout) => self.why_not_run(cutout, way),
            Thing::Layer(trace) => self.why_not_trace(trace, way),
            _ => None,
        }
    }
}
