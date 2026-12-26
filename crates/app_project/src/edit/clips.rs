use super::nest::change_values;
use super::sources::picks_layers;
use super::{CopyTo, Edit};
use crate::{CompId, EditError, Fade, Family, LayerId, Marker, Thing, Value};
use app_time::{Fps, Frame};
use std::sync::Arc;

/// Cutting. The clip changes, the picture under it does not: every frame that is left shows what it showed before.
impl Edit<'_> {
    /// Lets the clip begin at `frame`. Keys and markers stay where they are in time.
    pub fn trim_start(&mut self, id: LayerId, frame: Frame) -> Result<(), EditError> {
        let fps = self.layer_fps(id)?;
        let layer = self.layer(id)?;
        layer.source_start = layer.clip_time(frame.0 as f64, fps);
        layer.span.start = frame;
        Ok(())
    }

    /// Lets the clip end at `frame`, the first one without it.
    pub fn trim_end(&mut self, id: LayerId, frame: Frame) -> Result<(), EditError> {
        self.layer(id)?.span.end = frame;
        Ok(())
    }

    /// Cuts a clip in two at `frame`. The new clip is what comes after the cut; it is in the same groups. A marker with
    /// a length that reaches over the cut is cut too. What the clip cuts out is cut out by both.
    pub fn split_layer(&mut self, id: LayerId, frame: Frame) -> Result<LayerId, EditError> {
        let comp = self.home_comp(Thing::Layer(id))?;
        let track = self.layer(id)?.track;
        let stack = self.project.comp(comp).into_iter().flat_map(|c| c.stack(track));
        let mut order: Vec<_> = stack.map(|l| l.id).collect();
        let made = self.copy_layers(comp, &[CopyTo { layer: id, track, by: Frame(0) }])?;
        let after = *made.first().ok_or(EditError::Missing("the copy"))?;
        self.go_on_with_chance(id, after)?;
        self.cut_out_by_both(comp, id, after)?;
        self.trim_start(after, frame)?;
        self.trim_end(id, frame)?;
        self.split_time([id, after])?;
        let old = self.layer(id)?;
        old.fades.finish = Fade::default();
        old.markers.retain(|m| m.frame < frame);
        old.markers.iter_mut().for_each(|m| m.length = m.length.min(frame - m.frame));
        self.layer(after)?.fades.start = Fade::default();
        self.layer(after)?.markers.retain_mut(|m| cut_before(m, frame));
        for group in self.comp(comp)?.groups.iter_mut().filter(|g| g.layers.contains(&id)) {
            group.layers.push(after);
        }
        // Both halves lie where the whole one did.
        order.insert(order.iter().position(|l| *l == id).map_or(order.len(), |i| i + 1), after);
        self.order_layers(&order)?;
        Ok(after)
    }

    /// A mask that has one half of a clip in it gets the other half too, right after it.
    fn cut_out_by_both(&mut self, comp: CompId, id: LayerId, after: LayerId) -> Result<(), EditError> {
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        for mask in home.masks() {
            let list = mask.items.of(Family::Shape);
            for (i, part) in list.iter().enumerate().rev() {
                if !picks_layers(&part.params).any(|l| l == id) {
                    continue;
                }
                let how = |code: &str| matches!(part.params.get("combine").map(|p| &p.base), Some(Value::Choice(c)) if &**c == code);
                // Only one of the halves is there at a time, so what is left where either is can only be said of the first.
                if how("intersect") && list.iter().take(i).any(|p| p.enabled) {
                    continue;
                }
                let new = self.copy_item(part.id)?;
                let part = self.item(new)?;
                change_values(&mut part.params, &|t| Some(if t == Thing::Layer(id) { Thing::Layer(after) } else { t }));
                if let Some(combine) = part.params.get_mut("combine").filter(|_| how("own") || how("intersect")) {
                    combine.base = Value::choice("add");
                }
            }
        }
        Ok(())
    }

    /// Shows another part of the source: `by` frames later in time shows what came earlier. Markers sit on the picture,
    /// so they follow it; keys belong to the clip and stay.
    pub fn slip(&mut self, id: LayerId, by: Frame) -> Result<(), EditError> {
        let fps = self.layer_fps(id)?;
        let layer = self.layer(id)?;
        layer.source_start -= by.0 as f64 / fps.per_second();
        layer.markers.iter_mut().for_each(|m| m.frame = m.frame + by);
        Ok(())
    }

    fn layer_fps(&self, id: LayerId) -> Result<Fps, EditError> {
        self.project.fps_of(Thing::Layer(id)).ok_or(EditError::Missing("the layer"))
    }
}

/// The part of a marker after the cut. `false` = nothing is left of it.
fn cut_before(marker: &mut Marker, frame: Frame) -> bool {
    if marker.frame >= frame {
        return true;
    }
    let left = marker.end() - frame;
    (marker.frame, marker.length) = (frame, left);
    left > Frame(0)
}
