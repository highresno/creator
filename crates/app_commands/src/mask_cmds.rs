//! Masks and paintings, and who uses them. Both belong to the comp and are shared: what is drawn in one changes for every
//! effect that points at it, while how a mask cuts, and how a painting is laid on, belong to each of those effects.

use crate::add_cmds::new_layer;
use crate::drawing::{DrawnKind, add_drawn_on, use_drawn};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest, ViewTool};
use app_geom::tenths;
use app_path::{Form, NewShape, add_part, add_shape};
use app_project::{Address, Edit, EditError, Family, ItemId, LayerId, LayerKind, MaskId, Thing, Value};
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
            if app.active_mask().is_none() && app.empty_effect(DrawnKind::Mask, layer).is_none() {
                let made =
                    app.store.edit("mask.brush", app.place(), |e| add_drawn_on(e, DrawnKind::Mask, layer, None))?;
                app.show_effects([made.1]);
            }
            app.session.view_tool = ViewTool::Brush;
            Ok(())
        }),
        Command::new(
            "paint.new",
            Need::Check(some_place),
            ActsOn::One("the brush paints in one painting"),
            new_painting,
        ),
        Command::new("mask.link", Need::Check(|app| some_drawn(app, DrawnKind::Mask)), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::PickMask);
            Ok(())
        }),
        Command::new("mask.follow", Need::Check(open_masks), ActsOn::AllUsers, App::toggle_follows),
        Command::new("paint.link", Need::Check(|app| some_drawn(app, DrawnKind::Painting)), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::PickPainting);
            Ok(())
        }),
        Command::new("mask.purge", Need::Check(|app| some_unused(app, DrawnKind::Mask)), ActsOn::NotLayers, |app| {
            app.purge("mask.purge", DrawnKind::Mask)
        }),
        Command::new(
            "paint.purge",
            Need::Check(|app| some_unused(app, DrawnKind::Painting)),
            ActsOn::NotLayers,
            |app| app.purge("paint.purge", DrawnKind::Painting),
        ),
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

/// On the picked layer, or a layer of its own when nothing is picked.
fn some_place(app: &App) -> Result<(), Reason> {
    when(app.free_view().is_none(), "in_free_view")?;
    if app.session.picked.is_empty() { Ok(()) } else { some_picture(app) }
}

/// A Paint effect on the picked layer, ready for the brush: the picked one when nothing is in it yet, else a new one.
fn new_painting(app: &mut App) -> Result<(), EditError> {
    if let Some(layer) = app.with_picture().into_iter().find(|l| Some(*l) == app.session.active) {
        let empty = app.empty_effect(DrawnKind::Painting, layer);
        let made = app.store.edit("paint.new", app.place(), |e| add_drawn_on(e, DrawnKind::Painting, layer, empty))?;
        app.show_effects([made.1]);
    } else {
        new_layer(app, &LayerKind::Paint, |_, _| Ok(()))?;
    }
    app.session.view_tool = ViewTool::Brush;
    Ok(())
}

fn some_drawn(app: &App, kind: DrawnKind) -> Result<(), Reason> {
    some_picture(app)?;
    let has = app.comp().is_some_and(|c| kind.all_in(app.store.project(), c.id).next().is_some());
    when(has, if kind == DrawnKind::Mask { "no_masks" } else { "no_paintings" })
}

fn open_masks(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.picked_masks().is_empty(), "no_mask_open")
}

fn some_unused(app: &App, kind: DrawnKind) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(!app.unused(kind).is_empty(), if kind == DrawnKind::Mask { "no_unused_masks" } else { "no_unused_paintings" })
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

    /// The masks and paintings that the picked effects use, each with the layer it is picked on.
    fn picked_masks(&self) -> Vec<(LayerId, MaskId)> {
        let on = |layer: LayerId| [DrawnKind::Mask, DrawnKind::Painting].map(|kind| (layer, kind));
        let all = self.targets().into_iter().flat_map(on);
        all.flat_map(|(layer, kind)| self.picked_on(layer, kind).map(move |mask| (layer, mask))).collect()
    }

    fn picked_on(&self, layer: LayerId, kind: DrawnKind) -> impl Iterator<Item = MaskId> + '_ {
        let project = self.store.project();
        let effects = project.items(Thing::Layer(layer)).map_or(&[][..], |i| i.of(Family::Effect));
        let picked = effects.iter().filter(|e| self.session.parts.contains(&e.id));
        picked.filter_map(move |e| kind.used_by(project, e))
    }

    /// How many effects use a mask or a painting.
    pub fn mask_users(&self, mask: MaskId) -> usize {
        self.store.project().users_of(Thing::Mask(mask)).len()
    }

    fn unused(&self, kind: DrawnKind) -> Vec<MaskId> {
        let all = self.comp().into_iter().flat_map(|c| kind.all_in(self.store.project(), c.id)).map(|m| m.id);
        all.filter(|m| self.mask_users(*m) == 0).collect()
    }

    fn purge(&mut self, step: &'static str, kind: DrawnKind) -> Result<(), EditError> {
        let (unused, frame) = (self.unused(kind).into_iter().map(Thing::Mask).collect::<Vec<_>>(), self.session.frame);
        self.store.edit(step, self.place(), |e| e.remove(&unused, frame))
    }

    /// Picks these effects and no other parts.
    fn show_effects(&mut self, effects: impl IntoIterator<Item = ItemId>) {
        self.session.parts = effects.into_iter().collect();
    }

    /// Every picked layer gets a mask of its own with a rectangle around what is seen of it.
    fn mask_layers(&mut self) -> Result<(), EditError> {
        let all: Vec<_> = self
            .with_picture()
            .into_iter()
            .map(|l| (l, self.empty_effect(DrawnKind::Mask, l), self.middle_and_size(l)))
            .collect();
        let (effects, shapes) = self.store.edit("mask.new", self.place(), |e| {
            let (mut made, mut shapes) = (BTreeSet::new(), Vec::new());
            for (layer, effect, (position, size)) in all {
                let (mask, effect) = add_drawn_on(e, DrawnKind::Mask, layer, effect)?;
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
            .map(|l| {
                (
                    l,
                    self.picked_on(l, DrawnKind::Mask).next(),
                    self.empty_effect(DrawnKind::Mask, l),
                    self.middle_and_size(l),
                )
            })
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
                        let (mask, effect) = add_drawn_on(e, DrawnKind::Mask, layer, empty)?;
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

    /// The layer a mask or a painting moves with. It stays where it is.
    pub fn set_mask_parent(&mut self, mask: MaskId, layer: Option<LayerId>) -> Result<(), EditError> {
        self.set_follows("step.mask_parent", vec![(mask, layer)])
    }

    fn set_follows(&mut self, step: &'static str, to: Vec<(MaskId, Option<LayerId>)>) -> Result<(), EditError> {
        let frame = self.session.frame;
        self.store.edit(step, self.place(), |e| to.iter().try_for_each(|(m, l)| e.set_follows(*m, *l, frame)))
    }

    /// The picked layers share a mask or a painting that is there: each gets an effect that uses it.
    pub fn link_drawn(&mut self, drawn: MaskId) -> Result<(), EditError> {
        let Some(kind) = self.store.project().mask(drawn).map(|m| DrawnKind::of(m)) else { return Ok(()) };
        let all: Vec<_> = self.with_picture().into_iter().map(|l| (l, self.empty_effect(kind, l))).collect();
        let step = if kind == DrawnKind::Mask { "mask.link" } else { "paint.link" };
        let effects = self.store.edit(step, self.place(), |e| {
            let link = |(layer, effect): &(LayerId, Option<ItemId>)| {
                let effect = match effect {
                    Some(effect) => *effect,
                    None => e.add_item(Thing::Layer(*layer), Family::Effect, kind.effect())?,
                };
                use_drawn(e, kind, effect, Some(drawn)).map(|()| effect)
            };
            all.iter().map(link).collect::<Result<Vec<_>, _>>()
        })?;
        self.show_effects(effects);
        Ok(())
    }

    /// A new mask or painting for the effect with this field, and one for the same effect on every other picked layer. A
    /// mask has a rectangle around what is seen of its layer. What is drawn next goes into it.
    pub fn give_new_drawn(&mut self, at: &Address) -> Result<(), EditError> {
        let Some(kind) = DrawnKind::from_param(at.param.as_str()) else { return Ok(()) };
        let mut shapes = Vec::new();
        let step = if kind == DrawnKind::Mask { "mask.new" } else { "paint.new" };
        self.each_field(step, at, |e, layer, effect, (position, size)| {
            let (drawn, _) = add_drawn_on(e, kind, layer, Some(effect))?;
            if kind == DrawnKind::Mask {
                shapes.push(rectangle(e, drawn, position, size)?);
            }
            Ok(())
        })?;
        self.pick_shapes(shapes);
        Ok(())
    }

    /// The effect no longer shares its mask or painting: it gets one like it for itself.
    pub fn give_own_drawn(&mut self, at: &Address) -> Result<(), EditError> {
        let Some(kind) = DrawnKind::from_param(at.param.as_str()) else { return Ok(()) };
        let step = if kind == DrawnKind::Mask { "step.mask_own" } else { "step.painting_own" };
        self.each_field(step, at, |e, _, effect, _| {
            let used = e.project().item(effect).and_then(|item| kind.used_by(e.project(), item));
            let Some(used) = used else { return Ok(()) };
            let copy = e.copy_mask(used)?;
            use_drawn(e, kind, effect, Some(copy))
        })
    }

    fn each_field(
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
