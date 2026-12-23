//! Does the project hang together? Runs after every change; a change that fails is refused as a whole.

use crate::schema;
use crate::{Address, AnyId, Comp, CompId, EditError, Layer, LayerId, LayerKind, Owner, ParamSet, Project};
use std::collections::BTreeSet;

pub fn check(project: &Project) -> Result<(), EditError> {
    let mut ids = Ids { next: project.next_id, seen: BTreeSet::new() };
    for (id, item) in &project.media {
        ids.take(item.id, "media")?;
        same(id == &item.id, || format!("media {} is filed under another id", item.id.number()))?;
    }
    for (id, comp) in &project.comps {
        ids.take(comp.id, "comp")?;
        same(id == &comp.id, || format!("comp {} is filed under another id", comp.id.number()))?;
        check_comp(project, comp, &mut ids)?;
    }
    let mut fine = BTreeSet::new();
    for id in project.comps.keys() {
        check_nesting(project, *id, &mut Vec::new(), &mut fine)?;
    }
    check_drivers(project)
}

struct Ids {
    next: u64,
    seen: BTreeSet<u64>,
}

impl Ids {
    fn take(&mut self, id: impl AnyId, what: &str) -> Result<(), EditError> {
        let number = id.number();
        same(number < self.next, || format!("{what} {number} has an id that was never given out"))?;
        let new = self.seen.insert(number);
        same(new, || format!("{what} {number} has the id of something else"))
    }
}

fn same(ok: bool, why: impl FnOnce() -> String) -> Result<(), EditError> {
    if ok { Ok(()) } else { Err(EditError::Broken(why())) }
}

fn check_comp(project: &Project, comp: &Comp, ids: &mut Ids) -> Result<(), EditError> {
    let name = comp.id.number();
    same(comp.size.iter().all(|s| (1..=32768).contains(s)), || format!("comp {name} has an impossible size"))?;
    same(comp.range.start < comp.range.end, || format!("comp {name} has no length"))?;
    for track in &comp.tracks {
        ids.take(track.id, "track")?;
    }
    for (id, layer) in &comp.layers {
        ids.take(layer.id, "layer")?;
        same(id == &layer.id, || format!("layer {} is filed under another id", layer.id.number()))?;
        check_layer(project, comp, layer, ids)?;
    }
    Ok(())
}

fn check_layer(project: &Project, comp: &Comp, layer: &Layer, ids: &mut Ids) -> Result<(), EditError> {
    let name = layer.id.number();
    same(comp.track(layer.track).is_some(), || format!("layer {name} is on a track that does not exist"))?;
    same(layer.span.start < layer.span.end, || format!("layer {name} has no length"))?;
    same(layer.source_start.is_finite(), || format!("layer {name} starts at no real time"))?;
    if let Some(media) = layer.kind.media() {
        same(project.media.contains_key(&media), || format!("layer {name} shows media that does not exist"))?;
    }
    if let LayerKind::Comp { comp } = &layer.kind {
        same(project.comps.contains_key(comp), || format!("layer {name} shows a comp that does not exist"))?;
    }
    check_parents(comp, layer)?;
    check_params(&layer.params, name, |key| layer.spec(key))?;
    for spec in schema::layer_params(&layer.kind) {
        same(layer.params.get(spec.key).is_some(), || format!("layer {name} lacks {}", spec.key))?;
    }
    for effect in &layer.effects {
        ids.take(effect.id, "effect")?;
        check_params(&effect.params, name, |key| effect.spec(key))?;
    }
    Ok(())
}

fn check_parents(comp: &Comp, layer: &Layer) -> Result<(), EditError> {
    let mut seen: BTreeSet<LayerId> = BTreeSet::from([layer.id]);
    let mut next = layer.parent;
    while let Some(id) = next {
        same(seen.insert(id), || format!("layer {} is its own parent", layer.id.number()))?;
        let parent = comp.layers.get(&id);
        same(parent.is_some(), || format!("layer {} has a parent that does not exist", layer.id.number()))?;
        next = parent.and_then(|p| p.parent);
    }
    Ok(())
}

fn check_params(
    params: &ParamSet,
    layer: u64,
    spec: impl Fn(&str) -> Option<&'static schema::ParamSpec>,
) -> Result<(), EditError> {
    for (key, prop) in params.iter() {
        let key = key.as_str();
        // A value this version does not know (from a newer app) only has to be well formed.
        let fits = |value: &crate::Value| match spec(key) {
            Some(spec) => spec.accept(value).as_ref() == Some(value),
            None => value.is_finite() && value.same_kind(&prop.base),
        };
        same(fits(&prop.base), || format!("{key} of layer {layer} has a value it can not have"))?;
        for keys in prop.animation.iter().map(|a| &a.keys) {
            same(!keys.is_empty(), || format!("{key} of layer {layer} has an empty animation"))?;
            let sorted = keys.iter().zip(keys.iter().skip(1)).all(|(a, b)| a.frame < b.frame);
            same(sorted, || format!("{key} of layer {layer} has keys out of order"))?;
            same(keys.iter().all(|k| fits(&k.value)), || format!("{key} of layer {layer} has a key it can not have"))?;
        }
    }
    Ok(())
}

/// A comp never holds itself, also not through others.
fn check_nesting(
    project: &Project,
    id: CompId,
    path: &mut Vec<CompId>,
    fine: &mut BTreeSet<CompId>,
) -> Result<(), EditError> {
    same(!path.contains(&id), || "a comp would hold itself".to_owned())?;
    if fine.contains(&id) {
        return Ok(());
    }
    let Some(comp) = project.comps.get(&id) else { return Ok(()) };
    path.push(id);
    let inside: BTreeSet<CompId> = comp
        .layers
        .values()
        .filter_map(|l| if let LayerKind::Comp { comp } = l.kind { Some(comp) } else { None })
        .collect();
    for inner in inside {
        check_nesting(project, inner, path, fine)?;
    }
    path.pop();
    fine.insert(id);
    Ok(())
}

fn check_drivers(project: &Project) -> Result<(), EditError> {
    for address in driven(project) {
        for driver in project.prop(&address).into_iter().flat_map(|p| &p.drivers) {
            let known = project.prop(&driver.source).is_some();
            same(known, || format!("{} follows a value that does not exist", address.param.as_str()))?;
        }
        let mut path = Vec::new();
        follow_drivers(project, &address, &mut path)?;
    }
    Ok(())
}

fn follow_drivers(project: &Project, address: &Address, path: &mut Vec<Address>) -> Result<(), EditError> {
    same(!path.contains(address), || format!("{} would follow itself", address.param.as_str()))?;
    same(path.len() < 64, || format!("{} is at the end of too many drivers", address.param.as_str()))?;
    path.push(address.clone());
    for driver in project.prop(address).into_iter().flat_map(|p| &p.drivers) {
        follow_drivers(project, &driver.source, path)?;
    }
    path.pop();
    Ok(())
}

/// Every value that follows another one.
pub fn driven(project: &Project) -> Vec<Address> {
    let mut out = Vec::new();
    for comp in project.comps.values() {
        for layer in comp.layers.values() {
            let on_layer = Owner::Layer { comp: comp.id, layer: layer.id };
            let on_effects = layer
                .effects
                .iter()
                .map(|e| (Owner::Effect { comp: comp.id, layer: layer.id, effect: e.id }, &e.params));
            for (owner, params) in std::iter::once((on_layer, &layer.params)).chain(on_effects) {
                let props = params.iter().filter(|(_, p)| !p.drivers.is_empty());
                out.extend(props.map(|(k, _)| Address { owner, param: k.clone() }));
            }
        }
    }
    out
}
