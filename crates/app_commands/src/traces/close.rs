//! Seeing the place he works on from close by: in the last frame he vouched for, now, and in the next one.

use super::{Grip, TraceView};
use crate::{App, ViewTool};
use app_geom::Point;
use app_project::{LayerId, Moment};
use app_time::Frame;

/// The same place in the film three times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloseLook {
    pub film: LayerId,
    /// The last frame he vouched for, now, and the next one.
    pub shots: [Option<CloseShot>; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloseShot {
    /// Of the comp.
    pub frame: Frame,
    /// In pixels of the film.
    pub at: Point,
    /// So many times larger, so that what is followed is as large in all three.
    pub times: f64,
    /// The track was drawn here.
    pub is_base: bool,
}

/// How far it is along the top of what is followed.
fn across(view: &TraceView, pose: &app_geom::Mat3) -> Option<f64> {
    let [a, b, ..] = view.corners?;
    let ([ax, ay], [bx, by]) = (pose.point(a), pose.point(b));
    Some((bx - ax).hypot(by - ay)).filter(|far| far.is_finite() && *far > 1e-3)
}

impl App {
    /// The place he holds or has picked, in the comp. The same for everything he can take hold of there.
    fn held_place(&self, view: &TraceView) -> Option<Point> {
        match self.picked_grip() {
            Some(grip @ (Grip::Corner(_) | Grip::Spot(_))) => return Some(view.to_seen().point(view.base_of(grip)?)),
            Some(Grip::Surface) => return None,
            None => {}
        }
        let holder = self.holder()?;
        let picked = self.picked_shapes(holder);
        let shapes = self.tool_shapes(holder);
        let shape = shapes.iter().find(|s| picked.contains(&s.id()))?;
        let points = self.picked_points(shape);
        let mut all = shape.points();
        if matches!(self.session.view_tool, ViewTool::Direct | ViewTool::Pen) && !points.is_empty() {
            return all.find(|(at, _)| points.contains(at)).map(|(_, at)| at);
        }
        // All of it: where its line begins.
        all.next().map(|(_, at)| at)
    }

    /// `None` = he does not want it, or holds nothing that lies on a film.
    pub fn close_look(&self) -> Option<CloseLook> {
        let is_open = !self.session.view.clean && self.free_view().is_none() && !self.session.playing;
        (is_open && self.session.view.trace.reference.is_on).then_some(())?;
        let view = self.trace_view()?;
        let project = self.store.project();
        let layer = project.layer(view.trace)?;
        let trace = layer.trace()?;
        let base = view.to_seen().inverse()?.point(self.held_place(&view)?);
        let (comp, usual) = (self.now()?.comp, across(&view, &app_geom::Mat3::IDENTITY));
        let shot = |frame: Frame| {
            let film = self.eval().trace_frame(view.trace, Moment { comp, frame: frame.0 as f64 })?;
            let pose = trace.pose(film);
            let times = usual.zip(across(&view, &pose)).map_or(1.0, |(usual, here)| (usual / here).clamp(0.05, 20.0));
            let at = pose.point(base);
            at.iter().all(|n| n.is_finite()).then_some(CloseShot {
                frame,
                at,
                times,
                is_base: trace.base == Some(film),
            })
        };
        let [before, after] = self.repairs_around(view.trace);
        let now = shot(self.session.frame)?;
        Some(CloseLook { film: layer.parent?, shots: [before.and_then(shot), Some(now), after.and_then(shot)] })
    }
}
