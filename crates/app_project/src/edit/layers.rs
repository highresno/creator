use super::Edit;
use super::values::fill_axes;
use crate::layer::{Layer, LayerKind, Span};
use crate::schema;
use crate::{CompId, EditError, Eval, Home, LayerId, Moment, Name, ParamSet, Thing, TrackId, Value};
use app_geom::Mat3;
use app_time::Frame;
use std::sync::Arc;

impl Edit<'_> {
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
            items: Default::default(),
            markers: Vec::new(),
            color: None,
        };
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        // The layer's own size may come from one of its values, so those are set before the sizes are asked for.
        for own_size_first in [true, false] {
            let sizes = self.project.sizes(&home, &layer);
            let specs = schema::layer_params(&layer.kind).filter(|s| (s.key == "solid_size") == own_size_first);
            layer.params.add_missing(specs, sizes);
        }
        if let Some(Value::Font(font)) = layer.params.get("font").map(|p| p.base.clone()) {
            fill_axes(&mut layer.params, &font);
        }
        self.comp(comp)?.layers.insert(id, Arc::new(layer));
        self.file(id, Home::Comp(comp));
        Ok(id)
    }

    pub fn layer(&mut self, id: LayerId) -> Result<&mut Layer, EditError> {
        let comp = self.home_comp(Thing::Layer(id))?;
        self.comp(comp)?.layers.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the layer"))
    }

    /// Moves a layer in time, with all its keys and markers. Never change `span.start` to move a layer: the keys would stay behind.
    pub fn move_layer(&mut self, id: LayerId, by: Frame) -> Result<(), EditError> {
        let layer = self.layer(id)?;
        layer.span = layer.span.moved(by);
        layer.markers.iter_mut().for_each(|m| m.frame = m.frame + by);
        for params in layer.param_sets_mut() {
            params.iter_mut().for_each(|(_, prop)| prop.keys.iter_mut().for_each(|k| k.frame = k.frame + by));
        }
        Ok(())
    }

    /// Ties a layer to another one, or frees it. It stays where it is at `frame`, and so do its keys to each other.
    pub fn set_parent(&mut self, id: LayerId, parent: Option<LayerId>, frame: Frame) -> Result<(), EditError> {
        let comp = self.home_comp(Thing::Layer(id))?;
        if self.project.layer(id).is_some_and(|l| l.is_in_space()) {
            return self.set_parent_in_space(id, parent, Moment::new(comp, frame));
        }
        let above = |edit: &Self, parent: Option<LayerId>| {
            parent.map_or(Mat3::IDENTITY, |p| Eval::new(edit.project).flat_matrix(p, Moment::new(comp, frame)))
        };
        let old = above(self, self.project.layer(id).and_then(|l| l.parent));
        // Under a parent squeezed flat there is no place to keep; it is then tied as it is.
        let change = above(self, parent).inverse().map_or(Mat3::IDENTITY, |new| new.after(&old));
        self.layer(id)?.parent = parent;
        if change != Mat3::IDENTITY {
            self.rebase(id, &change)?;
        }
        Ok(())
    }

    /// Puts `change` in front of the layer's place, in the value and in every key.
    fn rebase(&mut self, id: LayerId, change: &Mat3) -> Result<(), EditError> {
        let (turn, [sx, sy]) = change.turn_and_scale();
        let params = &mut self.layer(id)?.params;
        let mut each = |key: &str, new: &dyn Fn(&Value) -> Value| {
            if let Some(prop) = params.get_mut(key) {
                prop.base = new(&prop.base);
                prop.keys.iter_mut().for_each(|k| k.value = new(&k.value));
            }
        };
        each("position", &|v| v.pair().map_or_else(|| v.clone(), |p| Value::Pair(change.point(p))));
        each("rotation", &|v| v.map(|_, r| r + turn));
        each("scale", &|v| v.map(|i, s| s * if i == 0 { sx } else { sy }));
        Ok(())
    }
}
