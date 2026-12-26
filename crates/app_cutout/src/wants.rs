//! What the project has use for: every cutout, and the frames of the film its layer shows.

use crate::order::Order;
use app_project::{Comp, CompId, Item, ItemId, Layer, LayerKind, Project, Thing, Value};
use app_time::Frame;

/// The kind of the item in a mask.
pub const CUTOUT: &str = "cutout";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Want {
    pub item: ItemId,
    pub order: Order,
    /// First and last, both with.
    pub frames: [i64; 2],
    /// The frame he looks at, when it is in the comp he works in.
    pub near: Option<i64>,
    pub frozen: bool,
}

/// The film a cutout is made of: the layer it points at, when that is a film in this comp.
pub fn film_of<'a>(project: &'a Project, comp: &'a Comp, item: &Item) -> Option<&'a Layer> {
    let Some(Value::Ref(Some(Thing::Layer(id)))) = item.params.get("layer").map(|p| &p.base) else { return None };
    comp.layer(*id).map(|l| &**l).filter(|l| is_film(project, l))
}

/// Something can be cut out of this layer: it shows a film from a file.
pub fn is_film(project: &Project, layer: &Layer) -> bool {
    let LayerKind::Video { media } = layer.kind else { return false };
    project.media_item(media).is_some_and(|m| m.scene.is_none() && m.facts.fps.is_some())
}

pub(crate) fn order_of(project: &Project, layer: &Layer, item: &Item) -> Option<Order> {
    let LayerKind::Video { media } = layer.kind else { return None };
    let Some(Value::Hints(hints)) = item.params.get("hints").map(|p| &p.base) else { return None };
    let edge = match item.params.get("cutout_edge").map(|p| &p.base) {
        Some(Value::Choice(edge)) => edge.to_string(),
        _ => String::new(),
    };
    Order::new(project.media_item(media)?, hints, &edge)
}

/// Those in the comp he works in first.
pub(crate) fn wants(project: &Project, at: Option<(CompId, Frame)>) -> Vec<Want> {
    let mut out = Vec::new();
    for comp in project.comps() {
        let items = comp.masks().flat_map(|m| m.items.all()).map(|(_, item)| item);
        for item in items.filter(|i| i.kind.as_str() == CUTOUT && i.enabled) {
            let Some(layer) = film_of(project, comp, item) else { continue };
            let (Some(order), Some(used)) = (order_of(project, layer, item), project.film_use(comp, layer, at)) else {
                continue;
            };
            let (frames, near) = (used.frames, used.near);
            let frozen = matches!(item.params.get("frozen").map(|p| &p.base), Some(Value::Bool(true)));
            out.push(Want { item: item.id, order, frames, near, frozen });
        }
    }
    out.sort_by_key(|want| want.near.is_none());
    out
}
