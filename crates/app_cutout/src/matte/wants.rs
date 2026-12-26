//! What the project has use for: the layers that ask a model for their edge, and the frames that are seen of them.

use app_project::schema::CLEAN_MATTE;
use app_project::{CompId, Family, Item, ItemId, LayerId, Project, Value, used_of};
use app_time::Frame;

/// A layer in a comp at a frame.
pub(super) type Place = (CompId, LayerId, Frame);

pub(super) fn asks(item: &Item) -> bool {
    let is = |param, choice: &str| matches!(item.params.get(param).map(|p| &p.base), Some(Value::Choice(own)) if &**own == choice);
    item.kind.as_str() == CLEAN_MATTE && item.enabled && is("matte_hair_by", "model") && !is("matte_from", "brightness")
}

/// Those nearest to where he looks come first, and what comes after it before what was.
pub(super) fn wants(project: &Project, at: Option<(CompId, Frame)>) -> (Vec<Place>, Vec<ItemId>) {
    let (mut places, mut items) = (Vec::new(), Vec::new());
    for comp in project.comps() {
        let at_here = at.filter(|(id, _)| *id == comp.id).map(|(_, frame)| frame);
        for layer in comp.draw_order() {
            let before = items.len();
            items.extend(layer.items.of(Family::Effect).iter().filter(|i| asks(i)).map(|i| i.id));
            if items.len() == before {
                continue;
            }
            let span = used_of(layer.span, comp.range, at_here);
            let far = |frame: i64| match at_here {
                Some(at) if frame >= at.0 => (0, frame - at.0),
                Some(at) => (0, (at.0 - frame) * 2),
                None => (1, frame - span.start.0),
            };
            places.extend((span.start.0..span.end.0).map(|n| (far(n), (comp.id, layer.id, Frame(n)))));
        }
    }
    places.sort_by_key(|(far, _)| *far);
    (places.into_iter().map(|(_, place)| place).collect(), items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::{Address, LayerKind, Name, Place as On, Span, Store, Thing};
    use app_time::Fps;

    #[test]
    fn the_nearest_frames_come_first_and_only_of_what_asks_a_model() {
        let mut store = Store::default();
        let made = store.edit("setup", On::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [64, 36], Fps::FPS_25, Frame(6));
            let mut add = |by: &str| {
                let track = e.add_track(comp, None)?;
                let span = Span { start: Frame(1), end: Frame(9) };
                let layer = e.add_layer(comp, track, span, LayerKind::Solid, Name::Source)?;
                let effect = e.add_item(Thing::Layer(layer), Family::Effect, CLEAN_MATTE)?;
                e.change_value(
                    &Address::new(Thing::Item(effect), "matte_hair_by"),
                    Frame(0),
                    &Value::choice(by),
                    false,
                )?;
                Ok((layer, effect))
            };
            let (asks, _) = (add("model")?, add("quick")?);
            Ok((comp, asks))
        });
        let (comp, (layer, effect)) = made.unwrap();
        let (places, items) = wants(store.project(), Some((comp, Frame(3))));
        assert_eq!(items, [effect]);
        assert!(places.iter().all(|place| (place.0, place.1) == (comp, layer)));
        assert_eq!(places.iter().map(|place| place.2.0).collect::<Vec<_>>(), [3, 4, 2, 5, 1]);
    }
}
