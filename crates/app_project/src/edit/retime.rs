//! Another frame rate for a comp. All in it stays on its second: what lasted four seconds still does.

use super::Edit;
use super::fixes::carry_fixes;
use crate::schema::Unit;
use crate::{CompId, EditError, FIXES, Items, Key, Layer, Marker, ParamSet, Project, Prop, Span, Swing, TrackId};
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

    fn items(self, items: &mut Items) {
        carry_items(items, &|f| self.frame(f));
        for (family, item) in items.all_mut() {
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
        for fade in [&mut layer.fades.start, &mut layer.fades.finish] {
            fade.long = self.frame(fade.long);
        }
        carry_markers(&mut layer.markers, &|f| self.frame(f));
        carry_params(&mut layer.params, &|f| self.frame(f));
        self.items(&mut layer.items);
    }
}

/// Where what stands on a frame goes when time is counted in another way.
pub(super) type Carry<'a> = &'a dyn Fn(Frame) -> Frame;

pub(super) fn carry_markers(markers: &mut [Marker], to: Carry<'_>) {
    for marker in markers {
        let (start, end) = (to(marker.frame), to(marker.end()));
        // Of a film that goes backwards now the end comes first.
        (marker.length, marker.frame) = (end.max(start) - end.min(start), start.min(end));
    }
}

fn carry_keys(prop: &mut Prop, to: Carry<'_>) {
    let mut all = std::mem::take(&mut prop.keys);
    all.iter_mut().for_each(|key| key.frame = to(key.frame));
    if !all.is_sorted_by_key(|key| key.frame) {
        all = turned(&all);
    }
    for key in all {
        // Two on one frame: the later one is where the movement goes on from.
        prop.keys.pop_if(|last| last.frame == key.frame);
        prop.keys.push(key);
    }
    prop.held = prop.held.take().map(|(frame, value)| (to(frame), value));
}

/// In order again. Where two keys changed places, the way between them goes the other way round.
fn turned(all: &[Key]) -> Vec<Key> {
    let mut order: Vec<_> = all.iter().enumerate().collect();
    order.sort_by_key(|(_, key)| key.frame);
    let mut out: Vec<Key> = order.iter().map(|(_, key)| (*key).clone()).collect();
    for (n, two) in order.windows(2).enumerate() {
        let &[(late, was_last), (early, was_first)] = two else { continue };
        if early + 1 != late {
            continue;
        }
        let back = |swing: &Swing| Swing { reversed: !swing.reversed, ..*swing };
        if let Some([from, to]) = out.get_mut(n..n + 2).and_then(|two| <&mut [Key; 2]>::try_from(two).ok()) {
            (from.after, to.before) = (was_last.before.clone(), was_first.after.clone());
            from.hold = was_first.hold;
            // It has given away how it went on, and gets that of the next two.
            (to.hold, to.after, to.swings) = (false, Vec::new(), Vec::new());
            from.swings = was_first.swings.iter().map(|s| s.as_ref().map(back)).collect();
        }
    }
    out
}

pub(super) fn carry_params(params: &mut ParamSet, to: Carry<'_>) {
    params.iter_mut().for_each(|(_, prop)| carry_keys(prop, to));
}

pub(super) fn carry_items(items: &mut Items, to: Carry<'_>) {
    for (_, item) in items.all_mut() {
        let is_fixes = item.kind.as_str() == FIXES;
        for (key, prop) in item.params.iter_mut() {
            if is_fixes && key.as_str() == "drawing" { carry_fixes(prop, to) } else { carry_keys(prop, to) }
        }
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
        carry_markers(&mut home.markers, &|f| rates.frame(f));
        for mask in home.masks.values_mut().map(Arc::make_mut) {
            carry_params(&mut mask.params, &|f| rates.frame(f));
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
