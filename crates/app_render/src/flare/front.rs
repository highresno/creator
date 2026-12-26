//! What lies in front of a lamp.

use crate::blend;
use crate::compose::{Laying, Stage, has_picture, is_seen};
use crate::recorded::Texture;
use app_geom::space::{dot, minus};
use app_geom::{Mat3, Point};
use app_project::{Comp, LampPlace, Layer, LayerId, LayerKind, Moment};
use std::sync::Arc;

/// Closer to a plane than this, in pixels of the comp, is in it.
const SAME_PLANE: f64 = 0.02;
/// Texels across what is looked at, at most.
const MOST: f64 = 256.0;

impl Stage<'_> {
    /// The layers that hide a lamp. `own` = the layer of the effect: it does not stand in its own way.
    fn in_front(&self, comp: &Comp, lamp: LampPlace, own: LayerId, moment: Moment) -> Vec<Layer> {
        let solo = self.solo.filter(|_| self.depth == 0);
        let is_drawn =
            |l: &Layer| is_seen(comp, l, moment.frame) && has_picture(l) && solo.is_none_or(|s| s.contains(&l.id));
        let all: Vec<_> =
            comp.draw_order().into_iter().filter(|l| [lamp.layer, own].contains(&l.id) || is_drawn(l)).collect();
        let place = |id: LayerId| all.iter().position(|l| l.id == id);
        let Some((at, own_at)) = place(lamp.layer).zip(place(own)) else { return Vec::new() };
        // An Empty is not seen, so where it lies in the timeline says nothing. The flare lies where its own layer is.
        let is_mark = all.get(at).is_some_and(|l| !has_picture(l));
        let at_flat = if is_mark { own_at } else { at };
        // Neighbours in space stand among each other, as `Stage::comp` has them.
        let stands = |n: usize| all.get(n).is_some_and(|l| l.is_in_space());
        let first = (0..at).rev().take_while(|n| stands(at) && stands(*n)).last().unwrap_or(at);
        let after = (at + 1..all.len()).find(|n| !(stands(at) && stands(*n))).unwrap_or(all.len());
        let eye = self.eval.view(comp, moment).at;
        let is_nearer = |n: usize, layer: &Layer| {
            let Some(spot) = lamp.spot else { return true };
            let place = self.eval.space(layer.id, moment);
            let Some(facing) = place.facing() else { return false };
            let [lamp, eye] = [spot, eye].map(|s| dot(facing, minus(s, place.at)));
            if lamp.abs() < SAME_PLANE { n > at_flat } else { lamp * eye < 0.0 }
        };
        let hides = |(n, layer): &(usize, &&Arc<Layer>)| {
            let is_among = stands(at) && stands(*n) && (is_mark || (first..after).contains(n));
            let is_other = ![lamp.layer, own].contains(&layer.id) && layer.kind != LayerKind::Adjustment;
            is_other && (if is_among { is_nearer(*n, layer) } else { *n > at_flat })
        };
        all.iter().enumerate().filter(hides).map(|(_, l)| (***l).clone()).collect()
    }

    /// All that hides a lamp at this place in the comp, drawn on a square just as large. `None` = nothing does.
    pub(super) fn before_lamp(
        &mut self,
        (lamp, own): (LampPlace, LayerId),
        moment: Moment,
        ([x, y], radius): (Point, f64),
        detail: f64,
    ) -> Option<Arc<Texture>> {
        let comp = self.eval.project().comp(moment.comp)?;
        let layers = self.in_front(comp, lamp, own, moment);
        let across = (radius * detail * 2.0).ceil().clamp(6.0, MOST);
        let from_comp = Mat3::scaled([across / (2.0 * radius); 2]).after(&Mat3::moved([radius - x, radius - y]));
        let mut target = None;
        for layer in layers {
            let opacity = self.opacity(comp, &layer, moment);
            // The other blend modes let the light through.
            if opacity <= 0.0 || self.blend(&layer, moment) != blend::NORMAL {
                continue;
            }
            let target = target.get_or_insert_with(|| {
                let target = self.passes.room([across as u32; 2]);
                self.passes.clear(&target);
                target
            });
            let to_texels = from_comp.after(&self.eval.layer_matrix(layer.id, moment));
            let was = std::mem::replace(&mut self.is_for_lamp, true);
            self.lay((comp, &layer, moment), Laying { to_texels, opacity, blend: blend::NORMAL }, target);
            self.is_for_lamp = was;
        }
        target
    }
}
