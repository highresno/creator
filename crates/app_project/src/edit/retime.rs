//! Another frame rate for a comp. All in it stays on its second: what lasted four seconds still does.

use super::Edit;
use crate::schema::Unit;
use crate::{CompId, EditError, Items, Layer, Marker, ParamSet, Project, Prop, Span, TrackId};
use app_time::{Fps, Frame};
use std::collections::BTreeMap;
use std::sync::Arc;

/// From one rate to another.
#[derive(Clone, Copy)]
struct Rates(Fps, Fps);

impl Rates {
    /// The nearest frame. What came after something else never comes before it.
    fn frame(self, frame: Frame) -> Frame {
        Frame(self.0.carry(frame.0 as f64, self.1).round() as i64)
    }

    /// Never nothing: a clip of one frame is one frame.
    fn span(self, span: Span) -> Span {
        let start = self.frame(span.start);
        Span { start, end: self.frame(span.end).max(start + Frame(1)) }
    }

    fn markers(self, markers: &mut [Marker]) {
        for marker in markers {
            let start = self.frame(marker.frame);
            (marker.length, marker.frame) = (self.frame(marker.end()) - start, start);
        }
    }

    fn keys(self, prop: &mut Prop) {
        let mut keys: Vec<crate::Key> = Vec::with_capacity(prop.keys.len());
        for mut key in std::mem::take(&mut prop.keys) {
            key.frame = self.frame(key.frame);
            // Two on one frame: the later one is where the movement goes on from.
            keys.pop_if(|last| last.frame == key.frame);
            keys.push(key);
        }
        prop.keys = keys;
        prop.held = prop.held.take().map(|(frame, value)| (self.frame(frame), value));
    }

    fn params(self, params: &mut ParamSet) {
        params.iter_mut().for_each(|(_, prop)| self.keys(prop));
    }

    fn items(self, items: &mut Items) {
        for (family, item) in items.all_mut() {
            self.params(&mut item.params);
            // Values that are counted in frames themselves.
            for spec in item.spec(family).iter().flat_map(|s| s.params).filter(|p| p.unit == Unit::Frames) {
                if let Some(prop) = item.params.get_mut(&spec.key) {
                    prop.scale_by(self.0.carry(1.0, self.1));
                }
            }
        }
    }

    fn layer(self, layer: &mut Layer) {
        layer.span = self.span(layer.span);
        self.markers(&mut layer.markers);
        self.params(&mut layer.params);
        self.items(&mut layer.items);
    }
}

impl Edit<'_> {
    pub fn retime_comp(&mut self, id: CompId, fps: Fps) -> Result<(), EditError> {
        self.keep_places(id, &|_| false, |e| e.count_in(id, fps))
    }

    fn count_in(&mut self, id: CompId, fps: Fps) -> Result<(), EditError> {
        let home = self.comp(id)?;
        let rates = Rates(home.fps, fps);
        if home.fps == fps {
            return Ok(());
        }
        (home.fps, home.range) = (fps, rates.span(home.range));
        rates.markers(&mut home.markers);
        for mask in home.masks.values_mut().map(Arc::make_mut) {
            rates.params(&mut mask.params);
            rates.items(&mut mask.items);
        }
        let mut layers: Vec<&mut Layer> = home.layers.values_mut().map(Arc::make_mut).collect();
        layers.sort_by_key(|l| l.span.start);
        // Where the clips on each track ended and end now.
        let mut ends: BTreeMap<TrackId, Vec<[Frame; 2]>> = BTreeMap::new();
        for layer in layers {
            let was = layer.span;
            rates.layer(layer);
            // Clips of a frame or two may have lost their place to the one before. Those that lay over it still may.
            let ends = ends.entry(layer.track).or_default();
            let free = ends.iter().filter(|[then, _]| *then <= was.start).map(|[_, now]| *now).max();
            layer.span.start = layer.span.start.max(free.unwrap_or(layer.span.start));
            layer.span.end = layer.span.end.max(layer.span.start + Frame(1));
            ends.retain(|[then, now]| *then > was.start || Some(*now) == free);
            ends.push([was.end, layer.span.end]);
        }
        // Nothing moves in time, so this also goes for locked ones.
        self.freed.extend(self.project.comp(id).into_iter().flat_map(|c| c.layers()).map(|l| l.id));
        Ok(())
    }
}

impl Project {
    /// The same project with this comp in another rate, to copy out of it.
    pub fn with_rate(&self, comp: CompId, fps: Fps) -> Result<Self, EditError> {
        let mut new = self.clone();
        Edit::new(&mut new).retime_comp(comp, fps)?;
        Ok(new)
    }
}
