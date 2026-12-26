//! Another time for a clip: slower, faster, still, backwards, jumps. How the points lie is for `clip_time`; here is what it
//! does to the clip and to what stands on it.

use super::Edit;
use super::retime::{Carry, carry_items, carry_markers, carry_params};
use crate::{ClipTime, EditError, GraphId, LayerId, Project, Thing};
use app_time::Frame;

/// Less than this is no time.
const HAIR: f64 = 1e-6;

impl Edit<'_> {
    /// Gives a clip another time. `now` is made from `Layer::time_now`. It begins on the same frame, with the same moment
    /// of the film, and ends at the same moment too. What stands on a moment of the film follows it: keyframes, markers,
    /// and the shapes of the masks and paintings that follow the clip.
    ///
    /// `stop` = it goes no farther than here, and what does not fit is hidden behind its end. What was hidden there
    /// already comes out again, and so does what he had trimmed away when the clip gets a new last point.
    pub fn set_clip_time(&mut self, id: LayerId, now: &ClipTime, stop: Option<Frame>) -> Result<(), EditError> {
        let fps = self.project.fps_of(Thing::Layer(id)).ok_or(EditError::Missing("the layer"))?;
        let layer = self.layer(id)?;
        let (span, old) = (layer.span, layer.clone());
        let was = old.time_now(fps);
        let (start, ends) = (now.ends()[0], old.clip_time(span.end.0 as f64, fps));
        let frame_of = |time: f64| Frame(((time - start) * fps.per_second()).round() as i64 + span.start.0);
        let to = |frame: Frame| frame_of(was.carried(now, old.clip_time(frame.0 as f64, fps)));
        // Less than a frame past the end is only what whole frames leave over.
        let is_hidden = (was.ends()[1] - ends) * fps.per_second() > 1.0 - HAIR;
        // One that stops at another clip has it hidden by that. Else he has trimmed it, and it stays trimmed.
        let is_trimmed = is_hidden && stop != Some(span.end);
        let is_longer = now.points().last().is_some_and(|p| was.number(p.id).is_none());
        let end = if is_trimmed && !is_longer { to(span.end) } else { frame_of(now.ends()[1]) };
        let end = stop.map_or(end, |stop| end.min(stop));
        layer.span.end = end.max(span.start + Frame(1));
        let shift = now.plain_shift();
        layer.source_start = start + shift.unwrap_or(0.0);
        layer.time = if shift.is_some() { ClipTime::default() } else { now.clone() };
        // A marker that begins where the clip is over is about what comes after it.
        let [over, after] = [was.ends()[1], now.ends()[1]].map(frame_of);
        carry_markers(&mut layer.markers, &|f| if f >= over { f + after - over } else { to(f) });
        carry_params(&mut layer.params, &to);
        carry_items(&mut layer.items, &to);
        self.carry_used(&old, &to)
    }

    /// The masks and paintings that follow the layer, and the graphs that only it uses.
    fn carry_used(&mut self, layer: &crate::Layer, to: Carry<'_>) -> Result<(), EditError> {
        let home = self.project.comp_of(Thing::Layer(layer.id)).ok_or(EditError::Missing("the layer"))?;
        let masks: Vec<_> =
            home.masks().filter(|m| home.moves_with(m.follows) == Some(layer.id)).map(|m| m.id).collect();
        for id in masks {
            let mask = self.mask(id)?;
            carry_params(&mut mask.params, to);
            carry_items(&mut mask.items, to);
        }
        for id in graphs_used_here(self.project, layer) {
            carry_items(&mut self.graph(id)?.items, to);
        }
        Ok(())
    }

    /// After a cut each half has the points it shows. The two halves show what the whole did.
    pub(super) fn split_time(&mut self, halves: [LayerId; 2]) -> Result<(), EditError> {
        let [before, after] = halves;
        let fps = self.project.fps_of(Thing::Layer(after)).ok_or(EditError::Missing("the layer"))?;
        let layer = self.layer(after)?;
        let ends = layer.clip_time(layer.span.end.0 as f64, fps);
        let Some(parts) = layer.time.out_to(ends).split(layer.source_start) else { return Ok(()) };
        for (id, part) in [before, after].into_iter().zip(parts) {
            self.layer(id)?.time = part;
        }
        Ok(())
    }
}

/// The graphs with keyframes that no other layer uses. Those count frames only in the same rate.
fn graphs_used_here(project: &Project, layer: &crate::Layer) -> Vec<GraphId> {
    let fps = project.fps_of(Thing::Layer(layer.id));
    let graphs = layer.items.all().filter_map(|(_, item)| project.graph(project.graph_of(item)?));
    let graphs = graphs.filter(|g| {
        let moves = g.items.all().flat_map(|(_, i)| i.params.iter()).any(|(_, p)| p.is_animated());
        moves && Some(g.fps) == fps && g.asset.is_none() && project.users_of(Thing::Graph(g.id)).len() == 1
    });
    graphs.map(|g| g.id).collect()
}
