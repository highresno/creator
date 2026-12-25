//! Another size for a comp. Everything in it is counted from the upper left corner, so all of it is moved by half of
//! what the comp grew: what is in the middle stays in the middle, flat or in space.

use super::Edit;
use super::loose::put_in_front;
use crate::guide::Axis;
use crate::{CompId, EditError, Family, Layer, LayerId, LayerKind, Prop, Value};
use app_geom::Mat3;
use std::sync::Arc;

impl Edit<'_> {
    pub fn resize_comp(&mut self, id: CompId, size: [u32; 2]) -> Result<(), EditError> {
        let old = self.comp(id)?.size;
        if old == size {
            return Ok(());
        }
        // Whole pixels, so nothing gets soft. The same way back when he goes back.
        let by = [0, 1].map(|i| {
            let half = |size: [u32; 2]| size.get(i).map_or(0, |s| i64::from(s / 2));
            half(size) - half(old)
        });
        let shift = Mat3::moved(by.map(|n| n as f64));
        let home = self.comp(id)?;
        home.size = size;
        for guide in &mut home.ruler_guides {
            let [x, y] = by;
            guide.at = guide.at.saturating_add(i32::try_from(if guide.axis == Axis::X { x } else { y }).unwrap_or(0));
        }
        self.keep_middle(id, &shift, true, &|kind| fills_the_comp(kind))?;
        let ([was, _], [is, _]) = (old, size);
        self.keep_distance(id, f64::from(was) / f64::from(is))?;
        // Where the comp is shown its middle stays too.
        let around: Vec<CompId> = self.project.comps().map(|c| c.id).filter(|c| *c != id).collect();
        for outer in around {
            self.keep_middle(outer, &shift, false, &|kind| *kind == LayerKind::Comp { comp: id })?;
        }
        Ok(())
    }

    /// Moves everything in the comp when `is_new_size`. The layers that `grew` have got a larger picture, so what is on
    /// it, and what hangs on it, is moved inside it.
    fn keep_middle(
        &mut self,
        id: CompId,
        shift: &Mat3,
        is_new_size: bool,
        grew: &dyn Fn(&LayerKind) -> bool,
    ) -> Result<(), EditError> {
        let home = Arc::clone(self.project.comp(id).ok_or(EditError::Missing("the comp"))?);
        let has_grown = |l: LayerId| home.layer(l).is_some_and(|l| grew(&l.kind));
        let is_moved = |on: Option<LayerId>| on.map_or(is_new_size, has_grown);
        for old in home.layers() {
            let (moves, grows) = (is_moved(old.parent), grew(&old.kind));
            if !moves && !grows {
                continue;
            }
            // It stays where he sees it, so this also goes for a locked one.
            self.freed.insert(old.id);
            let layer = self.layer(old.id)?;
            if moves {
                put_in_front(&mut layer.params, shift);
            }
            if grows {
                move_inside(layer, shift);
            }
        }
        for old in home.masks().filter(|m| is_moved(m.follows)) {
            let mask = self.mask(old.id)?;
            mask.items.all_mut().for_each(|(_, shape)| put_in_front(&mut shape.params, shift));
        }
        Ok(())
    }

    /// The cameras stay as far away as they were, so what they film keeps its size.
    fn keep_distance(&mut self, id: CompId, lens: f64) -> Result<(), EditError> {
        let home = Arc::clone(self.project.comp(id).ok_or(EditError::Missing("the comp"))?);
        for camera in home.layers().filter(|l| l.kind == LayerKind::Camera) {
            self.freed.insert(camera.id);
            let Some(focal) = self.layer(camera.id)?.params.get_mut("focal") else { continue };
            focal.values_mut().for_each(|value| *value = value.map(|_, n| n * lens));
            let handles = focal.keys.iter_mut().flat_map(|k| k.after.iter_mut().chain(&mut k.before));
            handles.for_each(|handle| handle.value *= lens);
        }
        Ok(())
    }
}

/// Layers without a size of their own are as large as the comp.
fn fills_the_comp(kind: &LayerKind) -> bool {
    matches!(kind, LayerKind::Adjustment | LayerKind::Vector | LayerKind::Paint)
}

/// The picture of the layer has got more room on all sides: what is on it moves along.
fn move_inside(layer: &mut Layer, shift: &Mat3) {
    if let Some(anchor) = layer.params.get_mut("anchor") {
        anchor.values_mut().for_each(|value| {
            if let Some(at) = value.pair() {
                *value = Value::Pair(shift.point(at));
            }
        });
    }
    for shape in layer.items.of_mut(Family::Shape) {
        put_in_front(&mut shape.params, shift);
    }
    for value in layer.params.get_mut("drawing").into_iter().flat_map(Prop::values_mut) {
        if let Value::Drawing(drawing) = value {
            *value = Value::Drawing(Arc::new(drawing.moved(shift)));
        }
    }
}
