//! A lens flare as its values say it is now. The engine that draws it and the viewer that finds one of its reflections
//! both ask here.

use crate::schema::{Glass, LENS_FLARE, ParamSpec, REFLECTION, ReflectionKey, ReflectionValue};
use crate::{Address, Comp, Eval, Item, Layer, LayerId, LayerKind, Moment, Project, Prop, Thing, Value, Values};
use app_color::{Curve, to_linear};
use app_geom::space::{Spot, minus};
use app_geom::{Mat3, Point};
use app_lens::{Change, Coating, FILM, Flare, Lamp, Pair, Setup};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The light of a lamp at 100 %, against white. A low sun in a photo gives reflections that are just seen.
const LIGHT: f64 = 1800.0;
/// Of the lamp at 100 %, in millimetres on the film: the sun is about as large.
const RADIUS: f64 = 0.16;
/// So far from white a colour is, and it takes the place of the reflection's own.
const COLORED: f64 = 0.25;

/// The effect at a moment, on the picture of its layer.
#[derive(Debug, Clone, PartialEq)]
pub struct LensFlare {
    /// `None` = the lamp is behind the camera, or gives no light.
    pub flare: Option<Flare>,
    /// How much of these there is, 1 = as much as in a real lens.
    pub star: f64,
    pub haze: f64,
    pub dust: f64,
    /// Where the lamp is, in pixels of the layer.
    pub spot: Point,
    /// The middle of the picture, in pixels of the layer.
    pub middle: Point,
    /// How many pixels a millimetre is.
    pub scale: f64,
    /// From pixels of the layer to pixels of the comp.
    pub to_comp: Mat3,
    /// Its place in the comp, for what lies in front of it.
    pub place: LampPlace,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampPlace {
    /// It is among the others where this layer is.
    pub layer: LayerId,
    /// In space. `None` = it is flat, or endlessly far away.
    pub spot: Option<Spot>,
}

impl LensFlare {
    /// From pixels of the layer to the film in the camera.
    pub fn on_film(&self, [x, y]: Point) -> Point {
        [(x - self.middle[0]) / self.scale, (self.middle[1] - y) / self.scale]
    }

    pub fn from_film(&self, [x, y]: Point) -> Point {
        [self.middle[0] + x * self.scale, self.middle[1] - y * self.scale]
    }
}

/// What he sees, as light.
fn light_of([r, g, b, _]: [f64; 4]) -> [f64; 3] {
    [r, g, b].map(|n| to_linear(Curve::Srgb, n.max(0.0)))
}

impl Eval<'_> {
    /// What the effects of a layer count from: left, top, right, bottom of its picture, and from there to the comp. Of an
    /// adjustment layer that is the comp itself.
    pub fn effect_area(&self, layer: &Layer, moment: Moment) -> Option<([f64; 4], Mat3)> {
        let area = match layer.kind {
            LayerKind::Adjustment => {
                let [w, h] = self.project().comp_of(Thing::Layer(layer.id))?.size.map(f64::from);
                return Some(([0.0, 0.0, w, h], Mat3::IDENTITY));
            }
            LayerKind::Solid => {
                let [w, h] = self.pair(Thing::Layer(layer.id), "solid_size", moment);
                [0.0, 0.0, w, h]
            }
            _ => self.layer_box(layer.id, moment.frame)?,
        };
        Some((area, self.layer_matrix(layer.id, moment)))
    }

    /// `None` = the layer has no size to have a middle in.
    pub fn lens_flare(&self, layer: &Layer, item: &Item, moment: Moment) -> Option<LensFlare> {
        let comp = self.project().comp_of(Thing::Layer(layer.id))?;
        let values = self.values(Thing::Item(item.id), moment);
        let ([left, top, right, bottom], to_comp) = self.effect_area(layer, moment)?;
        let [w, h] = [right - left, bottom - top];
        let middle = [left + w / 2.0, top + h / 2.0];
        let scale = w.max(h) / FILM;
        if scale <= 0.0 || !scale.is_finite() {
            return None;
        }
        let (place, spot) = match values.get("flare_follow") {
            Some(Value::Ref(Some(Thing::Layer(to)))) if comp.layer(to).is_some() => {
                let (spot, seen) = self.lamp_on(comp, to, values.is_on("flare_far"), moment);
                let on_layer = seen.zip(to_comp.inverse()).map(|(at, from_comp)| from_comp.point(at));
                (LampPlace { layer: to, spot }, on_layer.filter(|at| at.iter().all(|n| n.is_finite())))
            }
            _ => {
                let [x, y] = values.pair("flare_light");
                let [x, y] = [middle[0] + x, middle[1] + y];
                let spot = layer.is_in_space().then(|| self.space(layer.id, moment).point([x, y, 0.0]));
                (LampPlace { layer: layer.id, spot }, Some([x, y]))
            }
        };
        let mut out = LensFlare {
            flare: None,
            star: values.share("flare_star").max(0.0),
            haze: values.share("flare_haze").max(0.0),
            dust: values.share("flare_dust"),
            spot: spot.unwrap_or(middle),
            middle,
            scale,
            to_comp,
            place,
        };
        let seconds = moment.frame / comp.fps.per_second();
        let strength =
            LIGHT * values.share("flare_strength").max(0.0) * flicker(values.share("flare_flicker"), seconds);
        let light = light_of(values.color("flare_color")).map(|n| n * strength);
        if spot.is_some() && light.iter().any(|n| *n > 0.0) {
            let at = out.on_film(out.spot);
            let radius = RADIUS * values.share("flare_size").max(0.01);
            let setup = setup(&values);
            let changes = self.changes(item, &setup, &values);
            out.flare = Some(Flare { setup, lamp: Lamp { at, radius, light }, changes });
        }
        Some(out)
    }

    /// Where a layer the lamp is on stands in space, and where that is seen in the comp.
    fn lamp_on(&self, comp: &Comp, to: LayerId, is_far: bool, moment: Moment) -> (Option<Spot>, Option<Point>) {
        let spot = self.anchor_spot(to, moment);
        if !comp.layer(to).is_some_and(|l| l.is_in_space()) {
            let [x, y, _] = spot;
            return (None, Some([x, y]));
        }
        let view = self.view(comp, moment);
        if !is_far {
            return (Some(spot), view.project(spot));
        }
        // The camera never comes nearer to it: it is where the layer was seen from the first frame, and only turns away.
        let first = self.view(comp, Moment { frame: 0.0, ..moment });
        let way = minus(spot, first.at);
        let far: Spot = std::array::from_fn(|n| view.at[n] + way[n]);
        (None, view.project(far))
    }

    /// What he has done to single reflections of the lens that is in use.
    fn changes(&self, item: &Item, setup: &Setup, values: &Values<'_>) -> BTreeMap<Pair, Change> {
        let mut out = BTreeMap::new();
        for (key, _) in item.params.iter().filter(|(key, _)| key.as_str().starts_with(REFLECTION)) {
            let Some(part) = ReflectionKey::read(key.as_str()) else { continue };
            if (part.glass, part.is_squeezed) != (setup.glass, setup.is_squeezed) {
                continue;
            }
            let change: &mut Change = out.entry(part.pair).or_insert(Change::NONE);
            match part.value {
                ReflectionValue::Strength => change.strength *= values.share(key.as_str()).max(0.0),
                ReflectionValue::Hidden => change.is_hidden = values.is_on(key.as_str()),
                ReflectionValue::Color => {
                    let color = values.color(key.as_str());
                    let [r, g, b, _] = color;
                    let (low, high) = (r.min(g).min(b), r.max(g).max(b));
                    // White is its own colours. The nearer to white, the more of them is left.
                    change.colored = ((high - low) / high.max(1e-6) / COLORED).clamp(0.0, 1.0);
                    // What is dark in it takes light away, also when it has no colour.
                    let light = light_of(color);
                    let most = light.iter().copied().fold(0.0, f64::max);
                    change.strength *= most;
                    change.color = light.map(|n| n / most.max(1e-9));
                }
            }
        }
        out.retain(|_, change| *change != Change::NONE);
        out
    }
}

fn setup(values: &Values<'_>) -> Setup {
    Setup {
        glass: Glass::from_code(&values.choice("flare_glass")).unwrap_or_default(),
        is_squeezed: values.is_on("flare_anamorphic"),
        stop: values.number("flare_stop"),
        blades: values.number("flare_blades").round().clamp(3.0, 16.0) as u32,
        round: values.share("flare_roundness").clamp(0.0, 1.0),
        coating: Coating {
            amount: values.share("flare_coating").clamp(0.0, 1.0),
            wave: values.number("flare_coating_color") / 1000.0,
        },
        reflections: values.share("flare_reflections").max(0.0),
    }
}

/// How much of the light is there now. The same each time the same moment is drawn.
fn flicker(much: f64, t: f64) -> f64 {
    1.0 - much * (0.35 + 0.3 * (t * 23.0).sin() + 0.2 * (t * 41.0 + 1.0).sin() + 0.15 * (t * 11.3).sin())
}

/// The values of the reflections of a lens flare that he has changed, in the lens that is in use.
pub(crate) fn changed_reflections(item: &Item) -> Vec<ParamSpec> {
    if item.kind.as_str() != LENS_FLARE {
        return Vec::new();
    }
    let base = |key: &str| item.params.get(key).map(|p| &p.base);
    let is_squeezed = matches!(base("flare_anamorphic"), Some(Value::Bool(true)));
    let glass = |k: &ReflectionKey| matches!(base("flare_glass"), Some(Value::Choice(c)) if **c == *k.glass.code());
    let keys = item.params.iter().filter_map(|(key, _)| ReflectionKey::read(key.as_str()));
    let mut keys: Vec<_> = keys.filter(|k| k.is_squeezed == is_squeezed && glass(k)).collect();
    keys.sort_by_key(|k| (k.pair, k.value));
    keys.iter().map(ReflectionKey::spec).collect()
}

impl Project {
    /// As `prop`, also for a value that is made the first time he changes it: a reflection he has not touched.
    pub fn prop_or_new(&self, address: &Address) -> Option<Cow<'_, Prop>> {
        let new = || self.default_of(address).filter(|_| address.param.as_str().starts_with(REFLECTION));
        self.prop(address).map(Cow::Borrowed).or_else(|| new().map(|value| Cow::Owned(Prop::fixed(value))))
    }
}
