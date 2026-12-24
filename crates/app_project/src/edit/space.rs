//! Changes to layers that stand in space. A place there is kept in values that each have their own keyframes: the pair he
//! knows from flat layers, and the depth beside it.

use super::Edit;
use crate::schema::{FOCUS_ON, LOOK_AT};
use crate::{Address, CompId, CopyTo, EditError, Eval, KeyId, LayerId, LayerKind, Moment, Prop, Thing, TrackId, Value};
use app_geom::space::{Space, Spot};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Which value, and which number of it, holds x, y and z.
type Holders = [(&'static str, usize); 3];

const POSITION: Holders = [("position", 0), ("position", 1), ("position_z", 0)];
const TURN: Holders = [("rotation_x", 0), ("rotation_y", 0), ("rotation", 0)];
const SCALE: Holders = [("scale", 0), ("scale", 1), ("scale_z", 0)];

impl Edit<'_> {
    /// As `set_parent`, for a layer in space.
    pub(super) fn set_parent_in_space(
        &mut self,
        id: LayerId,
        parent: Option<LayerId>,
        moment: Moment,
    ) -> Result<(), EditError> {
        let above = |edit: &Self, parent: Option<LayerId>| parent.map(|p| Eval::new(edit.project).space(p, moment));
        let old = above(self, self.project.layer(id).and_then(|l| l.parent)).unwrap_or(Space::IDENTITY);
        // Under a parent squeezed flat there is no place to keep; it is then tied as it is.
        let new = above(self, parent).unwrap_or(Space::IDENTITY).inverse();
        self.layer(id)?.parent = parent;
        if let Some(change) = new.map(|n| n.after(&old)).filter(|c| *c != Space::IDENTITY) {
            self.rebase_in_space(id, &change, moment.frame)?;
        }
        Ok(())
    }

    /// Puts `change` in front of the layer's place, in the values and in every key.
    fn rebase_in_space(&mut self, id: LayerId, change: &Space, now: f64) -> Result<(), EditError> {
        let turned = |turn: Spot| change.after(&Space::turned(turn)).parts([0.0; 3], turn);
        let grown = self.spot(id, TURN, now).map_or([1.0; 3], |turn| turned(turn).scale);
        self.change_spots(id, POSITION, &|p| change.point(p))?;
        self.change_spots(id, TURN, &|turn| turned(turn).turn)?;
        let [gx, gy, gz] = grown;
        self.change_spots(id, SCALE, &|[x, y, z]| [x * gx, y * gy, z * gz])
    }

    /// What is written or keyed. `None` = the layer has no such values.
    fn spot(&self, id: LayerId, holders: Holders, frame: f64) -> Option<Spot> {
        let mut out = [0.0; 3];
        for (slot, (param, i)) in out.iter_mut().zip(holders) {
            *slot = *self.project.prop(&Address::layer(id, param))?.keyed_value(frame).numbers().get(i)?;
        }
        Some(out)
    }

    /// Changes a place where it is written and at every key. The change may turn one direction into another, so where
    /// one of the values has a key, the others get one too, unless they stay the same all the time.
    fn change_spots(&mut self, id: LayerId, holders: Holders, to: &dyn Fn(Spot) -> Spot) -> Result<(), EditError> {
        let params: BTreeSet<&str> = holders.iter().map(|(param, _)| *param).collect();
        let props: Vec<&Prop> = params.iter().filter_map(|p| self.project.prop(&Address::layer(id, p))).collect();
        let frames: BTreeSet<Frame> = props.iter().flat_map(|p| p.keys.iter().map(|k| k.frame)).collect();
        let first = frames.first().copied().unwrap_or(Frame(0));
        let Some(base) = self.spot(id, holders, first.0 as f64) else { return Ok(()) };
        let spots: Vec<(Frame, Spot)> =
            frames.iter().filter_map(|f| Some((*f, to(self.spot(id, holders, f.0 as f64)?)))).collect();
        let base = to(base);
        // What is held between keys turns with the rest, or it would jump.
        let held = props.iter().find_map(|p| p.held.as_ref()).map(|(frame, _)| *frame);
        let held = held.and_then(|f| Some((f, to(self.spot(id, holders, f.0 as f64)?))));
        for param in params {
            let value = |spot: Spot, old: &Value| {
                let mine: Vec<f64> =
                    holders.iter().zip(spot).filter(|((p, _), _)| *p == param).map(|(_, n)| n).collect();
                old.map(|i, n| mine.get(i).copied().unwrap_or(n))
            };
            let at = Address::layer(id, param);
            let old = self.prop(&at)?.base.clone();
            let new = value(base, &old);
            let wanted: Vec<(Frame, Value, KeyId)> =
                spots.iter().map(|(frame, spot)| (*frame, value(*spot, &old), self.new_id())).collect();
            let held = held.map(|(frame, spot)| (frame, value(spot, &old)));
            let prop = self.prop(&at)?;
            (prop.base, prop.held) = (new, None);
            let has_none = prop.keys.is_empty();
            if has_none && wanted.iter().all(|(_, value, _)| is_near(value, &prop.base)) {
                continue;
            }
            let is_own: Vec<bool> = wanted.iter().map(|(frame, ..)| prop.key_at(*frame).is_some()).collect();
            for own_first in [true, false] {
                for ((frame, value, id), _) in wanted.iter().zip(&is_own).filter(|(_, own)| **own == own_first) {
                    if own_first || has_none || !is_near(value, &prop.keyed_value(frame.0 as f64)) {
                        prop.set_key(*frame, value.clone(), *id);
                    }
                }
            }
            if let Some((frame, value)) = held.filter(|(f, _)| prop.is_animated() && prop.key_at(*f).is_none()) {
                prop.hold_value(frame, value);
            }
        }
        Ok(())
    }

    /// Layers in space look the same in a comp of their own only when their cameras come along. Copies of those that
    /// film them, freed from what stays behind, each on a new track on top. Also those tracks, to be taken away again.
    pub(super) fn cameras_for(
        &mut self,
        comp: CompId,
        moving: &BTreeSet<LayerId>,
        frame: Frame,
    ) -> Result<(Vec<LayerId>, Vec<TrackId>), EditError> {
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        let is_camera = |l: &crate::Layer| l.kind == LayerKind::Camera;
        let going: Vec<_> = home.layers().filter(|l| moving.contains(&l.id)).collect();
        if going.iter().any(|l| is_camera(l)) || !going.iter().any(|l| l.is_in_space()) {
            return Ok(Default::default());
        }
        let films = |l: &crate::Layer| going.iter().any(|g| g.span.overlaps(l.span));
        let cameras = home.draw_order().into_iter().filter(|l| is_camera(l) && films(l) && !home.is_muted(l));
        let cameras: Vec<_> = cameras.map(|l| l.id).collect();
        let mut copies = Vec::new();
        for layer in cameras {
            copies.push(CopyTo { layer, track: self.add_track(comp, None)?, by: Frame(0) });
        }
        let made = self.copy_layers(comp, &copies)?;
        for camera in &made {
            self.free_camera(*camera, moving, Moment::new(comp, frame))?;
        }
        Ok((made, copies.into_iter().map(|c| c.track).collect()))
    }

    /// What it points at stays behind: it keeps the direction and the focus it has now.
    fn free_camera(&mut self, id: LayerId, moving: &BTreeSet<LayerId>, moment: Moment) -> Result<(), EditError> {
        let home = Arc::clone(self.project.comp(moment.comp).ok_or(EditError::Missing("the comp"))?);
        let eval = Eval::new(self.project);
        let view = eval.view_of(&home, id, moment);
        let stays = |param| match self.project.prop(&Address::layer(id, param))?.base {
            Value::Ref(Some(Thing::Layer(to))) if !moving.contains(&to) => Some(to),
            _ => None,
        };
        let focus = stays(FOCUS_ON).map(|to| view.depth(eval.anchor_spot(to, moment)));
        let is_aimed = stays(LOOK_AT).is_some();
        self.set_parent(id, None, Frame(moment.frame as i64))?;
        if let Some(distance) = focus {
            self.prop(&Address::layer(id, "focus"))?.base = Value::Number(distance.max(1.0));
        }
        if is_aimed {
            let old = self.spot(id, TURN, moment.frame).unwrap_or_default();
            let turn = view.place().parts([0.0; 3], old).turn;
            for ((param, _), degrees) in TURN.into_iter().zip(turn) {
                *self.prop(&Address::layer(id, param))? = Prop::fixed(Value::Number(degrees));
            }
        }
        Ok(())
    }
}

fn is_near(a: &Value, b: &Value) -> bool {
    a.numbers().iter().zip(b.numbers()).all(|(a, b)| (a - b).abs() < 1e-6)
}
