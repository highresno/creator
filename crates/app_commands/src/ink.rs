//! The colour a layer has when it is made of one: for a click on its small picture.

use crate::App;
use app_project::{Address, EditError, Family, Item, Layer, LayerId, LayerKind, Thing, Value};

fn base<'a>(item: &'a Item, param: &str) -> Option<&'a Value> {
    item.params.get(param).map(|p| &p.base)
}

fn is(item: &Item, param: &str, code: &str) -> bool {
    matches!(base(item, param), Some(Value::Choice(c)) if &**c == code)
}

impl App {
    /// The values with the colour of the layer. A drawn one: what its picked shapes are filled with, else the topmost
    /// and all that share its colour; of lines only, the colour of the lines. Empty = it has no colour of its own.
    fn ink(&self, layer: &Layer) -> Vec<Address> {
        if layer.kind == LayerKind::Solid {
            return vec![Address::layer(layer.id, "solid_color")];
        }
        if layer.kind != LayerKind::Vector {
            return Vec::new();
        }
        let shapes = layer.items.of(Family::Shape).iter();
        let all: Vec<&Item> = shapes.filter(|i| i.enabled && is(i, "combine", "own")).collect();
        let picked: Vec<&Item> = all.iter().copied().filter(|i| self.session.parts.contains(&i.id)).collect();
        let from = if picked.is_empty() { &all } else { &picked };
        for (how, param) in [("fill", "fill_color"), ("stroke", "stroke_color")] {
            let on: Vec<&Item> = from.iter().copied().filter(|i| is(i, how, "color")).collect();
            let Some(top) = on.last().map(|i| base(i, param)) else { continue };
            let same = on.iter().filter(|i| !picked.is_empty() || base(i, param) == top);
            return same.map(|i| Address::new(Thing::Item(i.id), param)).collect();
        }
        Vec::new()
    }

    /// The same for all picked layers, this one first. Only this one when it is not among them.
    pub fn inks(&self, layer: LayerId) -> Vec<Address> {
        let project = self.store.project();
        let mut all = project.layer(layer).map_or_else(Vec::new, |l| self.ink(l));
        let targets = self.targets();
        if !all.is_empty() && targets.contains(&layer) {
            let others = targets.into_iter().filter(|l| *l != layer).filter_map(|l| project.layer(l));
            all.extend(others.flat_map(|l| self.ink(l)));
        }
        all
    }

    /// These values get the same while he picks. Part of a drag.
    pub fn drag_all(&mut self, all: &[Address], new: &Value) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag("step.value", self.place())?;
        }
        let (frame, auto_key) = (self.session.frame, self.session.auto_key);
        self.store.drag(|e| all.iter().try_for_each(|at| e.change_value(at, frame, new, auto_key)))
    }
}
