use super::Edit;
use crate::content::Font;
use crate::schema::{AXIS, ParamSpec, Sizes};
use crate::{Address, Driver, EditError, Key, KeyId, ParamSet, Prop, Thing, Value};
use app_time::Frame;
use std::borrow::Cow;

/// Another font has other axes: each gets the font's own default, the optical size follows the size of the letters.
/// Keys stay; values of axes the new font lacks wait for the old font to come back.
pub(super) fn fill_axes(params: &mut ParamSet, font: &Font) {
    let size = params.get("font_size").and_then(|p| p.base.number());
    for axis in &font.axes {
        let size = size.filter(|_| axis.tag == "opsz").map(|s| s.max(axis.min).min(axis.max));
        let (key, value) = (format!("{AXIS}{}", axis.tag), Value::Number(size.unwrap_or(axis.default)));
        match params.get_mut(&key) {
            Some(prop) => prop.base = value,
            None => params.insert(&key, Prop::fixed(value)),
        }
    }
}

impl Edit<'_> {
    /// The value is changed by a field, a drag or a paste. A value without keys never gets one from this. One with keys
    /// gets a key on this frame with auto key on, or when it has one here already. Else what he sees is held until the
    /// playhead moves: a key is something he asks for.
    pub fn change_value(&mut self, at: &Address, frame: Frame, value: &Value, auto_key: bool) -> Result<(), EditError> {
        let spec = self.spec(at)?;
        let value = spec.accept(value).ok_or_else(|| EditError::BadValue(format!("{value:?} for {}", spec.key)))?;
        let new: KeyId = self.new_id();
        let prop = self.prop(at)?;
        let was = prop.base.clone();
        // A number that follows another value keeps its own under it.
        let own = prop.keyed_value(frame.0 as f64);
        let own = own.numbers();
        let is_driven = |i: usize| prop.drivers.iter().any(|d| d.component.is_some_and(|c| usize::from(c) == i));
        let value = value.map(|i, n| own.get(i).copied().filter(|_| is_driven(i)).unwrap_or(n));
        match (prop.is_animated(), auto_key || prop.key_at(frame).is_some()) {
            (false, _) => prop.base = value.clone(),
            (true, true) => prop.set_key(frame, value.clone(), new),
            (true, false) => prop.hold_value(frame, value.clone()),
        }
        if let (Thing::Layer(id), Value::Font(font), "font") = (at.owner, &value, at.param.as_str()) {
            fill_axes(&mut self.layer(id)?.params, font);
        }
        if matches!(at.param.as_str(), "crop_shape" | "film_range") {
            self.begin_with_the_comp(at, &was, &value);
        }
        Ok(())
    }

    /// A key with the value shown now.
    pub fn add_key(&mut self, at: &Address, frame: Frame) -> Result<(), EditError> {
        let value = self.project.value(at, frame).ok_or(EditError::Missing("the value"))?;
        self.set_key(at, frame, &value)
    }

    /// A key with this value, whether the value has keys already or not.
    pub fn set_key(&mut self, at: &Address, frame: Frame, value: &Value) -> Result<(), EditError> {
        let spec = self.spec(at)?;
        if !spec.keyable {
            return Err(EditError::BadValue(format!("{} can not have keyframes", at.param.as_str())));
        }
        let value = spec.accept(value).ok_or_else(|| EditError::BadValue(format!("{value:?} for {}", spec.key)))?;
        let new = self.new_id();
        self.prop(at)?.set_key(frame, value, new);
        Ok(())
    }

    /// This key with its curves, from another place. One on its frame gives way.
    pub fn put_key(&mut self, at: &Address, key: Key) -> Result<KeyId, EditError> {
        let frame = key.frame;
        self.set_key(at, frame, &key.value)?;
        let there = self.prop(at)?.keys.iter_mut().find(|k| k.frame == frame).ok_or(EditError::Missing("the key"))?;
        *there = Key { id: there.id, value: there.value.clone(), ..key };
        Ok(there.id)
    }

    /// Takes the chosen keys away. With the last one the value stays what that one was.
    pub fn remove_keys(&mut self, at: &Address, gone: impl Fn(&Key) -> bool) -> Result<(), EditError> {
        if self.prop(at)?.remove_keys(gone) { Ok(()) } else { Err(EditError::Missing("the keyframe")) }
    }

    /// Takes all keys away. The value stays what it is at `frame`.
    pub fn clear_keys(&mut self, at: &Address, frame: Frame) -> Result<(), EditError> {
        let prop = self.prop(at)?;
        prop.base = prop.keyed_value(frame.0 as f64);
        prop.keys.clear();
        prop.held = None;
        Ok(())
    }

    /// What was changed between keys and never got one is let go of. `false` = there was nothing.
    pub(crate) fn let_go_of_held(&mut self) -> Result<bool, EditError> {
        let project = &*self.project;
        let owners = project.holders().into_iter().flat_map(|h| project.owners_in(h));
        let all = owners.filter_map(|o| Some((o, project.params(o)?)));
        let held = all.flat_map(|(o, params)| {
            params
                .iter()
                .filter(|(_, p)| p.held.is_some())
                .map(move |(key, _)| Address { owner: o, param: key.clone() })
        });
        let held: Vec<Address> = held.collect();
        held.iter().try_for_each(|at| self.prop(at).map(|p| p.held = None))?;
        Ok(!held.is_empty())
    }

    /// Back to the default. Keys, drivers and the expression go with it.
    pub fn reset_value(&mut self, at: &Address) -> Result<(), EditError> {
        let new = self.project.default_of(at).ok_or(EditError::Missing("the value"))?;
        *self.prop(at)? = Prop::fixed(new);
        Ok(())
    }

    /// Makes a value follow another one. One driver per number; a new one replaces the old. An expression goes: a value
    /// is worked out by the one or the other.
    pub fn add_driver(&mut self, at: &Address, driver: Driver) -> Result<(), EditError> {
        let prop = self.prop(at)?;
        prop.expression = None;
        let drivers = &mut prop.drivers;
        drivers.retain(|d| d.component != driver.component);
        drivers.push(driver);
        Ok(())
    }

    /// For what the functions above do not cover. Checked like everything else when the edit ends.
    pub fn prop(&mut self, at: &Address) -> Result<&mut Prop, EditError> {
        let new = match self.project.prop_or_new(at) {
            Some(Cow::Owned(new)) => Some(new),
            _ => None,
        };
        let params = match at.owner {
            Thing::Layer(id) => &mut self.layer(id)?.params,
            Thing::Mask(id) => &mut self.mask(id)?.params,
            Thing::Item(id) => &mut self.item(id)?.params,
            _ => return Err(EditError::Missing("the value")),
        };
        if let Some(new) = new {
            params.insert(at.param.as_str(), new);
        }
        params.get_mut(at.param.as_str()).ok_or(EditError::Missing("the value"))
    }

    fn spec(&self, at: &Address) -> Result<Cow<'static, ParamSpec>, EditError> {
        self.project.spec(at).ok_or(EditError::Missing("the value"))
    }

    /// What defaults are counted from: the layer a thing is on, else its comp, else nothing (a graph).
    pub(super) fn sizes(&self, owner: Thing) -> Result<Sizes, EditError> {
        self.project.sizes_of(owner).ok_or(EditError::Missing("the owner"))
    }
}
