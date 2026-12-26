//! Where a new drawing lands. The picked layer decides (Magnus 2026-12-22): in a vector layer or an open mask it is one
//! more shape, on any other layer that has a picture it is a new mask, and with nothing picked a new vector layer.

use super::Middle;
use super::kinds::{DrawnKind, add_drawn_on};
use crate::App;
use crate::add_cmds::{NewLayer, add_new_layer};
use crate::traces::{begin_trace, first_frame_of};
use app_geom::Mat3;
use app_path::{NewShape, add_shape};
use app_project::{Address, CompId, Edit, EditError, Item, ItemId, LayerId, LayerKind, Span, Thing, Value};
use app_time::Frame;

/// What a new shape has from the last one he made or changed.
const LOOK: [&str; 5] = ["fill", "fill_color", "stroke", "stroke_color", "stroke_width"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    In(Thing),
    NewMask(LayerId),
    NewLayer,
}

/// Where something came to be, so it can be picked.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Landed {
    pub comp: Option<CompId>,
    pub layer: Option<LayerId>,
    /// The effect that uses the mask it is in.
    pub effect: Option<ItemId>,
    pub shape: Option<ItemId>,
}

impl App {
    pub fn draw_target(&self) -> Target {
        if let Some(holder) = self.holder() {
            return Target::In(holder);
        }
        let layer = self.open_layer().and_then(|l| self.store.project().layer(l));
        layer.filter(|l| l.kind.has_picture()).map_or(Target::NewLayer, |l| Target::NewMask(l.id))
    }

    /// From the pixels the drawing is counted in to the comp.
    pub fn target_matrix(&self, target: Target) -> Mat3 {
        match (target, self.now()) {
            (Target::In(holder), _) => self.holder_matrix(holder),
            (Target::NewMask(layer), Some(now)) => self.eval().layer_matrix(layer, now),
            _ => Mat3::IDENTITY,
        }
    }

    /// Fill and stroke of the last shape he made or picked, else what he chose last time the app was open. Its form and place are its own.
    pub(crate) fn last_look(&self) -> Vec<(&'static str, Value)> {
        let Some(last) = self.session.last_shape else {
            let kept = |param: &'static str| Some((param, self.shelf.last.get(param)?.clone()));
            return LOOK.into_iter().filter_map(kept).collect();
        };
        let value = |param: &'static str| {
            let prop = self.store.project().prop(&Address::new(Thing::Item(last), param))?;
            Some((param, prop.keyed_value(self.session.frame.0 as f64)))
        };
        LOOK.into_iter().filter_map(value).collect()
    }

    /// Picks what was made.
    pub(crate) fn land(&mut self, landed: Landed) {
        if let Some(comp) = landed.comp.filter(|c| self.session.comp != Some(*c)) {
            self.open_comp(comp);
        }
        if let Some(layer) = landed.layer.filter(|l| !self.session.picked.contains(l)) {
            self.pick_new([layer]);
        }
        if let Some(effect) = landed.effect {
            self.session.parts.clear();
            self.session.parts.insert(effect);
        }
        // What he sees as one thing is picked as one.
        let project = self.store.project();
        let is_one = landed.effect.and_then(|e| project.item(e)).is_some_and(|e| project.cutout_of(e).is_some());
        self.pick_shapes(landed.shape.filter(|_| !is_one));
        if landed.shape.is_some_and(|s| self.store.project().item(s).is_some_and(is_outline)) {
            self.session.last_shape = landed.shape;
        }
    }

    /// Above all the picked layers, from where the first of them begins to where the last one ends.
    pub(crate) fn new_layer_place(&self) -> NewLayer {
        let picked = self.selected();
        let from = self.preferences.new_layers_at_playhead.then_some(self.session.frame);
        let below = picked.last().map(|l| l.id).or(self.session.active);
        let over = picked.iter().map(|l| l.span).reduce(Span::around);
        NewLayer { comp: self.comp().map(|c| c.id), below, over, from }
    }

    /// The same for what he draws or types in the picture: it is never made at a time where he would not see it.
    pub(crate) fn drawn_layer_place(&self) -> NewLayer {
        let place = self.new_layer_place();
        NewLayer { over: place.over.filter(|o| o.contains(self.session.frame)), ..place }
    }
}

/// What `draw` needs to know from the app, so it can run inside an edit.
pub(crate) struct Drawing {
    pub target: Target,
    pub place: NewLayer,
    pub empty_effect: Option<ItemId>,
    /// Of the layer it lands in.
    middle: Option<Middle>,
    /// It is the first part of this track, drawn in this frame of the film.
    begins: Option<(LayerId, i64)>,
}

impl App {
    pub(crate) fn drawing_on(&self, target: Target) -> Drawing {
        let empty_effect =
            if let Target::NewMask(layer) = target { self.empty_effect(DrawnKind::Mask, layer) } else { None };
        let middle = if let Target::In(holder) = target { Middle::of(self, holder) } else { None };
        let begins = if let Target::In(holder) = target { first_frame_of(self, holder) } else { None };
        Drawing { target, place: self.drawn_layer_place(), empty_effect, middle, begins }
    }
}

impl Drawing {
    /// Finds or makes the place, then `add` puts something there.
    pub fn put(
        &self,
        e: &mut Edit<'_>,
        middle: [f64; 2],
        add: impl FnOnce(&mut Edit<'_>, Thing) -> Result<ItemId, EditError>,
    ) -> Result<Landed, EditError> {
        match self.target {
            Target::In(holder) => {
                let shape = Some(add(e, holder)?);
                self.middle.iter().try_for_each(|m| m.keep(e))?;
                begin_trace(e, self.begins)?;
                Ok(Landed { shape, ..Landed::default() })
            }
            Target::NewMask(layer) => {
                let (mask, effect) = add_drawn_on(e, DrawnKind::Mask, layer, self.empty_effect)?;
                let shape = Some(add(e, Thing::Mask(mask))?);
                Ok(Landed { layer: Some(layer), effect: Some(effect), shape, comp: None })
            }
            Target::NewLayer => {
                let (comp, layer) = add_new_layer(e, self.place, &LayerKind::Vector)?;
                // It turns and scales around what is drawn, not around the middle of the comp.
                for param in ["anchor", "position"] {
                    e.change_value(&Address::layer(layer, param), Frame(0), &Value::Pair(middle), false)?;
                }
                let shape = Some(add(e, Thing::Layer(layer))?);
                Ok(Landed { comp: Some(comp), layer: Some(layer), effect: None, shape })
            }
        }
    }

    pub fn shape(&self, e: &mut Edit<'_>, new: NewShape) -> Result<Landed, EditError> {
        self.put(e, new.position, |e, holder| add_shape(e, holder, new))
    }
}

/// DrawnKind from numbers or points; not brush strokes, a gradient or a layer in a mask.
pub(crate) fn is_outline(shape: &Item) -> bool {
    shape.kind.as_str() == "outline"
}
