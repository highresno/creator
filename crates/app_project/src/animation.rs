//! A parameter over time. The same type for transform, effects, nodes, text, shapes, masks and cameras.

use crate::{Address, Value};
use app_time::Frame;
use serde::{Deserialize, Serialize};

/// How the value gets from this key to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interpolation {
    #[default]
    Linear,
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub frame: Frame,
    pub value: Value,
    #[serde(default)]
    pub interpolation: Interpolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MixMode {
    #[default]
    Replace,
    Add,
}

/// One layer of keys. Today a value has at most one; the file and the model already hold several, so mixing
/// animations later does not change either (Blender had to rebuild its animation system for this).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AnimationLayer {
    #[serde(default)]
    pub mix: MixMode,
    /// Sorted by frame, one key per frame. `Edit` keeps it so.
    pub keys: Vec<Key>,
}

/// Copies another value, 1:1. `component` picks one number of a pair (0 = x), `None` copies the whole value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub component: Option<u8>,
    pub source: Address,
    pub source_component: Option<u8>,
}

/// A value and everything that can change it over time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    /// The value when nothing below changes it.
    pub base: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animation: Vec<AnimationLayer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<Driver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
}

impl Prop {
    pub fn fixed(base: Value) -> Self {
        Self { base, animation: Vec::new(), drivers: Vec::new(), expression: None }
    }

    /// The keys that fields and the timeline show and edit.
    pub fn keys(&self) -> &[Key] {
        self.animation.first().map_or(&[], |layer| &layer.keys)
    }

    pub fn is_animated(&self) -> bool {
        !self.keys().is_empty()
    }

    pub fn key_at(&self, frame: Frame) -> Option<&Key> {
        let keys = self.keys();
        keys.binary_search_by_key(&frame, |k| k.frame).ok().and_then(|i| keys.get(i))
    }

    /// The value from base and keys. Drivers and expressions need the rest of the project and come on top of this.
    pub fn keyed_value(&self, frame: Frame) -> Value {
        self.animation.iter().fold(self.base.clone(), |below, layer| match (layer.value_at(frame), layer.mix) {
            (None, _) => below,
            (Some(value), MixMode::Replace) => value,
            (Some(value), MixMode::Add) => {
                let add = value.numbers().to_vec();
                below.map(|i, n| n + add.get(i).copied().unwrap_or(0.0))
            }
        })
    }

    pub fn set_key(&mut self, frame: Frame, value: Value) {
        if self.animation.is_empty() {
            self.animation.push(AnimationLayer::default());
        }
        let Some(layer) = self.animation.first_mut() else { return };
        match layer.keys.binary_search_by_key(&frame, |k| k.frame) {
            Ok(i) => {
                if let Some(key) = layer.keys.get_mut(i) {
                    key.value = value;
                }
            }
            Err(i) => layer.keys.insert(i, Key { frame, value, interpolation: Interpolation::default() }),
        }
    }

    /// Takes a key away. When it was the last one, the value stays what it was at that key.
    pub fn remove_key(&mut self, frame: Frame) -> bool {
        let Some(layer) = self.animation.first_mut() else { return false };
        let Ok(i) = layer.keys.binary_search_by_key(&frame, |k| k.frame) else { return false };
        let gone = layer.keys.remove(i);
        if layer.keys.is_empty() {
            self.animation.remove(0);
            self.base = gone.value;
        }
        true
    }

    /// Puts keys at new frames. Where two land on one frame, the moved one wins.
    pub fn move_keys(&mut self, to: impl Fn(Frame) -> Option<Frame>) {
        let Some(layer) = self.animation.first_mut() else { return };
        let (mut moved, mut keys): (Vec<Key>, Vec<Key>) = (Vec::new(), Vec::new());
        for key in layer.keys.drain(..) {
            match to(key.frame) {
                Some(frame) => moved.push(Key { frame, ..key }),
                None => keys.push(key),
            }
        }
        keys.retain(|k| moved.iter().all(|m| m.frame != k.frame));
        keys.append(&mut moved);
        keys.sort_by_key(|k| k.frame);
        keys.dedup_by_key(|k| k.frame);
        layer.keys = keys;
    }
}

impl AnimationLayer {
    /// Held before the first key and after the last one.
    pub fn value_at(&self, frame: Frame) -> Option<Value> {
        let after = self.keys.partition_point(|k| k.frame <= frame);
        let next = self.keys.get(after);
        let Some(previous) = after.checked_sub(1).and_then(|i| self.keys.get(i)) else {
            return next.map(|k| k.value.clone());
        };
        let Some(next) = next.filter(|_| previous.interpolation == Interpolation::Linear) else {
            return Some(previous.value.clone());
        };
        let length = (next.frame - previous.frame).0 as f64;
        Some(previous.value.mix(&next.value, (frame - previous.frame).0 as f64 / length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(prop: &Prop, frame: i64) -> f64 {
        prop.keyed_value(Frame(frame)).numbers()[0]
    }

    fn keyed(keys: &[(i64, f64)]) -> Prop {
        let mut prop = Prop::fixed(Value::Number(7.0));
        for (frame, n) in keys {
            prop.set_key(Frame(*frame), Value::Number(*n));
        }
        prop
    }

    #[test]
    fn linear_between_keys_and_held_outside() {
        let prop = keyed(&[(20, 200.0), (10, 100.0)]);
        assert_eq!([0, 10, 15, 20, 99].map(|f| number(&prop, f)), [100.0, 100.0, 150.0, 200.0, 200.0]);
    }

    #[test]
    fn hold_keeps_the_value_until_the_next_key() {
        let mut prop = keyed(&[(0, 1.0), (10, 2.0)]);
        prop.animation[0].keys[0].interpolation = Interpolation::Hold;
        assert_eq!([0, 9, 10].map(|f| number(&prop, f)), [1.0, 1.0, 2.0]);
    }

    #[test]
    fn removing_the_last_key_keeps_the_value() {
        let mut prop = keyed(&[(5, 42.0)]);
        assert!(prop.remove_key(Frame(5)));
        assert!(!prop.is_animated());
        assert_eq!(number(&prop, 0), 42.0);
    }

    #[test]
    fn a_moved_key_wins_over_the_one_it_lands_on() {
        let mut prop = keyed(&[(0, 1.0), (10, 2.0), (20, 3.0)]);
        prop.move_keys(|f| (f == Frame(0)).then_some(Frame(10)));
        assert_eq!(
            prop.keys().iter().map(|k| (k.frame.0, k.value.numbers()[0])).collect::<Vec<_>>(),
            [(10, 1.0), (20, 3.0)]
        );
    }

    #[test]
    fn a_second_animation_layer_adds() {
        let mut prop = keyed(&[(0, 10.0)]);
        prop.animation.push(AnimationLayer {
            mix: MixMode::Add,
            keys: vec![Key { frame: Frame(0), value: Value::Number(5.0), interpolation: Interpolation::Linear }],
        });
        assert_eq!(number(&prop, 3), 15.0);
    }
}
