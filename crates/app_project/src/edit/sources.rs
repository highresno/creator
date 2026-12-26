//! The layers that others show: what cuts them out, and what their nodes take in.

use crate::refs::Refs;
use crate::schema::{FOCUS_ON, LOOK_AT};
use crate::{CompId, Layer, LayerId, LayerKind, ParamSet, Project, Thing, Value};
use std::collections::BTreeSet;

/// The layers that are chosen in these values. Not what a camera looks at: that is a place and not a picture.
pub(super) fn picks_layers(params: &ParamSet) -> impl Iterator<Item = LayerId> {
    let shown = params.iter().filter(|(key, _)| ![LOOK_AT, FOCUS_ON].contains(&key.as_str()));
    shown.flat_map(|(_, p)| std::iter::once(&p.base).chain(p.keys.iter().map(|k| &k.value))).filter_map(|v| match v {
        Value::Ref(Some(Thing::Layer(l))) => Some(*l),
        _ => None,
    })
}

/// All that the layers `of` need to be seen as they are, and what those need again, but not `of` themselves.
pub(super) fn sources_of(project: &Project, comp: CompId, of: &dyn Fn(LayerId) -> bool) -> BTreeSet<LayerId> {
    let Some(home) = project.comp(comp) else { return BTreeSet::new() };
    let mut out = BTreeSet::new();
    let mut open: Vec<_> = home.layers().filter(|l| of(l.id)).collect();
    while let Some(layer) = open.pop() {
        let masks = home.masks().filter(|m| layer.points_at(|t| t == Thing::Mask(m.id)));
        let in_masks = masks.flat_map(|m| m.items.all()).flat_map(|(_, i)| picks_layers(&i.params));
        // What is followed through a film moves only as long as the film is there.
        let film = layer.parent.filter(|_| layer.kind == LayerKind::Trace);
        for source in layer.param_sets().flat_map(picks_layers).chain(in_masks).chain(film) {
            if !of(source) && out.insert(source) {
                open.extend(home.layer(source));
            }
        }
    }
    out
}

impl Project {
    /// The layers beside these that are cut out by one of them, or take it in: they look different without it.
    pub fn need_these(&self, layers: &[LayerId]) -> Vec<LayerId> {
        let Some(home) = layers.first().and_then(|l| self.comp_of(Thing::Layer(*l))) else { return Vec::new() };
        let points_there = |set: &ParamSet| picks_layers(set).any(|l| layers.contains(&l));
        let masks: Vec<_> =
            home.masks().filter(|m| m.items.all().any(|(_, i)| points_there(&i.params))).map(|m| m.id).collect();
        let needs =
            |l: &Layer| l.param_sets().any(points_there) || masks.iter().any(|m| l.points_at(|t| t == Thing::Mask(*m)));
        home.layers().filter(|l| !layers.contains(&l.id) && needs(l)).map(|l| l.id).collect()
    }

    /// Is there somebody who shows only this half of a clip that was cut in `after` and `half`? Nodes take in one layer,
    /// and a mask that keeps what is inside of two things can not keep what is inside of either.
    pub fn misses_half(&self, half: LayerId, after: LayerId) -> bool {
        let Some(home) = self.comp_of(Thing::Layer(half)) else { return false };
        let one = |sets: &[&ParamSet]| {
            let has = |l: LayerId| sets.iter().any(|set| picks_layers(set).any(|p| p == l));
            has(half) && !has(after)
        };
        home.layers().any(|l| one(&l.param_sets().collect::<Vec<_>>()))
            || home.masks().any(|m| one(&m.items.all().map(|(_, i)| &i.params).collect::<Vec<_>>()))
    }
}
