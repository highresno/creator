//! What the project has use for: every cutout, and the frames of the film its layer shows.

use crate::order::Order;
use app_project::{Comp, CompId, Item, ItemId, Layer, LayerKind, Project, Span, Thing, Value};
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

/// The part of a clip that is in the film he makes. All of it when nothing of it is, or he looks at it outside.
fn used_of(clip: Span, range: Span, at: Option<Frame>) -> Span {
    let used = Span { start: clip.start.max(range.start), end: clip.end.min(range.end) };
    let is_outside = at.is_some_and(|at| clip.contains(at) && !range.contains(at));
    if used.start < used.end && !is_outside { used } else { clip }
}

/// Those in the comp he works in first.
pub(crate) fn wants(project: &Project, at: Option<(CompId, Frame)>) -> Vec<Want> {
    let mut out = Vec::new();
    for comp in project.comps() {
        let items = comp.masks().flat_map(|m| m.items.all()).map(|(_, item)| item);
        for item in items.filter(|i| i.kind.as_str() == CUTOUT && i.enabled) {
            let Some(layer) = film_of(project, comp, item) else { continue };
            let (Some(order), LayerKind::Video { media }) = (order_of(project, layer, item), &layer.kind) else {
                continue;
            };
            let Some(film) = project.media_item(*media) else { continue };
            let shown = |frame: i64| {
                let frame = film.frame_at(layer.source_time(frame as f64, comp.fps));
                frame.map_or(0, |f| f.0)
            };
            let at_here = at.filter(|(id, _)| *id == comp.id).map(|(_, frame)| frame);
            let span = used_of(layer.span, comp.range, at_here);
            let frames = [shown(span.start.0), shown(span.end.0 - 1)];
            if frames[1] < frames[0] {
                continue;
            }
            let near = at_here.map(|frame| shown(frame.0).clamp(frames[0], frames[1]));
            let frozen = matches!(item.params.get("frozen").map(|p| &p.base), Some(Value::Bool(true)));
            out.push(Want { item: item.id, order, frames, near, frozen });
        }
    }
    out.sort_by_key(|want| want.near.is_none());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_in_the_film_is_made_unless_he_looks_outside_it() {
        let span = |start, end| Span { start: Frame(start), end: Frame(end) };
        let used = |clip, at: Option<i64>| used_of(clip, span(0, 100), at.map(Frame));
        assert_eq!(used(span(-20, 9000), Some(50)), span(0, 100));
        assert_eq!(used(span(-20, 9000), None), span(0, 100));
        assert_eq!(used(span(-20, 9000), Some(500)), span(-20, 9000));
        assert_eq!(used(span(200, 300), Some(50)), span(200, 300));
        assert_eq!(used(span(20, 30), Some(500)), span(20, 30));
    }
}
