//! Effects, shapes, animators and masks: the parts of a layer.

use super::{Done, Given, When, Work, said};
use crate::refs::written;
use app_commands::DrawnKind;
use app_path::{Form, NewShape, add_part, add_shape};
use app_project::{Address, Family, ItemId, LayerId, LayerKind, Name, Thing, Value, schema};
use app_time::Frame;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddPart {
    on: String,
    kind: String,
    #[serde(default)]
    values: Given,
    /// Its number in the list, 0 = the first.
    place: Option<usize>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimateText {
    layer: String,
    what: String,
    /// An animator that is there already.
    part: Option<String>,
    at: Option<When>,
    #[serde(default)]
    values: Given,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddMask {
    layers: Vec<String>,
    /// One that is there, for more layers to share.
    mask: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPart {
    part: String,
    enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyPart {
    part: String,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    /// All the parts of one list, in their new order.
    parts: Vec<String>,
}

const FORMS: [Form; 5] = [Form::Rectangle, Form::Ellipse, Form::Polygon, Form::Star, Form::Path];

/// The kinds this holder can have, for a refusal that helps.
fn kinds(family: Family) -> String {
    let codes: Vec<&str> = match family {
        Family::Shape => FORMS.iter().map(|f| f.code()).chain(["gradient", "matte", "cutout"]).collect(),
        _ => schema::items(family).iter().map(|i| i.key).collect(),
    };
    codes.join(", ")
}

impl AddPart {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let holder = work.thing(&self.on)?;
        let part = match holder {
            Thing::Layer(layer) => self.on_layer(work, layer)?,
            Thing::Mask(_) => self.shape(work, holder)?,
            Thing::Graph(_) => return Err("use add_node for a graph".to_owned()),
            other => return Err(format!("{} has no parts", written(other))),
        };
        work.set_all(Thing::Item(part), &self.values, None)?;
        if let Some(place) = self.place {
            put_at(work, holder, part, place)?;
        }
        work.made(self.called.as_ref(), Thing::Item(part))
    }

    fn on_layer(&self, work: &mut Work<'_, '_>, layer: LayerId) -> Result<ItemId, String> {
        let home = work.edit.project().layer(layer).ok_or("the layer is gone")?;
        let is_vector = home.kind == LayerKind::Vector;
        // A vector layer has both. Its shapes are what it is made of, so they win the few names that are the same.
        if is_vector && FORMS.iter().any(|f| f.code() == self.kind) {
            return self.shape(work, Thing::Layer(layer));
        }
        if schema::item(Family::Effect, &self.kind).is_none() {
            let shapes = if is_vector { format!(". Shapes: {}", kinds(Family::Shape)) } else { String::new() };
            return Err(format!("there is no \"{}\". Effects: {}{shapes}", self.kind, kinds(Family::Effect)));
        }
        if !home.kind.has_picture() {
            return Err(format!("{} has no picture for an effect", written(Thing::Layer(layer))));
        }
        if schema::ON_FILMS.contains(&&*self.kind) && !app_commands::is_film(work.edit.project(), home) {
            return Err(format!("{} only works on a layer that shows a film from a file", self.kind));
        }
        let effect = work.edit.add_item(Thing::Layer(layer), Family::Effect, &self.kind).map_err(said)?;
        let fps = work.edit.project().fps_of(Thing::Layer(layer));
        if let Some(fps) = fps.filter(|_| self.kind == schema::GRAPH_EFFECT) {
            app_commands::nodes::first_graph(work.edit, &[effect], fps).map_err(said)?;
        }
        Ok(effect)
    }

    fn shape(&self, work: &mut Work<'_, '_>, holder: Thing) -> Result<ItemId, String> {
        let form = FORMS.into_iter().find(|f| f.code() == self.kind);
        let Some(form) = form else {
            let is_other = matches!(holder, Thing::Mask(_)) && ["gradient", "matte", "cutout"].contains(&&*self.kind);
            if is_other {
                return add_part(work.edit, holder, &self.kind, &self.kind).map_err(said);
            }
            return Err(format!("there is no shape \"{}\". There is {}", self.kind, kinds(Family::Shape)));
        };
        let comp = work.edit.project().comp_of(holder).ok_or("the comp is gone")?;
        let [width, height] = comp.size.map(f64::from);
        let side = (height / 3.0).round();
        let new = NewShape {
            form,
            position: [width / 2.0, height / 2.0],
            path: Default::default(),
            size: [side; 2],
            look: Vec::new(),
        };
        add_shape(work.edit, holder, new).map_err(said)
    }
}

fn put_at(work: &mut Work<'_, '_>, holder: Thing, part: ItemId, place: usize) -> Done {
    let items = work.edit.project().items(holder).ok_or("the list is gone")?;
    let (family, _) = items.get(part).ok_or("the part is gone")?;
    let list = items.of(family);
    let own = list.iter().position(|i| i.id == part).ok_or("the part is gone")?;
    let mut order: Vec<usize> = (0..list.len()).filter(|i| *i != own).collect();
    order.insert(place.min(order.len()), own);
    work.edit.sort_items(holder, family, &order).map_err(said)
}

impl AnimateText {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layer = work.layer(&self.layer)?;
        let axes = work.edit.project().font_of(Thing::Layer(layer)).map(|f| f.axes.clone());
        let axes = axes.ok_or_else(|| format!("{} is not a text", self.layer))?;
        let is_axis = axes.iter().any(|a| self.what.strip_prefix(schema::AXIS) == Some(&a.tag));
        if !is_axis && !app_text::changes().any(|c| c == self.what) {
            let own = axes.iter().map(|a| format!("{}{}", schema::AXIS, a.tag));
            let known: Vec<_> = app_text::changes().map(str::to_owned).chain(own).collect();
            return Err(format!("letters can not change \"{}\". They can change {}", self.what, known.join(", ")));
        }
        let part = self.part.as_ref().map(|p| work.thing(p)).transpose()?;
        let part = match part {
            Some(Thing::Item(id)) => Some(id),
            Some(other) => return Err(format!("{} is not an animator", written(other))),
            None => None,
        };
        let at = work.at_or_now(self.at.as_ref(), Thing::Layer(layer))?;
        let made = app_text::add_change(work.edit, layer, part, &self.what, at).map_err(said)?;
        work.set_all(Thing::Item(made), &self.values, None)?;
        work.made(self.called.as_ref(), Thing::Item(made))
    }
}

impl AddMask {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layers = work.layers(&self.layers)?;
        let shared = match self.mask.as_ref().map(|m| work.thing(m)).transpose()? {
            Some(Thing::Mask(id)) => Some(id),
            Some(other) => return Err(format!("{} is not a mask", written(other))),
            None => None,
        };
        let first = layers.first().copied().ok_or("say which layers")?;
        let mask = match shared {
            Some(mask) => mask,
            None => {
                let comp = work.edit.project().comp_of(Thing::Layer(first)).cloned().ok_or("the comp is gone")?;
                let name = Name::next("mask", comp.masks().map(|m| &m.name));
                work.edit.add_mask(comp.id, name, Some(first)).map_err(said)?
            }
        };
        // A painting is a mask that is laid on in its colours: it is shared the same way.
        let kind = work.edit.project().mask(mask).map_or(DrawnKind::Mask, |m| DrawnKind::of(m));
        for layer in layers {
            let effect = work.edit.add_item(Thing::Layer(layer), Family::Effect, kind.effect()).map_err(said)?;
            let (at, to) = (Address::new(Thing::Item(effect), kind.param()), Value::Ref(Some(Thing::Mask(mask))));
            work.edit.change_value(&at, Frame(0), &to, false).map_err(said)?;
            work.made(None, Thing::Item(effect))?;
        }
        if shared.is_none() {
            work.made(self.called.as_ref(), Thing::Mask(mask))?;
            work.notes.push("the mask is empty until it has a shape: add_part on it".to_owned());
        }
        Ok(())
    }
}

impl Work<'_, '_> {
    pub(super) fn part(&self, typed: &str) -> Result<ItemId, String> {
        match self.thing(typed)? {
            Thing::Item(id) => Ok(id),
            other => Err(format!("{} is not a part", written(other))),
        }
    }
}

impl SetPart {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let part = work.part(&self.part)?;
        work.edit.item(part).map_err(said)?.enabled = self.enabled;
        Ok(())
    }
}

impl CopyPart {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let part = work.part(&self.part)?;
        let made = work.edit.copy_item(part).map_err(said)?;
        work.made(self.called.as_ref(), Thing::Item(made))
    }
}

impl Order {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let parts = self.parts.iter().map(|p| work.part(p)).collect::<Result<Vec<_>, _>>()?;
        let first = *parts.first().ok_or("say which parts")?;
        let holder = work.edit.project().holder(first).ok_or("the part is gone")?;
        let items = work.edit.project().items(holder).ok_or("the list is gone")?;
        let (family, _) = items.get(first).ok_or("the part is gone")?;
        let list = items.of(family);
        let place = |part: &ItemId| list.iter().position(|i| i.id == *part);
        let order: Vec<usize> = parts.iter().filter_map(place).collect();
        if order.len() != list.len() {
            return Err("name every part of that one list, once".to_owned());
        }
        work.edit.sort_items(holder, family, &order).map_err(said)
    }
}
