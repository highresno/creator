//! What he does most is to change values and to move clips, many times a second while he drags. Then only the layers that
//! are new have to be looked at: nothing else can have become wrong. Everything else goes through the whole `check`.

use crate::check::{check, check_items, check_layer};
use crate::project::Homes;
use crate::refs::Refs;
use crate::{Comp, EditError, Item, Layer, ParamSet, Project, Thing};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Does `after` hang together, when `before` did? Gives where each id is kept.
pub(crate) fn check_change(before: &Project, after: &Project) -> Result<Arc<Homes>, EditError> {
    let Some(layers) = new_layers(before, after) else { return check(after).map(Arc::new) };
    for (comp, layer) in layers {
        check_layer(comp, layer)?;
        check_items(&layer.items)?;
    }
    debug_assert!(check(after).is_ok_and(|homes| homes == *before.homes), "more has changed than was looked at");
    Ok(Arc::clone(&before.homes))
}

/// The layers that are not as they were, when that is all that is new, and they hang together with the rest as before.
fn new_layers<'a>(before: &Project, after: &'a Project) -> Option<Vec<(&'a Comp, &'a Layer)>> {
    let is_rest_as_before = is_same(&before.media, &after.media)
        && is_same(&before.graphs, &after.graphs)
        && is_same(&before.bins, &after.bins)
        && is_same(&before.smart_bins, &after.smart_bins)
        && before.comps.len() == after.comps.len();
    if !is_rest_as_before {
        return None;
    }
    let mut layers = Vec::new();
    for ((id, old), (new_id, new)) in before.comps.iter().zip(&after.comps) {
        if Arc::ptr_eq(old, new) {
            continue;
        }
        if id != new_id || old.layers.len() != new.layers.len() || !old.is_same_but_layers(new) {
            return None;
        }
        for ((id, old), (new_id, layer)) in old.layers.iter().zip(&new.layers) {
            if Arc::ptr_eq(old, layer) {
                continue;
            }
            if id != new_id || !has_same_ties(old, layer) {
                return None;
            }
            layers.push((&**new, &**layer));
        }
    }
    Some(layers)
}

/// They are the very same things, not only alike.
fn is_same<K: PartialEq, V>(a: &BTreeMap<K, Arc<V>>, b: &BTreeMap<K, Arc<V>>) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((a, x), (b, y))| a == b && Arc::ptr_eq(x, y))
}

/// Only its values, its time and its looks are others: it has the same parts, and points at the same things.
fn has_same_ties(a: &Layer, b: &Layer) -> bool {
    let part = |(family, item): (_, &Item)| (family, item.id, item.kind.clone());
    let ties = |layer: &Layer| {
        let mut all: Vec<Thing> = Vec::new();
        layer.refs(&mut |thing| all.push(thing));
        all
    };
    let follow = |a: &ParamSet, b: &ParamSet| {
        a.iter().count() == b.iter().count()
            && a.iter().zip(b.iter()).all(|((a, x), (b, y))| a == b && x.drivers == y.drivers)
    };
    (a.id, &a.kind, a.parent, a.track) == (b.id, &b.kind, b.parent, b.track)
        && a.markers == b.markers
        && a.items.all().map(part).eq(b.items.all().map(part))
        && follow(&a.params, &b.params)
        && a.items.all().zip(b.items.all()).all(|((_, a), (_, b))| follow(&a.params, &b.params))
        && ties(a) == ties(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Address, LayerKind, Name, Place, Span, Store, Value};
    use app_time::{Fps, Frame};

    /// A comp with solids on tracks of their own.
    fn many(count: usize) -> (Store, crate::CompId, Vec<crate::LayerId>) {
        let mut store = Store::default();
        let name = Name::Word("test".into());
        let made = store.edit("x", Place::default(), |e| {
            let comp = e.add_comp(name.clone(), [100, 100], Fps::FPS_25, Frame(100));
            let span = Span { start: Frame(0), end: Frame(100) };
            let layers = (0..count).map(|_| {
                let track = e.add_track(comp, None)?;
                e.add_layer(comp, track, span, LayerKind::Solid, name.clone())
            });
            Ok((comp, layers.collect::<Result<Vec<_>, EditError>>()?))
        });
        let (comp, layers) = made.unwrap();
        (store, comp, layers)
    }

    #[test]
    fn a_value_that_changes_is_all_that_is_looked_at_and_the_rest_goes_the_long_way() {
        let (mut store, _, layers) = many(5);
        let mut new = |change: &dyn Fn(&mut crate::Edit<'_>) -> Result<(), EditError>| {
            let before = Arc::clone(store.project());
            store.edit("x", Place::default(), |e| change(e)).unwrap();
            new_layers(&before, store.project()).map(|all| all.iter().map(|(_, l)| l.id).collect::<Vec<_>>())
        };
        let opacity = Address::layer(layers[2], "opacity");
        assert_eq!(new(&|e| e.change_value(&opacity, Frame(0), &Value::Number(20.0), false)), Some(vec![layers[2]]));
        assert_eq!(new(&|e| e.layer(layers[1]).map(|l| l.span.end = Frame(50))), Some(vec![layers[1]]));
        assert_eq!(new(&|e| e.layer(layers[1]).map(|l| l.parent = Some(layers[0]))), None);
        assert_eq!(new(&|e| e.remove(&[Thing::Layer(layers[4])], Frame(0))), None);
    }

    #[test]
    fn what_can_not_be_is_refused_also_on_the_short_way() {
        let (mut store, _, layers) = many(2);
        let before = Arc::clone(store.project());
        let wrong = store.edit("x", Place::default(), |e| e.layer(layers[0]).map(|l| l.span.end = Frame(-5)));
        assert!(matches!(wrong, Err(EditError::Broken(_))));
        assert!(Arc::ptr_eq(&before, store.project()));
    }
}
