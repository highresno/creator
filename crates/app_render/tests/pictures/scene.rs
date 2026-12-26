//! A small comp to put things in and look at.

use app_project::content::BrushStroke;
use app_project::{
    Address, CompId, Edit, EditError, Family, ItemId, LayerId, LayerKind, Name, Place, Span, Store, Thing, Value,
};
use app_render::{Gpu, NoMedia, Pixels, Renderer, Shot, Sources};
use app_text::Fonts;
use app_time::{Fps, Frame};
use std::sync::Arc;

pub const SIZE: [u32; 2] = [64, 32];

pub struct Scene {
    pub store: Store,
    pub comp: CompId,
    pub frame: f64,
    pub renderer: Renderer,
    pub sources: Sources,
}

impl Scene {
    pub fn new() -> Self {
        Self::of(SIZE)
    }

    pub fn of(size: [u32; 2]) -> Self {
        let mut store = Store::default();
        let comp = store
            .edit("test", Place::default(), |e| Ok(e.add_comp(Name::Word("test".into()), size, Fps::FPS_25, Frame(50))))
            .unwrap();
        let gpu = Gpu::without_window().expect("no graphics card: apt install mesa-vulkan-drivers");
        let sources = Sources { fonts: Arc::new(Fonts::new()), expressions: None, media: Arc::new(NoMedia) };
        Self { store, comp, frame: 0.0, renderer: Renderer::new(gpu), sources }
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    /// Each on a track of its own, above the last.
    pub fn add(&mut self, kind: LayerKind) -> LayerId {
        let comp = self.comp;
        self.edit(|e| {
            let track = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(50) };
            e.add_layer(comp, track, span, kind, Name::Word("test".into()))
        })
    }

    pub fn solid(&mut self, color: [f64; 4]) -> LayerId {
        let layer = self.add(LayerKind::Solid);
        self.set(Thing::Layer(layer), "solid_color", Value::Color(color));
        layer
    }

    pub fn set(&mut self, owner: Thing, param: &str, value: Value) {
        self.edit(|e| e.change_value(&Address::new(owner, param), Frame(0), &value, false));
    }

    pub fn effect(&mut self, layer: LayerId, kind: &str) -> ItemId {
        self.edit(|e| e.add_item(Thing::Layer(layer), Family::Effect, kind))
    }

    /// An effect with these values.
    pub fn effect_with(&mut self, layer: LayerId, kind: &str, values: &[(&str, Value)]) -> Thing {
        let effect = Thing::Item(self.effect(layer, kind));
        for (param, value) in values {
            self.set(effect, param, value.clone());
        }
        effect
    }

    pub fn turn_off(&mut self, effect: Thing) {
        let Thing::Item(id) = effect else { return };
        self.edit(|e| {
            e.item(id)?.enabled = false;
            Ok(())
        });
    }

    /// A square of one colour in the middle of the comp.
    pub fn square(&mut self, side: f64, color: [f64; 4]) -> LayerId {
        let layer = self.solid(color);
        self.set(Thing::Layer(layer), "solid_size", Value::Pair([side; 2]));
        self.set(Thing::Layer(layer), "anchor", Value::Pair([side / 2.0; 2]));
        layer
    }

    pub fn shot(&self) -> Shot {
        Shot::new(self.comp, self.frame)
    }

    pub fn shown(&mut self, divide: u32) -> Pixels {
        self.shown_as(&Shot { divide, ..self.shot() })
    }

    pub fn shown_as(&mut self, shot: &Shot) -> Pixels {
        let picture = self.renderer.shown(self.store.project(), shot, &self.sources).unwrap();
        self.renderer.read(&picture).unwrap()
    }

    pub fn light(&mut self) -> Pixels {
        self.light_at(1)
    }

    pub fn light_at(&mut self, divide: u32) -> Pixels {
        self.light_as(&Shot { divide, ..self.shot() })
    }

    pub fn light_of(&mut self, frame: f64) -> Pixels {
        self.light_as(&Shot { frame, ..self.shot() })
    }

    pub fn light_as(&mut self, shot: &Shot) -> Pixels {
        let picture = self.renderer.light(self.store.project(), shot, &self.sources).unwrap();
        self.renderer.read(&picture.texture).unwrap()
    }

    pub fn shape(&mut self, holder: Thing, form: &str, values: &[(&str, Value)]) -> ItemId {
        let shape = self.edit(|e| e.add_item(holder, Family::Shape, "outline"));
        self.set(Thing::Item(shape), "form", Value::choice(form));
        for (param, value) in values {
            self.set(Thing::Item(shape), param, value.clone());
        }
        shape
    }

    /// A mask in the comp, and the Mask effect on the layer that uses it.
    pub fn mask_on(&mut self, layer: LayerId, follows: Option<LayerId>) -> (Thing, Thing) {
        let comp = self.comp;
        let mask = Thing::Mask(self.edit(|e| e.add_mask(comp, Name::Word("test".into()), follows)));
        let user = Thing::Item(self.effect(layer, "mask"));
        self.set(user, "mask", Value::Ref(Some(mask)));
        (mask, user)
    }

    /// A painting with one part to paint in, and the Paint effect on the layer that shows it: the part, and the effect.
    pub fn paint_on(&mut self, layer: LayerId, follows: Option<LayerId>) -> (Thing, Thing) {
        let comp = self.comp;
        let painting = Thing::Mask(self.edit(|e| e.add_painting(comp, Name::Word("test".into()), follows)));
        let part = Thing::Item(self.edit(|e| e.add_item(painting, Family::Shape, "strokes")));
        let user = self.effect_with(layer, "paint", &[("painting", Value::Ref(Some(painting)))]);
        (part, user)
    }

    /// A paint layer, and what is painted in on it.
    pub fn paint_layer(&mut self) -> (LayerId, Thing) {
        let layer = self.add(LayerKind::Paint);
        (layer, self.paint_on(layer, Some(layer)).0)
    }

    /// Something painted: one stroke through these points.
    pub fn stroke(&mut self, owner: Thing, stroke: BrushStroke) {
        let at = Address::new(owner, "drawing");
        self.edit(|e| app_paint::paint(e, &at, Frame(0), Frame(0), stroke, false));
    }
}

/// All the light there is, as if it was alpha.
pub fn sum(pixels: &Pixels) -> f32 {
    pixels.rgba.iter().skip(3).step_by(4).sum()
}

pub fn near(is: [f32; 4], wanted: [f32; 4]) {
    let far = is.iter().zip(wanted).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(far < 0.006, "{is:?} should be {wanted:?}");
}

pub const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];
pub const GREY: [f64; 4] = [0.5, 0.5, 0.5, 1.0];
