//! What he has put right by hand in what was cut out of a film: drawings that each last from their key to the next. A key
//! with nothing drawn only ends the one before. However the keys are moved or taken away, none lasts longer because of it.

use super::Edit;
use super::retime::Carry;
use crate::content::Drawing;
use crate::{Address, EditError, FIXES, Key, KeyId, Project, Prop, Thing, Value};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Key {
    /// Nothing is drawn from here on.
    pub fn is_blank(&self) -> bool {
        matches!(&self.value, Value::Drawing(drawing) if drawing.strokes.is_empty())
    }
}

/// The frames from one key on, up to where the next one is or nothing more is drawn. `to` = `None`: to the end.
struct Stretch {
    from: Frame,
    to: Option<Frame>,
    key: Key,
}

fn stretches(keys: &[Key]) -> Vec<Stretch> {
    let next = keys.iter().skip(1).map(|k| Some(k.frame)).chain([None]);
    let drawn = keys.iter().zip(next).filter(|(key, _)| !key.is_blank());
    drawn.map(|(key, to)| Stretch { from: key.frame, to, key: key.clone() }).collect()
}

/// Writes them down again. The keys that end them are those that were there.
fn put(prop: &mut Prop, mut all: Vec<Stretch>) {
    all.sort_by_key(|s| s.from);
    let kept: BTreeSet<_> = all.iter().map(|s| s.key.id).collect();
    let mut free = prop.keys.iter().map(|k| k.id).filter(|id| !kept.contains(id)).collect::<Vec<_>>().into_iter();
    let nexts: Vec<_> = all.iter().skip(1).map(|s| Some(s.from)).chain([None]).collect();
    let mut keys: Vec<Key> = Vec::new();
    for (one, next) in all.into_iter().zip(nexts) {
        // Two on one frame: the later one.
        if next == Some(one.from) {
            free = free.chain([one.key.id]).collect::<Vec<_>>().into_iter();
            continue;
        }
        keys.push(Key { frame: one.from, ..one.key });
        let ends = one.to.filter(|to| next.is_none_or(|next| *to < next));
        if let Some((frame, id)) = ends.and_then(|to| Some((to, free.next()?))) {
            keys.push(Key::new(id, frame, nothing()));
        }
    }
    (prop.held, prop.base, prop.keys) = (None, nothing(), keys);
}

fn nothing() -> Value {
    Value::Drawing(Arc::new(Drawing::default()))
}

/// Time is counted in another way, or the film goes the other way. Each is there for one frame at least.
pub(super) fn carry_fixes(prop: &mut Prop, to: Carry<'_>) {
    let mut all = stretches(&prop.keys);
    for one in &mut all {
        let ends = [Some(to(one.from)), one.to.map(to)];
        (one.from, one.to) = match ends {
            [Some(from), Some(to)] if to < from => (to, Some(from)),
            [Some(from), Some(to)] => (from, Some(to.max(from + Frame(1)))),
            [from, _] => (from.unwrap_or(one.from), None),
        };
    }
    put(prop, all);
}

impl Project {
    /// Is this value what he has put right by hand?
    pub fn is_fixes(&self, at: &Address) -> bool {
        let item = if let Thing::Item(id) = at.owner { self.item(id) } else { None };
        at.param.as_str() == "drawing" && item.is_some_and(|i| i.kind.as_str() == FIXES)
    }
}

/// So far apart two keys must be. What ends one may be where the next begins.
fn apart(before: &Key, after: &Key) -> i64 {
    i64::from(!before.is_blank() || after.is_blank())
}

impl Edit<'_> {
    /// Takes away those that begin with one of these keys, or are ended by one.
    pub fn remove_fixes(&mut self, at: &Address, keys: &BTreeSet<KeyId>) -> Result<(), EditError> {
        let prop = self.prop(at)?;
        let ended =
            |s: &Stretch| prop.keys.iter().any(|k| Some(k.frame) == s.to && k.is_blank() && keys.contains(&k.id));
        let mut all = stretches(&prop.keys);
        all.retain(|s| !keys.contains(&s.key.id) && !ended(s));
        put(prop, all);
        Ok(())
    }

    /// Gives keys another time. They push nothing and never pass each other: they stop.
    pub fn shift_fixes(
        &mut self,
        at: &Address,
        keys: &BTreeSet<KeyId>,
        to: impl Fn(Frame) -> Frame,
    ) -> Result<(), EditError> {
        let mut all = self.prop(at)?.keys.clone();
        let is_moved = |key: &Key| keys.contains(&key.id);
        // One that is moved as a whole away from the one it touches leaves the end of that behind.
        let left = |two: &[Key]| match two {
            [before, one, end] => {
                (!before.is_blank() && !is_moved(before) && !one.is_blank() && is_moved(one) && is_moved(end))
                    .then_some(one.frame)
            }
            _ => None,
        };
        let left: Vec<_> = all.windows(3).filter_map(left).collect();
        for frame in left {
            let place = all.partition_point(|k| k.frame < frame);
            all.insert(place, Key::new(self.new_id(), frame, nothing()));
        }
        let mut frames: Vec<i64> = all.iter().map(|k| if is_moved(k) { to(k.frame).0 } else { k.frame.0 }).collect();
        // All as far: then none of them gets shorter when they stop.
        let far: BTreeSet<_> =
            all.iter().zip(&frames).filter(|(k, _)| is_moved(k)).map(|(k, f)| f - k.frame.0).collect();
        if let (Some(by), 1) = (far.first(), far.len()) {
            let mut by = *by;
            for (before, after) in all.iter().zip(all.iter().skip(1)) {
                let room = after.frame.0 - before.frame.0 - apart(before, after);
                match (is_moved(before), is_moved(after)) {
                    (true, false) => by = by.min(room),
                    (false, true) => by = by.max(-room),
                    _ => {}
                }
            }
            frames = all.iter().map(|k| if is_moved(k) { k.frame.0 + by } else { k.frame.0 }).collect();
        }
        let gaps: Vec<_> = all.iter().zip(all.iter().skip(1)).map(|(a, b)| apart(a, b)).collect();
        let mut least = i64::MIN;
        for ((frame, key), gap) in frames.iter_mut().zip(&all).zip(gaps.iter().copied().chain([0])) {
            if is_moved(key) {
                *frame = (*frame).max(least);
            }
            least = *frame + gap;
        }
        let mut most = i64::MAX;
        let gaps = [0].into_iter().chain(gaps).collect::<Vec<_>>();
        for ((frame, key), gap) in frames.iter_mut().zip(&all).zip(gaps).rev() {
            if is_moved(key) {
                *frame = (*frame).min(most);
            }
            most = *frame - gap;
        }
        for (key, frame) in all.iter_mut().zip(frames) {
            key.frame = Frame(frame);
        }
        let all_now = stretches(&all);
        let prop = self.prop(at)?;
        prop.keys = all;
        put(prop, all_now);
        Ok(())
    }
}
