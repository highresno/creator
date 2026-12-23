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
    /// The value is changed by a field, a drag or a paste. An animated value gets a key on this frame, so an edit is
    /// never lost when the playhead moves; with auto key on, every value does.
    pub fn change_value(&mut self, at: &Address, frame: Frame, value: &Value, auto_key: bool) -> Result<(), EditError> {
        let spec = self.spec(at)?;
        let value = spec.accept(value).ok_or_else(|| EditError::BadValue(format!("{value:?} for {}", spec.key)))?;
        let new: KeyId = self.new_id();
        let prop = self.prop(at)?;
        if prop.is_animated() || (auto_key && spec.keyable) {
            prop.set_key(frame, value.clone(), new);
        } else {
            prop.base = value.clone();
        }
        if let (Thing::Layer(id), Value::Font(font), "font") = (at.owner, &value, at.param.as_str()) {
            fill_axes(&mut self.layer(id)?.params, font);
        }
        Ok(())
    }

    /// A key with the value shown now.
    pub fn add_key(&mut self, at: &Address, frame: Frame) -> Result<(), EditError> {
        if !self.spec(at)?.keyable {
            return Err(EditError::BadValue(format!("{} can not have keyframes", at.param.as_str())));
        }
        let value = self.project.value(at, frame).ok_or(EditError::Missing("the value"))?;
        let new = self.new_id();
        self.prop(at)?.set_key(frame, value, new);
        Ok(())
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
        Ok(())
    }

    /// Back to the default. Keys, drivers and the expression go with it.
    pub fn reset_value(&mut self, at: &Address) -> Result<(), EditError> {
        let (spec, sizes) = (self.spec(at)?, self.sizes(at.owner)?);
        *self.prop(at)? = Prop::fixed(spec.default_value(sizes));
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
        let params = match at.owner {
            Thing::Layer(id) => &mut self.layer(id)?.params,
            Thing::Mask(id) => &mut self.mask(id)?.params,
            Thing::Item(id) => &mut self.item(id)?.params,
            Thing::Comp(_) | Thing::Track(_) | Thing::Graph(_) | Thing::Media(_) => {
                return Err(EditError::Missing("the value"));
            }
        };
        params.get_mut(at.param.as_str()).ok_or(EditError::Missing("the value"))
    }

    fn spec(&self, at: &Address) -> Result<Cow<'static, ParamSpec>, EditError> {
        self.project.spec(at).ok_or(EditError::Missing("the value"))
    }

    /// What defaults are counted from: the layer a thing is on, else its comp, else nothing (a graph).
    pub(super) fn sizes(&self, owner: Thing) -> Result<Sizes, EditError> {
        let holder = if let Thing::Item(id) = owner { self.project.holder(id) } else { Some(owner) };
        let holder = holder.ok_or(EditError::Missing("the owner"))?;
        let Some(comp) = self.project.comp_of(holder) else { return Ok(Sizes { comp: [0.0; 2], layer: [0.0; 2] }) };
        let whole = comp.size.map(f64::from);
        Ok(match holder {
            Thing::Layer(id) => {
                let layer = comp.layer(id).ok_or(EditError::Missing("the layer"))?;
                self.project.sizes(comp, layer)
            }
            _ => Sizes { comp: whole, layer: whole },
        })
    }
}
