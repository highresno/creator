//! The changes that can be made. A new kind of change is a function here (or in a file beside this one), so every
//! panel, command and test makes it the same way.

use crate::layer::{Effect, Layer, LayerKind, ParamSet, Span};
use crate::project::{Comp, MediaItem, MediaKind, Project, Track};
use crate::schema::{self, ParamSpec, Sizes};
use crate::{
    Address, AnyId, CompId, Driver, EditError, EffectId, LayerId, MediaId, Name, Owner, ParamKey, Prop, TrackId, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

/// The only thing that can change a project. Handed out by `Store::edit` and `Store::drag`, nowhere else.
#[derive(Debug)]
pub struct Edit<'a> {
    pub(crate) project: &'a mut Project,
}

impl Edit<'_> {
    pub fn project(&self) -> &Project {
        self.project
    }

    pub fn new_id<T: AnyId>(&mut self) -> T {
        let id = T::from_number(self.project.next_id);
        self.project.next_id = self.project.next_id.saturating_add(1);
        id
    }

    // ---------- comps, tracks and media ----------

    pub fn add_comp(&mut self, name: Name, size: [u32; 2], fps: Fps, length: Frame) -> CompId {
        let id = self.new_id();
        let track = Track { id: self.new_id(), name: String::new(), locked: false, muted: false, color: None };
        let range = Span { start: Frame(0), end: length };
        let comp = Comp { id, name, size, fps, range, tracks: vec![track], layers: Default::default() };
        self.project.comps.insert(id, Arc::new(comp));
        id
    }

    pub fn comp(&mut self, id: CompId) -> Result<&mut Comp, EditError> {
        self.project.comps.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the comp"))
    }

    /// A new track right above `below`, or on top.
    pub fn add_track(&mut self, comp: CompId, below: Option<TrackId>) -> Result<TrackId, EditError> {
        let id = self.new_id();
        let comp = self.comp(comp)?;
        let at = below.and_then(|b| comp.tracks.iter().position(|t| t.id == b)).map_or(comp.tracks.len(), |i| i + 1);
        comp.tracks.insert(at, Track { id, name: String::new(), locked: false, muted: false, color: None });
        Ok(id)
    }

    pub fn add_media(&mut self, kind: MediaKind, name: &str, path: &str) -> MediaId {
        let id = self.new_id();
        let item = MediaItem { id, kind, name: name.to_owned(), path: path.to_owned(), size: [0, 0], seconds: 0.0 };
        self.project.media.insert(id, Arc::new(item));
        id
    }

    pub fn media_item(&mut self, id: MediaId) -> Result<&mut MediaItem, EditError> {
        self.project.media.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the media"))
    }

    // ---------- layers and effects ----------

    /// A new layer with the default of every value.
    pub fn add_layer(
        &mut self,
        comp: CompId,
        track: TrackId,
        span: Span,
        kind: LayerKind,
        name: Name,
    ) -> Result<LayerId, EditError> {
        let id = self.new_id();
        let mut layer = Layer {
            id,
            kind,
            name,
            track,
            span,
            source_start: 0.0,
            parent: None,
            muted: false,
            sound_off: false,
            params: ParamSet::default(),
            effects: Vec::new(),
        };
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        // The layer's own size may come from one of its values, so those are set before the sizes are asked for.
        for own_size_first in [true, false] {
            let sizes = self.project.sizes(&home, &layer);
            let specs = schema::layer_params(&layer.kind).filter(|s| (s.key == "solid_size") == own_size_first);
            layer.params.add_missing(specs, sizes);
        }
        self.comp(comp)?.layers.insert(id, Arc::new(layer));
        Ok(id)
    }

    pub fn layer(&mut self, comp: CompId, id: LayerId) -> Result<&mut Layer, EditError> {
        self.comp(comp)?.layers.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the layer"))
    }

    /// Takes a layer away. What pointed at it is set free and keeps the value it has at `frame`.
    pub fn remove_layer(&mut self, comp: CompId, id: LayerId, frame: Frame) -> Result<(), EditError> {
        self.release_drivers(frame, |owner| owner.comp() == comp && owner.layer() == id);
        let home = self.comp(comp)?;
        let gone = home.layers.remove(&id).ok_or(EditError::Missing("the layer"))?;
        let orphans: Vec<LayerId> = home.layers.values().filter(|l| l.parent == Some(id)).map(|l| l.id).collect();
        for child in orphans {
            self.layer(comp, child)?.parent = gone.parent;
        }
        Ok(())
    }

    /// A new effect at the end of the layer's list, with the default of every value.
    pub fn add_effect(&mut self, comp: CompId, layer: LayerId, kind: &str) -> Result<EffectId, EditError> {
        let spec = schema::effect(kind).ok_or(EditError::Missing("the effect"))?;
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        let host = home.layers.get(&layer).ok_or(EditError::Missing("the layer"))?;
        let sizes = self.project.sizes(&home, host);
        let mut params = ParamSet::default();
        params.add_missing(schema::effect_params(spec), sizes);
        let id = self.new_id();
        let effect = Effect { id, kind: ParamKey::new(kind), name: None, enabled: true, params };
        self.layer(comp, layer)?.effects.push(effect);
        Ok(id)
    }

    pub fn remove_effect(&mut self, owner: Owner, frame: Frame) -> Result<(), EditError> {
        let Owner::Effect { comp, layer, effect } = owner else { return Err(EditError::Missing("the effect")) };
        self.release_drivers(frame, |o| o == owner);
        let effects = &mut self.layer(comp, layer)?.effects;
        let before = effects.len();
        effects.retain(|e| e.id != effect);
        if effects.len() == before { Err(EditError::Missing("the effect")) } else { Ok(()) }
    }

    /// Gives every layer and effect the values its kind has got since the file was saved.
    pub(crate) fn add_missing_values(&mut self) {
        let before = self.project.clone();
        for home in before.comps() {
            for host in home.layers.values() {
                let sizes = before.sizes(home, host);
                let Ok(layer) = self.layer(home.id, host.id) else { continue };
                layer.params.add_missing(schema::layer_params(&host.kind), sizes);
                for effect in &mut layer.effects {
                    if let Some(spec) = schema::effect(effect.kind.as_str()) {
                        effect.params.add_missing(schema::effect_params(spec), sizes);
                    }
                }
            }
        }
    }

    // ---------- values ----------

    /// What a field does. An animated value gets a key on this frame, so an edit is never lost when the playhead
    /// moves; with auto key on, every value does.
    pub fn change_value(&mut self, at: &Address, frame: Frame, value: &Value, auto_key: bool) -> Result<(), EditError> {
        let spec = self.spec(at)?;
        let value = accept(spec, value)?;
        let prop = self.prop(at)?;
        if prop.is_animated() || (auto_key && spec.keyable) {
            prop.set_key(frame, value);
        } else {
            prop.base = value;
        }
        Ok(())
    }

    /// A key with the value shown now.
    pub fn add_key(&mut self, at: &Address, frame: Frame) -> Result<(), EditError> {
        if !self.spec(at)?.keyable {
            return Err(EditError::BadValue(format!("{} can not have keyframes", at.param.as_str())));
        }
        let value = self.project.value(at, frame).ok_or(EditError::Missing("the value"))?;
        self.prop(at)?.set_key(frame, value);
        Ok(())
    }

    pub fn remove_key(&mut self, at: &Address, frame: Frame) -> Result<(), EditError> {
        if self.prop(at)?.remove_key(frame) { Ok(()) } else { Err(EditError::Missing("the keyframe")) }
    }

    /// Back to the default. Keys, drivers and the expression go with it.
    pub fn reset_value(&mut self, at: &Address) -> Result<(), EditError> {
        let spec = self.spec(at)?;
        let sizes = self.sizes(at.owner)?;
        *self.prop(at)? = Prop::fixed(spec.default_value(sizes));
        Ok(())
    }

    /// Makes a value follow another one. One driver per number; a new one replaces the old.
    pub fn add_driver(&mut self, at: &Address, driver: Driver) -> Result<(), EditError> {
        let drivers = &mut self.prop(at)?.drivers;
        drivers.retain(|d| d.component != driver.component);
        drivers.push(driver);
        Ok(())
    }

    /// For what the functions above do not cover. Checked like everything else when the edit ends.
    pub fn prop(&mut self, at: &Address) -> Result<&mut Prop, EditError> {
        let layer = self.layer(at.owner.comp(), at.owner.layer())?;
        let params = match at.owner {
            Owner::Layer { .. } => Some(&mut layer.params),
            Owner::Effect { effect, .. } => layer.effects.iter_mut().find(|e| e.id == effect).map(|e| &mut e.params),
        };
        params.and_then(|p| p.get_mut(at.param.as_str())).ok_or(EditError::Missing("the value"))
    }

    fn spec(&self, at: &Address) -> Result<&'static ParamSpec, EditError> {
        self.project.spec(at).ok_or(EditError::Missing("the value"))
    }

    fn sizes(&self, owner: Owner) -> Result<Sizes, EditError> {
        let comp = self.project.comp(owner.comp()).ok_or(EditError::Missing("the comp"))?;
        let layer = comp.layers.get(&owner.layer()).ok_or(EditError::Missing("the layer"))?;
        Ok(self.project.sizes(comp, layer))
    }

    /// Frees every value that follows something about to go; each keeps the value it has at `frame`.
    fn release_drivers(&mut self, frame: Frame, going: impl Fn(Owner) -> bool) {
        let follows = |p: &Prop| p.drivers.iter().any(|d| going(d.source.owner));
        let mut held = Vec::new();
        for at in crate::check::driven(self.project) {
            if self.project.prop(&at).is_some_and(follows) {
                held.extend(self.project.value(&at, frame).map(|value| (at, value)));
            }
        }
        for (at, value) in held {
            if let Ok(prop) = self.prop(&at) {
                prop.drivers.retain(|d| !going(d.source.owner));
                if !prop.is_animated() {
                    prop.base = value;
                }
            }
        }
    }
}

fn accept(spec: &ParamSpec, value: &Value) -> Result<Value, EditError> {
    spec.accept(value).ok_or_else(|| EditError::BadValue(format!("{value:?} does not fit {}", spec.key)))
}
