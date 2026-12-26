//! Which values of a comp are set by who shows it.

use super::Edit;
use crate::schema::ParamSpec;
use crate::{
    Address, Comp, CompId, CompInput, EditError, LayerId, LayerKind, Name, ParamKey, Project, Prop, SOURCE_FILE, Thing,
    Value,
};
use std::collections::BTreeSet;
use std::sync::Arc;

impl Edit<'_> {
    /// From now on this value is set by who shows the comp. All of them start with what it is.
    pub fn expose(&mut self, at: &Address) -> Result<ParamKey, EditError> {
        let comp = Arc::clone(self.project.comp_of(at.owner).ok_or(EditError::Missing("the comp"))?);
        if let Some(input) = comp.input_of(at) {
            return Ok(input.key.clone());
        }
        if !self.project.can_be_set_outside(at) {
            return Err(EditError::BadValue("this value can not be set from outside".to_owned()));
        }
        let key = self.new_key("input");
        let input = CompInput { key: key.clone(), name: self.name_for(at), of: at.clone() };
        self.comp(comp.id)?.inputs.push(input);
        Ok(key)
    }

    /// The main value of a layer is called what the layer is, the others what they are.
    fn name_for(&self, at: &Address) -> Name {
        let layer = if let Thing::Layer(id) = at.owner { self.project.layer(id) } else { None };
        let is_main = ["text", "solid_color", SOURCE_FILE].contains(&at.param.as_str());
        let own = layer.filter(|_| is_main).map(|l| l.name.clone()).filter(|n| *n != Name::Source);
        let word = || {
            let spec = self.project.spec(at);
            spec.and_then(|s| s.name.clone())
                .unwrap_or_else(|| Name::Word(format!("param.{}", at.param.as_str()).into()))
        };
        own.unwrap_or_else(word)
    }

    /// The comp sets it itself again, for everybody.
    pub fn remove_exposed(&mut self, comp: CompId, key: &str) -> Result<(), EditError> {
        self.comp(comp)?.inputs.retain(|i| i.key.as_str() != key);
        Ok(())
    }

    /// For its name.
    pub fn exposed(&mut self, comp: CompId, key: &str) -> Result<&mut CompInput, EditError> {
        let found = self.comp(comp)?.inputs.iter_mut().find(|i| i.key.as_str() == key);
        found.ok_or(EditError::Missing("the input"))
    }

    /// The values a layer has given a comp become what everybody starts with.
    pub fn push_exposed(&mut self, layer: LayerId) -> Result<(), EditError> {
        let from = Arc::clone(self.project.layer(layer).ok_or(EditError::Missing("the layer"))?);
        let comp = from.shown_comp().ok_or(EditError::Missing("the comp"))?;
        let inputs = self.project.comp(comp).map(|c| c.inputs.clone()).unwrap_or_default();
        for input in inputs {
            if !self.project.said_outside(&from, &input.of).is_some_and(|(_, is_own)| is_own) {
                continue;
            }
            let Some(prop) = from.params.get(input.key.as_str()) else { continue };
            let value = prop.keys.first().map_or(&prop.base, |k| &k.value).clone();
            match (input.of.param.as_str(), input.of.owner, value) {
                (SOURCE_FILE, Thing::Layer(shows), Value::Ref(Some(Thing::Media(media)))) => {
                    self.put_file(shows, media)?;
                }
                (SOURCE_FILE, ..) => {}
                (_, _, value) => *self.prop(&input.of)? = Prop::fixed(value),
            }
        }
        Ok(())
    }

    fn put_file(&mut self, layer: LayerId, new: crate::MediaId) -> Result<(), EditError> {
        match &mut self.layer(layer)?.kind {
            LayerKind::Image { media } | LayerKind::Video { media } | LayerKind::Audio { media } => *media = new,
            _ => {}
        }
        Ok(())
    }

    /// After every change: a comp has only inputs for values that are in it, and whoever shows it has exactly those. Who
    /// has not said anything else follows the value in the comp.
    pub(crate) fn settle_comps(&mut self, before: Option<&Project>) {
        let is_new = |c: &&Arc<Comp>| before.and_then(|b| b.comp(c.id)).is_none_or(|old| !Arc::ptr_eq(old, c));
        let changed: BTreeSet<CompId> = self.project.comps().filter(is_new).map(|c| c.id).collect();
        if changed.is_empty() {
            return;
        }
        // One that is taken away can be what another one stands for, in the comp around it.
        while let Some((comp, inputs)) = changed.iter().find_map(|c| self.lost_inputs(*c)) {
            let Ok(home) = self.comp(comp) else { return };
            home.inputs.retain(|i| !inputs.contains(&i.key));
        }
        let has_inputs = |c: &Comp| !c.inputs.is_empty() || before.is_some_and(|b| had_inputs(b, c.id));
        let shows = |c: &Comp| -> Vec<LayerId> {
            let wanted = |shown: CompId| {
                (changed.contains(&c.id) || changed.contains(&shown))
                    && self.project.comp(shown).is_some_and(|s| has_inputs(s))
            };
            c.layers().filter(|l| l.shown_comp().is_some_and(wanted)).map(|l| l.id).collect()
        };
        let mut layers: Vec<LayerId> = self.project.comps().flat_map(|c| shows(c)).collect();
        // What goes from the inside out: one value may be what the next one outside starts with.
        layers.sort_by_key(|l| self.depth(*l, 0));
        layers.into_iter().for_each(|l| self.settle_layer(before, l));
    }

    fn lost_inputs(&self, comp: CompId) -> Option<(CompId, Vec<ParamKey>)> {
        let home = self.project.comp(comp)?;
        let is_there = |at: &Address| {
            self.project.comp_of(at.owner).is_some_and(|c| c.id == comp) && self.project.can_be_set_outside(at)
        };
        let lost: Vec<_> = home.inputs.iter().filter(|i| !is_there(&i.of)).map(|i| i.key.clone()).collect();
        (!lost.is_empty()).then_some((comp, lost))
    }

    /// How many comps lie in each other below a layer.
    fn depth(&self, layer: LayerId, above: usize) -> usize {
        let shown = self.project.layer(layer).and_then(|l| l.shown_comp()).and_then(|c| self.project.comp(c));
        let Some(shown) = shown.filter(|_| above < crate::eval::MAX_CHAIN) else { return 0 };
        let inside = shown.inputs.iter().filter_map(|i| if let Thing::Layer(l) = i.of.owner { Some(l) } else { None });
        inside.map(|l| self.depth(l, above + 1) + 1).max().unwrap_or(0)
    }

    fn settle_layer(&mut self, before: Option<&Project>, id: LayerId) {
        let Some(layer) = self.project.layer(id).cloned() else { return };
        let Some(comp) = layer.shown_comp() else { return };
        let specs = self.project.comp_specs(&layer);
        let mut params = layer.params.clone();
        for spec in &specs {
            let start = spec.default_value(crate::schema::Sizes::none());
            let start = if let Value::Ref(_) = start { self.first_file(comp, spec) } else { Some(start) };
            let Some(start) = start else { continue };
            let old = before.and_then(|b| b.start_of(&b.comp(comp)?.input(&spec.key)?.of));
            let follows = params.get(&spec.key).is_none_or(|p| old.is_some_and(|old| *p == Prop::fixed(old)));
            if follows {
                params.insert(&spec.key, Prop::fixed(start));
            } else if let Some(prop) = params.get_mut(&spec.key) {
                hold_inside(prop, spec, &start);
            }
        }
        let is_old = |key: &str| key.starts_with("input.") && !specs.iter().any(|s| s.key == key);
        let gone: Vec<_> = params.iter().map(|(k, _)| k.clone()).filter(|k| is_old(k.as_str())).collect();
        gone.iter().for_each(|k| _ = params.remove(k.as_str()));
        if params == layer.params {
            return;
        }
        if let Ok(own) = self.layer(id) {
            own.params = params;
            self.freed.insert(id);
        }
        if !gone.is_empty() {
            let owner = Thing::Layer(id);
            self.drop_drivers(&gone.into_iter().map(|param| Address { owner, param }).collect());
        }
    }

    fn first_file(&self, comp: CompId, spec: &ParamSpec) -> Option<Value> {
        self.project.start_of(&self.project.comp(comp)?.input(&spec.key)?.of)
    }
}

fn had_inputs(before: &Project, comp: CompId) -> bool {
    before.comp(comp).is_some_and(|c| !c.inputs.is_empty())
}

/// Every value inside its range, and of the right kind.
fn hold_inside(prop: &mut Prop, spec: &ParamSpec, start: &Value) {
    if !prop.base.same_kind(start) {
        *prop = Prop::fixed(start.clone());
    }
    prop.values_mut().for_each(|value| {
        if let Some(fits) = spec.accept(value) {
            *value = fits;
        }
    });
}
