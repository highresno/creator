//! A parameter over time. The same type for transform, effects, nodes, text, shapes, masks and cameras.

use crate::{Address, Ease, KeyId, Swing, Thing, Value};
use app_time::Frame;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub id: KeyId,
    pub frame: Frame,
    pub value: Value,
    /// Stay on this value until the next key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hold: bool,
    /// How the value leaves this key, one handle per number of the value. Empty = straight.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<Handle>,
    /// How it arrives here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<Handle>,
    /// It swings or bounces on its way to the next key, instead of the handles. One for each number, empty = none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swings: Vec<Option<Swing>>,
}

/// The end of a curve handle, counted from its key towards the neighbour. In shares, so a key that is moved or gets
/// another value keeps the shape. Between two equal values nothing moves, whatever the handles are.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handle {
    /// 0..1 of the time.
    pub time: f64,
    /// 0..1 of the change. Below 0 it goes the wrong way first, above 1 it shoots past.
    pub value: f64,
}

impl Handle {
    /// Straight at the other key.
    const NONE: Self = Self { time: 0.0, value: 0.0 };
}

/// Copies another value, 1:1. `component` picks one number of a pair (0 = x), `None` copies the whole value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    #[serde(default)]
    pub component: Option<u8>,
    pub source: Address,
    #[serde(default)]
    pub source_component: Option<u8>,
}

impl Driver {
    /// `value` with what the source gives in its place. Kinds that do not go together change nothing.
    pub(crate) fn put(&self, value: &Value, source: Value) -> Value {
        let Some(to) = self.component else { return if source.same_kind(value) { source } else { value.clone() } };
        let from = usize::from(self.source_component.unwrap_or(0));
        let Some(number) = source.numbers().get(from).copied() else { return value.clone() };
        value.map(|i, n| if i == usize::from(to) { number } else { n })
    }
}

/// Code he writes to work out a value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expression {
    /// Where it names a layer or another thing there is `@0`, `@1` ...: the place in `refs`. Where it names a word of
    /// the app there is `@` and the code name of the word. The editor shows the names they have now, so renaming never
    /// breaks it. Only `app_expr` reads and writes this form.
    pub source: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<Option<Thing>>,
    pub enabled: bool,
    /// Whose `wiggle` and `random` it has. `None` = its own. The second half of a clip that was split goes on with
    /// those of the first; a copy gets its own again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<Thing>,
}

impl Expression {
    pub fn new(source: impl Into<String>, refs: Vec<Option<Thing>>) -> Self {
        Self { source: source.into(), refs, enabled: true, seed: None }
    }
}

/// A value and everything that can change it over time. Worked out in this order: base, keys, drivers, expression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    /// The value when nothing below changes it.
    pub base: Value,
    /// Sorted by frame, one key per frame. `Edit` keeps it so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<Driver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<Expression>,
    /// Changed by hand between the keys, with auto key off: shown on this one frame until the playhead leaves it
    /// (`Store::playhead_moved`). Never in a file.
    #[serde(skip)]
    pub(crate) held: Option<(Frame, Value)>,
}

impl Key {
    pub fn new(id: KeyId, frame: Frame, value: Value) -> Self {
        Self { id, frame, value, hold: false, after: Vec::new(), before: Vec::new(), swings: Vec::new() }
    }

    /// One curve for each number, and one for a value without numbers.
    fn curves(&self) -> usize {
        self.value.numbers().len().max(1)
    }

    /// Goes evenly to the next key and comes evenly from the one before.
    pub fn is_even(&self) -> bool {
        self.after.is_empty() && self.before.is_empty() && self.swings.iter().all(Option::is_none)
    }

    fn handles_fit(&self) -> bool {
        let fits = |count: usize| count == 0 || count == self.curves();
        let real = |h: &Handle| (0.0..=1.0).contains(&h.time) && h.value.is_finite();
        [self.after.len(), self.before.len(), self.swings.len()].into_iter().all(fits)
            && self.after.iter().chain(&self.before).all(real)
            && self.swings.iter().flatten().all(Swing::is_sound)
    }
}

impl Prop {
    pub fn fixed(base: Value) -> Self {
        Self { base, keys: Vec::new(), drivers: Vec::new(), expression: None, held: None }
    }

    pub fn keyed(base: Value, keys: Vec<Key>) -> Self {
        Self { keys, ..Self::fixed(base) }
    }

    pub fn is_animated(&self) -> bool {
        !self.keys.is_empty()
    }

    pub fn key(&self, id: KeyId) -> Option<&Key> {
        self.keys.iter().find(|k| k.id == id)
    }

    pub fn key_at(&self, frame: Frame) -> Option<&Key> {
        self.keys.binary_search_by_key(&frame, |k| k.frame).ok().and_then(|i| self.keys.get(i))
    }

    /// The value itself and that of each key.
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        std::iter::once(&self.base).chain(self.keys.iter().map(|k| &k.value))
    }

    /// The value itself and that of each key, for a change that has to reach all of them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        let held = self.held.iter_mut().map(|(_, value)| value);
        std::iter::once(&mut self.base).chain(self.keys.iter_mut().map(|k| &mut k.value)).chain(held)
    }

    /// What he changed between the keys on this frame, and no key has. It is gone when the playhead moves. `component` =
    /// one number of a pair.
    pub fn is_only_here(&self, frame: Frame, component: Option<u8>) -> bool {
        let Some((_, held)) = self.held.as_ref().filter(|(at, _)| *at == frame) else { return false };
        let keyed = self.value_of_keys(frame.0 as f64);
        let one = |value: &Value| component.and_then(|c| value.numbers().get(usize::from(c)).copied());
        one(held).zip(one(&keyed)).map_or(*held != keyed, |(a, b)| a != b)
    }

    /// What he changed between the keys, and no key has, is gone.
    pub fn let_go(&mut self) {
        self.held = None;
    }

    /// The value and all its keys so many times as large.
    pub(crate) fn scale_by(&mut self, times: f64) {
        self.values_mut().for_each(|value| *value = value.map(|_, n| n * times));
    }

    /// The value from base and keys. For fields, engine and export ask `Eval`: drivers and expressions come on top.
    /// Held before the first key and after the last one.
    pub fn keyed_value(&self, frame: f64) -> Value {
        // Also in the parts of a frame that motion blur asks for.
        match self.held.as_ref().filter(|(at, _)| at.0 as f64 == frame.round()) {
            Some((_, value)) => value.clone(),
            None => self.value_of_keys(frame),
        }
    }

    fn value_of_keys(&self, frame: f64) -> Value {
        let after = self.keys.partition_point(|k| k.frame.0 as f64 <= frame);
        let next = self.keys.get(after);
        let Some(from) = after.checked_sub(1).and_then(|i| self.keys.get(i)) else {
            return next.map_or_else(|| self.base.clone(), |k| k.value.clone());
        };
        let Some(to) = next.filter(|_| !from.hold) else { return from.value.clone() };
        let amount = (frame - from.frame.0 as f64) / (to.frame - from.frame).0 as f64;
        between(from, to, amount)
    }

    /// How it goes from this key to the next, for one number of the value (0 for one without). `None` = no next key.
    pub fn ease(&self, from: KeyId, component: usize) -> Option<Ease> {
        let at = self.keys.iter().position(|k| k.id == from)?;
        Some(ease_between(self.keys.get(at)?, self.keys.get(at + 1)?, component))
    }

    /// Gives the way from this key to the next another ease. `component` = one number of it, `None` = all. Hold is for
    /// all of them. `false` = there is no next key.
    pub fn set_ease(&mut self, from: KeyId, component: Option<usize>, ease: Ease) -> bool {
        let Some(at) = self.keys.iter().position(|k| k.id == from) else { return false };
        let Some([leave, arrive]) = self.keys.get_mut(at..at + 2) else { return false };
        leave.hold = ease == Ease::Hold;
        if leave.hold || !ease.is_sound() {
            return true;
        }
        let mut all: Vec<Ease> = (0..leave.curves()).map(|i| ease_between(leave, arrive, i)).collect();
        let chosen = all.iter_mut().enumerate().filter(|(i, _)| component.is_none_or(|c| c == *i));
        chosen.for_each(|(_, one)| *one = ease);
        (leave.after, arrive.before, leave.swings) = Default::default();
        if all.iter().any(|one| matches!(one, Ease::Swing(_))) {
            leave.swings = all.iter().map(|one| if let Ease::Swing(s) = one { Some(*s) } else { None }).collect();
        }
        if !all.iter().all(|one| one.is_linear() || matches!(one, Ease::Swing(_))) {
            let handles = |f: fn([f64; 4]) -> Handle| all.iter().map(|one| f(one.handles())).collect();
            leave.after = handles(|[x1, y1, ..]| Handle { time: x1, value: y1 });
            arrive.before = handles(|[.., x2, y2]| Handle { time: 1.0 - x2, value: 1.0 - y2 });
        }
        true
    }

    /// Sets the value of the key on this frame. `new` is the id for a key that is not there yet.
    pub fn set_key(&mut self, frame: Frame, value: Value, new: KeyId) {
        self.held = None;
        match self.keys.binary_search_by_key(&frame, |k| k.frame) {
            Ok(i) => {
                if let Some(key) = self.keys.get_mut(i) {
                    key.value = value;
                }
            }
            Err(i) => self.keys.insert(i, Key::new(new, frame, value)),
        }
    }

    /// An animated value is changed without a key: what the keys say comes back when the playhead moves.
    pub(crate) fn hold_value(&mut self, frame: Frame, value: Value) {
        self.held = (self.value_of_keys(frame.0 as f64) != value).then_some((frame, value));
    }

    /// Takes keys away. When none are left, the value stays what the last one of them was.
    pub fn remove_keys(&mut self, gone: impl Fn(&Key) -> bool) -> bool {
        self.held = None;
        let before = self.keys.len();
        let last = self.keys.last().map(|k| k.value.clone());
        self.keys.retain(|k| !gone(k));
        if let Some(last) = last.filter(|_| self.keys.is_empty()) {
            self.base = last;
        }
        self.keys.len() != before
    }

    /// Puts keys on new frames. Where one lands on a key that stays, the moved one wins.
    pub fn move_keys(&mut self, to: impl Fn(&Key) -> Option<Frame>) {
        self.held = None;
        let (mut moved, mut stay) = (Vec::new(), Vec::new());
        for key in self.keys.drain(..) {
            match to(&key) {
                Some(frame) => moved.push(Key { frame, ..key }),
                None => stay.push(key),
            }
        }
        stay.retain(|k| moved.iter().all(|m| m.frame != k.frame));
        stay.append(&mut moved);
        stay.sort_by_key(|k| k.frame);
        stay.dedup_by_key(|k| k.frame);
        self.keys = stay;
    }

    /// `None` = in order. Else what is wrong.
    pub(crate) fn fault(&self, fits: impl Fn(&Value) -> bool) -> Option<&'static str> {
        let sorted = self.keys.iter().zip(self.keys.iter().skip(1)).all(|(a, b)| a.frame < b.frame);
        match () {
            () if !fits(&self.base) => Some("a value it can not have"),
            () if !sorted => Some("keys out of order"),
            () if !self.keys.iter().map(|k| &k.value).chain(self.held.iter().map(|(_, v)| v)).all(fits) => {
                Some("a key it can not have")
            }
            () if !self.keys.iter().all(Key::handles_fit) => Some("a key with a broken curve"),
            () => None,
        }
    }
}

/// How one number gets from this key to the next one.
fn ease_between(from: &Key, to: &Key, component: usize) -> Ease {
    if from.hold {
        return Ease::Hold;
    }
    if let Some(swing) = from.swings.get(component).copied().flatten() {
        return Ease::Swing(swing);
    }
    let (leave, arrive) = (from.after.get(component), to.before.get(component));
    if leave.or(arrive).is_none() {
        return Ease::LINEAR;
    }
    let (out, back) = (leave.copied().unwrap_or(Handle::NONE), arrive.copied().unwrap_or(Handle::NONE));
    Ease::Curve([out.time, out.value, 1.0 - back.time, 1.0 - back.value])
}

fn between(from: &Key, to: &Key, amount: f64) -> Value {
    if from.after.is_empty() && to.before.is_empty() && from.swings.is_empty() {
        return from.value.mix(&to.value, amount);
    }
    let done = |component| ease_between(from, to, component).at(amount);
    if from.value.numbers().is_empty() {
        return from.value.mix(&to.value, done(0));
    }
    let goal = to.value.numbers();
    from.value.map(|i, a| goal.get(i).map_or(a, |b| a + (b - a) * done(i)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnyId, SwingKind};

    fn number(prop: &Prop, frame: f64) -> f64 {
        prop.keyed_value(frame).number().unwrap()
    }

    fn keyed(keys: &[(i64, f64)]) -> Prop {
        let mut prop = Prop::fixed(Value::Number(7.0));
        for (id, (frame, n)) in (1..).zip(keys) {
            prop.set_key(Frame(*frame), Value::Number(*n), KeyId::from_number(id));
        }
        prop
    }

    #[test]
    fn linear_between_keys_and_held_outside() {
        let prop = keyed(&[(20, 200.0), (10, 100.0)]);
        assert_eq!([0.0, 10.0, 12.5, 20.0, 99.0].map(|f| number(&prop, f)), [100.0, 100.0, 125.0, 200.0, 200.0]);
    }

    #[test]
    fn hold_keeps_the_value_until_the_next_key() {
        let mut prop = keyed(&[(0, 1.0), (10, 2.0)]);
        prop.keys[0].hold = true;
        assert_eq!([0.0, 9.9, 10.0].map(|f| number(&prop, f)), [1.0, 1.0, 2.0]);
    }

    #[test]
    fn handles_ease_and_may_shoot_past() {
        let mut prop = keyed(&[(0, 0.0), (10, 100.0)]);
        prop.keys[0].after = vec![Handle { time: 0.5, value: 0.0 }];
        prop.keys[1].before = vec![Handle { time: 0.5, value: 0.0 }];
        assert!(number(&prop, 2.0) < 15.0 && number(&prop, 8.0) > 85.0);
        assert!((number(&prop, 5.0) - 50.0).abs() < 1e-6);
        prop.keys[1].before = vec![Handle { time: 0.5, value: -0.8 }];
        assert!(number(&prop, 8.0) > 100.0);
    }

    #[test]
    fn an_ease_keeps_its_shape_when_the_keys_get_other_values() {
        for ease in [Ease::Curve([0.5, -0.2, 0.2, 1.4]), Ease::Swing(Swing::new(SwingKind::Spring)), Ease::Hold] {
            let mut prop = keyed(&[(0, 0.0), (10, 100.0), (20, 50.0)]);
            let [first, _, last] = [0, 1, 2].map(|i| prop.keys[i].id);
            assert!(prop.set_ease(first, None, ease) && !prop.set_ease(last, None, ease));
            assert!(prop.ease(first, 0).unwrap().is_like(&ease));
            let share = number(&prop, 6.0) / 100.0;
            prop.set_key(Frame(10), Value::Number(-8.0), last);
            assert!((number(&prop, 6.0) + 8.0 * share).abs() < 1e-9);
            assert!((number(&prop, 15.0) - 21.0).abs() < 1e-9, "the next stretch is as it was");
            prop.set_ease(first, None, Ease::LINEAR);
            assert!(prop.keys.iter().all(|k| k.is_even() && !k.hold), "even is written as nothing");
            assert_eq!(prop.fault(|_| true), None);
        }
    }

    #[test]
    fn one_number_can_go_its_own_way() {
        let mut prop = Prop::fixed(Value::Pair([0.0; 2]));
        let [a, b] = [1, 2].map(KeyId::from_number);
        prop.set_key(Frame(0), Value::Pair([0.0; 2]), a);
        prop.set_key(Frame(10), Value::Pair([10.0; 2]), b);
        let soft = Ease::Curve([0.8, 0.0, 0.9, 0.2]);
        prop.set_ease(a, Some(1), soft);
        assert!(prop.ease(a, 0).unwrap().is_linear() && prop.ease(a, 1).unwrap().is_like(&soft));
        prop.set_ease(a, Some(0), Ease::Swing(Swing::new(SwingKind::Bounce)));
        assert!(prop.ease(a, 1).unwrap().is_like(&soft), "the other one stays");
        assert_eq!(prop.keyed_value(10.0), Value::Pair([10.0; 2]));
        assert_eq!(prop.fault(|_| true), None);
    }

    #[test]
    fn removing_the_last_key_keeps_the_value() {
        let mut prop = keyed(&[(5, 42.0)]);
        assert!(prop.remove_keys(|k| k.frame == Frame(5)));
        assert_eq!((prop.is_animated(), number(&prop, 0.0)), (false, 42.0));
    }

    #[test]
    fn a_moved_key_wins_and_keeps_its_id() {
        let mut prop = keyed(&[(0, 1.0), (10, 2.0), (20, 3.0)]);
        prop.move_keys(|k| (k.frame == Frame(0)).then_some(Frame(10)));
        let left: Vec<_> = prop.keys.iter().map(|k| (k.id.number(), k.frame.0, k.value.clone())).collect();
        assert_eq!(left, [(1, 10, Value::Number(1.0)), (3, 20, Value::Number(3.0))]);
    }
}
