//! Masks and who uses them. A mask belongs to the comp and is shared: what is drawn in it changes for every effect that
//! points at it, while feather, expand, invert and opacity belong to each of those effects.

use crate::drawing::{MASK, add_mask_on, use_mask};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest, ViewTool};
use app_geom::tenths;
use app_path::{Form, NewShape, add_part, add_shape};
use app_project::{Address, Edit, EditError, Family, ItemId, LayerId, MaskId, Thing, Value};
use app_time::Frame;
use std::collections::BTreeSet;

pub fn commands() -> Vec<Command> {
    let masked = Need::Check(some_picture);
    vec![
        Command::new("mask.new", masked, ActsOn::AllSelected, App::mask_layers),
        Command::new("mask.gradient", masked, ActsOn::AllSelected, |app| {
            app.add_mask_part("mask.gradient", "gradient")
        }),
        Command::new("mask.layer", masked, ActsOn::AllSelected, |app| app.add_mask_part("mask.layer", "matte")),
        Command::new("mask.brush", Need::Check(some_paintable), ActsOn::One("the brush paints in one mask"), |app| {
            let Some(layer) = app.open_layer() else { return Ok(()) };
            if app.active_mask().is_none() && app.empty_mask_effect(layer).is_none() {
                let made = app.store.edit("mask.brush", app.place(), |e| add_mask_on(e, layer, None))?;
                app.show_effects([made.1]);
            }
            app.session.view_tool = ViewTool::Brush;
            Ok(())
        }),
        Command::new("mask.link", Need::Check(some_mask), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::PickMask);
            Ok(())
        }),
        Command::new("mask.follow", Need::Check(open_masks), ActsOn::AllUsers, App::toggle_follows),
        Command::new("mask.purge", Need::Check(some_unused), ActsOn::NotLayers, |app| {
            let unused: Vec<_> = app.unused_masks().into_iter().map(Thing::Mask).collect();
            let frame = app.session.frame;
            app.store.edit("mask.purge", app.place(), |e| e.remove(&unused, frame))
        }),
    ]
}

fn some_paintable(app: &App) -> Result<(), Reason> {
    when(app.free_view().is_none(), "in_free_view")?;
    some_picture(app)
}

pub(crate) fn some_picture(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.with_picture().is_empty(), "no_picture")
}

fn some_mask(app: &App) -> Result<(), Reason> {
    some_picture(app)?;
    when(app.comp().is_some_and(|c| c.masks().next().is_some()), "no_masks")
}

fn open_masks(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.picked_masks().is_empty(), "no_mask_open")
}

fn some_unused(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(!app.unused_masks().is_empty(), "no_unused_masks")
}

fn rectangle(e: &mut Edit<'_>, mask: MaskId, position: [f64; 2], size: [f64; 2]) -> Result<ItemId, EditError> {
    let new = NewShape { form: Form::Rectangle, position, size, path: Default::default(), look: Vec::new() };
    add_shape(e, Thing::Mask(mask), new)
}

impl App {
    /// The picked layers that have a picture, to cut or to put an effect on.
    pub(crate) fn with_picture(&self) -> Vec<LayerId> {
        let layer = |l: &LayerId| self.store.project().layer(*l).is_some_and(|l| l.kind.has_picture());
        self.targets().into_iter().filter(layer).collect()
    }

    /// The masks that the picked effects use, each with the layer it is picked on.
    fn picked_masks(&self) -> Vec<(LayerId, MaskId)> {
        let masks = |layer: LayerId| self.masks_picked_on(layer).map(move |mask| (layer, mask));
        self.targets().into_iter().flat_map(masks).collect()
    }

    fn masks_picked_on(&self, layer: LayerId) -> impl Iterator<Item = MaskId> + '_ {
        let effects = self.store.project().items(Thing::Layer(layer)).map_or(&[][..], |i| i.of(Family::Effect));
        let picked = effects.iter().filter(|e| self.session.parts.contains(&e.id));
        picked.filter_map(|e| self.mask_of(e.id))
    }

    /// How many effects use a mask.
    pub fn mask_users(&self, mask: MaskId) -> usize {
        self.store.project().users_of(Thing::Mask(mask)).len()
    }

    fn unused_masks(&self) -> Vec<MaskId> {
        let masks = self.comp().into_iter().flat_map(|c| c.masks()).map(|m| m.id);
        masks.filter(|m| self.mask_users(*m) == 0).collect()
    }

    /// Picks these effects and no other parts.
    fn show_effects(&mut self, effects: impl IntoIterator<Item = ItemId>) {
        self.session.parts = effects.into_iter().collect();
    }

    /// Every picked layer gets a mask of its own with a rectangle around what is seen of it.
    fn mask_layers(&mut self) -> Result<(), EditError> {
        let all: Vec<_> =
            self.with_picture().into_iter().map(|l| (l, self.empty_mask_effect(l), self.middle_and_size(l))).collect();
        let (effects, shapes) = self.store.edit("mask.new", self.place(), |e| {
            let (mut made, mut shapes) = (BTreeSet::new(), Vec::new());
            for (layer, effect, (position, size)) in all {
                let (mask, effect) = add_mask_on(e, layer, effect)?;
                shapes.push(rectangle(e, mask, position, size)?);
                made.insert(effect);
            }
            Ok((made, shapes))
        })?;
        self.show_effects(effects);
        // Where it is and how large is what he changes first.
        self.pick_shapes(shapes);
        Ok(())
    }

    fn middle_and_size(&self, layer: LayerId) -> ([f64; 2], [f64; 2]) {
        let [x0, y0, x1, y1] = self.layer_box(layer).unwrap_or_default();
        ([f64::midpoint(x0, x1), f64::midpoint(y0, y1)].map(tenths), [x1 - x0, y1 - y0].map(tenths))
    }

    /// A gradient or another layer: in the open mask of each picked layer, or in a new one.
    fn add_mask_part(&mut self, step: &'static str, kind: &'static str) -> Result<(), EditError> {
        let all: Vec<_> = self
            .with_picture()
            .into_iter()
            .map(|l| (l, self.masks_picked_on(l).next(), self.empty_mask_effect(l), self.middle_and_size(l)))
            .collect();
        let places: Vec<_> = all.iter().map(|(l, open, ..)| open.map(|m| self.across(*l, m))).collect();
        let (parts, effects) = self.store.edit(step, self.place(), |e| {
            let (mut parts, mut effects, mut filled) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
            for ((layer, open, empty, (middle, size)), across) in all.into_iter().zip(places) {
                let mask = match open {
                    // Two layers that share a mask get it once.
                    Some(mask) if !filled.insert(mask) => continue,
                    Some(mask) => mask,
                    None => {
                        let (mask, effect) = add_mask_on(e, layer, empty)?;
                        effects.insert(effect);
                        mask
                    }
                };
                let (middle, size) = across.unwrap_or((middle, size));
                let part = add_part(e, Thing::Mask(mask), kind, kind)?;
                if kind == "gradient" {
                    let mut set = |param, pair| {
                        e.change_value(&Address::new(Thing::Item(part), param), Frame(0), &Value::Pair(pair), false)
                    };
                    set("position", middle)?;
                    set("size", size)?;
                }
                parts.push(part);
            }
            Ok((parts, effects))
        })?;
        if !effects.is_empty() {
            self.show_effects(effects);
        }
        self.pick_shapes(parts);
        Ok(())
    }

    /// The box of a layer, counted in the pixels of a mask that may follow another one.
    fn across(&self, layer: LayerId, mask: MaskId) -> ([f64; 2], [f64; 2]) {
        let (middle, size) = self.middle_and_size(layer);
        let from = self.holder_matrix(Thing::Layer(layer));
        let Some(to) = self.holder_matrix(Thing::Mask(mask)).inverse() else { return (middle, size) };
        let change = to.after(&from);
        let (_, scale) = change.turn_and_scale();
        (change.point(middle), [size[0] * scale[0].abs(), size[1] * scale[1].abs()])
    }

    /// Any of them loose = all are tied to the layer they are picked on, so they always end up the same.
    fn toggle_follows(&mut self) -> Result<(), EditError> {
        let masks = self.picked_masks();
        let project = self.store.project();
        let tied = |(layer, mask): &(LayerId, MaskId)| project.mask(*mask).is_some_and(|m| m.follows == Some(*layer));
        let free = masks.iter().all(tied);
        let mut seen = BTreeSet::new();
        let to = masks.into_iter().filter(|(_, mask)| seen.insert(*mask)).map(|(l, m)| (m, (!free).then_some(l)));
        self.set_follows("mask.follow", to.collect())
    }

    /// The layer a mask moves with. It stays where it is.
    pub fn set_mask_parent(&mut self, mask: MaskId, layer: Option<LayerId>) -> Result<(), EditError> {
        self.set_follows("step.mask_parent", vec![(mask, layer)])
    }

    fn set_follows(&mut self, step: &'static str, to: Vec<(MaskId, Option<LayerId>)>) -> Result<(), EditError> {
        let frame = self.session.frame;
        self.store.edit(step, self.place(), |e| to.iter().try_for_each(|(m, l)| e.set_follows(*m, *l, frame)))
    }

    /// The picked layers share a mask that is there: each gets a Mask effect that uses it.
    pub fn link_mask(&mut self, mask: MaskId) -> Result<(), EditError> {
        let all: Vec<_> = self.with_picture().into_iter().map(|l| (l, self.empty_mask_effect(l))).collect();
        let effects = self.store.edit("mask.link", self.place(), |e| {
            let link = |(layer, effect): &(LayerId, Option<ItemId>)| {
                let effect = match effect {
                    Some(effect) => *effect,
                    None => e.add_item(Thing::Layer(*layer), Family::Effect, MASK)?,
                };
                use_mask(e, effect, Some(mask)).map(|()| effect)
            };
            all.iter().map(link).collect::<Result<Vec<_>, _>>()
        })?;
        self.show_effects(effects);
        Ok(())
    }

    /// A new mask for the effect with this Mask field, and one for the same effect on every other picked layer, each
    /// with a rectangle around what is seen of its layer. What is drawn next goes into it.
    pub fn give_new_mask(&mut self, at: &Address) -> Result<(), EditError> {
        let mut shapes = Vec::new();
        self.each_mask_field("mask.new", at, |e, layer, effect, (position, size)| {
            let (mask, _) = add_mask_on(e, layer, Some(effect))?;
            shapes.push(rectangle(e, mask, position, size)?);
            Ok(())
        })?;
        self.pick_shapes(shapes);
        Ok(())
    }

    /// The effect no longer shares its mask: it gets one like it for itself.
    pub fn give_own_mask(&mut self, at: &Address) -> Result<(), EditError> {
        self.each_mask_field("step.mask_own", at, |e, _, effect, _| {
            let at = Address::new(Thing::Item(effect), MASK);
            let Some(Value::Ref(Some(Thing::Mask(mask)))) = e.project().prop(&at).map(|p| p.base.clone()) else {
                return Ok(());
            };
            let copy = e.copy_mask(mask)?;
            use_mask(e, effect, Some(copy))
        })
    }

    fn each_mask_field(
        &mut self,
        step: &'static str,
        at: &Address,
        mut change: impl FnMut(&mut Edit<'_>, LayerId, ItemId, ([f64; 2], [f64; 2])) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let project = self.store.project();
        let field = |at: Address| {
            let Thing::Item(effect) = at.owner else { return None };
            let Some(Thing::Layer(layer)) = project.holder(effect) else { return None };
            Some((layer, effect, self.middle_and_size(layer)))
        };
        let all: Vec<_> = self.same_value(at).into_iter().filter_map(field).collect();
        self.store.edit(step, self.place(), |e| {
            all.iter().try_for_each(|(layer, effect, place)| change(e, *layer, *effect, *place))
        })
    }
}
