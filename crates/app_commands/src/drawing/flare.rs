//! The light of a Lens Flare, which he drags in the picture, and its reflections, which he can pick one by one.

use super::{POINT_REACH, Pointer, one_way};
use crate::{App, ViewTool};
use app_geom::{Mat3, Point, tenths};
use app_lens::{Flare, Map, Pair, Plan, Plans};
use app_project::schema::{FLARE_LIGHT, Glass, LENS_FLARE, ParamSpec, REFLECTION, ReflectionKey, ReflectionValue};
use app_project::{Address, EditError, Family, Item, ItemId, Layer, LensFlare, Thing, Value};
use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

/// Counted from the ring, so it can be hit without covering it.
const LIGHT_REACH: f64 = POINT_REACH + 4.0;

/// One reflection in the lens it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickedReflection {
    pub effect: ItemId,
    glass: Glass,
    is_squeezed: bool,
    pair: Pair,
}

impl PickedReflection {
    fn key(&self, value: ReflectionValue) -> ReflectionKey {
        ReflectionKey { glass: self.glass, is_squeezed: self.is_squeezed, pair: self.pair, value }
    }
}

/// What was worked out last: it is asked for on every frame.
#[derive(Default)]
pub(crate) struct FlareSeen {
    plans: Plans,
    map: Option<(Flare, Rc<Map>)>,
}

/// What the viewer draws over a flare, in the comp.
#[derive(Debug, Clone, PartialEq)]
pub struct FlareView {
    /// `None` = it follows a layer.
    pub light: Option<Point>,
    pub reflections: Vec<SeenReflection>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeenReflection {
    /// Its edge, in short pieces.
    pub edge: Vec<[Point; 2]>,
    pub is_picked: bool,
    pub is_hidden: bool,
}

/// The effect that is picked, and what it is now.
struct Shown {
    effect: ItemId,
    follows: bool,
    on: LensFlare,
}

impl App {
    /// The layer whose picked effect shows what he can drag in the picture. Seen from somewhere else than the camera
    /// there is nothing: no light in the lens, and no frame of the film.
    pub(super) fn layer_with_handles(&self) -> Option<&Layer> {
        let layer = self.open_layer().and_then(|l| self.store.project().layer(l))?;
        let is_open = self.is_shown(layer) && !self.session.view.clean && self.session.typing.is_none();
        (is_open && self.session.view_tool == ViewTool::Select && self.free_view().is_none()).then_some(layer)
    }

    /// The Lens Flare whose light and reflections he can take hold of.
    fn shown_flare(&self) -> Option<Shown> {
        let (layer, now) = (self.layer_with_handles()?, self.now()?);
        let is_picked = |i: &&Item| i.kind.as_str() == LENS_FLARE && i.enabled && self.session.parts.contains(&i.id);
        let item = layer.items.of(Family::Effect).iter().find(is_picked)?;
        let eval = self.eval();
        let follows = matches!(eval.values(Thing::Item(item.id), now).get("flare_follow"), Some(Value::Ref(Some(_))));
        Some(Shown { effect: item.id, follows, on: eval.lens_flare(layer, item, now)? })
    }

    pub(super) fn lamp_press(&self, pointer: &Pointer) -> Option<LampDrag> {
        let shown = self.shown_flare().filter(|s| !s.follows)?;
        if !pointer.is_near(shown.on.to_comp.point(shown.on.spot), LIGHT_REACH) {
            return None;
        }
        let at = Address::new(Thing::Item(shown.effect), FLARE_LIGHT);
        LampDrag::new(at, &shown.on.to_comp, shown.on.spot, shown.on.middle)
    }

    /// Picks the reflection under the pointer. Once more in the same place = the one below it.
    pub(super) fn reflection_press(&mut self, pointer: &Pointer) -> bool {
        // Layers are added with Shift and Ctrl, and a shape in the mask of the flare lies on top of it.
        let is_on_mask = matches!(self.holder(), Some(Thing::Mask(_))) && self.shape_under(pointer).is_some();
        if pointer.held.shift || pointer.held.ctrl || is_on_mask {
            return false;
        }
        let Some(shown) = self.shown_flare() else { return false };
        let under = self.reflections_under(&shown, pointer);
        let now = self.picked_reflection().filter(|r| r.effect == shown.effect).map(|r| r.pair);
        let at = now.and_then(|now| under.iter().position(|pair| *pair == now)).map_or(0, |at| at + 1);
        let next = under.get(at).or(under.first());
        let setup = shown.on.flare.map(|f| f.setup);
        self.session.reflection = next.zip(setup).map(|(pair, setup)| PickedReflection {
            effect: shown.effect,
            glass: setup.glass,
            is_squeezed: setup.is_squeezed,
            pair: *pair,
        });
        self.session.reflection.is_some()
    }

    fn reflections_under(&self, shown: &Shown, pointer: &Pointer) -> Vec<Pair> {
        let (Some(flare), Some(to_layer)) = (&shown.on.flare, shown.on.to_comp.inverse()) else { return Vec::new() };
        let at = to_layer.point(pointer.at);
        let mut seen = self.flares.borrow_mut();
        let map = match &seen.map {
            Some((known, map)) if known == flare => map.clone(),
            _ => {
                let map = Rc::new(seen.plans.of(flare).map());
                seen.map = Some((flare.clone(), map.clone()));
                map
            }
        };
        if at.iter().all(|n| n.is_finite()) { map.under(shown.on.on_film(at)) } else { Vec::new() }
    }

    /// The reflection he has picked, as long as its effect is picked and has the same lens.
    pub fn picked_reflection(&self) -> Option<PickedReflection> {
        let picked = self.session.reflection.filter(|r| self.session.parts.contains(&r.effect))?;
        let item = self.store.project().item(picked.effect)?;
        let base = |key| item.params.get(key).map(|p| p.base.clone());
        let is_same = base("flare_glass") == Some(Value::choice(picked.glass.code()))
            && base("flare_anamorphic") == Some(Value::Bool(picked.is_squeezed));
        is_same.then_some(picked)
    }

    /// The values Properties has rows for: those of the reflection he has picked are there, and of no other.
    pub fn rows_in_properties(&self, owner: Thing) -> Vec<Cow<'static, ParamSpec>> {
        let mut rows = self.store.project().rows(owner);
        rows.retain(|s| !s.key.starts_with(REFLECTION));
        if let Some(picked) = self.picked_reflection().filter(|r| Thing::Item(r.effect) == owner) {
            let at = rows.iter().position(|s| s.key == "blend").unwrap_or(rows.len());
            let own = ReflectionValue::ALL.map(|value| Cow::Owned(picked.key(value).spec()));
            rows.splice(at..at, own);
        }
        rows
    }

    /// `pointer` = where it rests, when nothing is dragged.
    pub fn flare_view(&self, pointer: Option<&Pointer>) -> Option<FlareView> {
        let shown = self.shown_flare()?;
        let light = shown.on.to_comp.point(shown.on.spot);
        let light = Some(light).filter(|at| !shown.follows && at.iter().all(|n| n.is_finite()));
        // Pictures that run by have no time for it, and nobody can point at them.
        if self.session.playing {
            return Some(FlareView { light, reflections: Vec::new() });
        }
        let on_light = |p: &&Pointer| light.is_some_and(|at| p.is_near(at, LIGHT_REACH));
        let over = pointer.filter(|p| !on_light(p)).and_then(|p| self.reflections_under(&shown, p).first().copied());
        let picked = self.picked_reflection().filter(|r| r.effect == shown.effect).map(|r| r.pair);
        // Only worked out when an edge is to be drawn, and not on each step while the light is dragged.
        let flare = shown.on.flare.as_ref().filter(|_| over.is_some() || picked.is_some());
        let plan: Option<Arc<Plan>> = flare.map(|f| self.flares.borrow_mut().plans.of(f));
        let seen = |pair: Pair| {
            let (edge, is_hidden) = plan.as_ref()?.outline(pair)?;
            let on_comp = |at| shown.on.to_comp.point(shown.on.from_film(at));
            let edge = edge.into_iter().map(|ends| ends.map(on_comp)).collect();
            Some(SeenReflection { edge, is_picked: picked == Some(pair), is_hidden })
        };
        let reflections = over.filter(|o| picked != Some(*o)).into_iter().chain(picked).filter_map(seen).collect();
        Some(FlareView { light, reflections })
    }
}

/// Something that counts from the middle of the picture: the light of a flare, the centre of a vignette.
pub(super) struct LampDrag {
    at: Address,
    to_layer: Mat3,
    /// From the middle of the picture.
    start: Point,
}

impl LampDrag {
    /// `spot` and `middle` are in pixels of the layer.
    pub fn new(at: Address, to_comp: &Mat3, [x, y]: Point, [mx, my]: Point) -> Option<Self> {
        Some(Self { at, to_layer: to_comp.inverse()?, start: [x - mx, y - my] })
    }

    /// It may go as far outside the picture as he likes.
    pub fn moved(&self, app: &mut App, from: &Pointer, to: &Pointer) -> Result<(), EditError> {
        let ([x, y], [fx, fy]) = (self.to_layer.point(to.at), self.to_layer.point(from.at));
        let by = if to.held.shift { one_way([x - fx, y - fy]) } else { [x - fx, y - fy] };
        let new = [self.start[0] + by[0], self.start[1] + by[1]].map(tenths);
        if !new.iter().all(|n| n.is_finite()) {
            return Ok(());
        }
        app.drag_value(&self.at, |_| Value::Pair(new))
    }
}
