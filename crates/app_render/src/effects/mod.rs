//! How effects are drawn. What they are called and which values they have is in `app_project`'s schema; a new effect is
//! a line there, a file here and a line in `DRAWERS`.

mod blurs;
mod clean_matte;
mod color;
mod distort;
mod framing;
mod gaussian_blur;
mod generate;
mod grade;
mod key;
mod seen;
mod tools;

pub(crate) use distort::CORNERS;
pub(crate) use gaussian_blur::{LARGEST_SIGMA, SIGMAS};
pub(crate) use tools::{Outside, Sides, moved_sides};

use crate::blend;
use crate::passes::{Passes, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use app_geom::Mat3;
use app_project::schema::{self, PIN_TRACE};
use app_project::{Address, Eval, Item, LayerId, Moment, ParamKey, Thing, Value};
pub(crate) use clean_matte::Sight;
pub(crate) use grade::soften;

/// Gives the picture with the effect on it. `None` = as it is set now it does nothing.
/// Blend mode, amount and mask are not its business: they are the same for every effect and are done here.
type Draw = fn(&mut Effect<'_>, &Picture) -> Option<Picture>;

const DRAWERS: &[(&str, Draw)] = &[
    ("gaussian_blur", gaussian_blur::draw),
    ("directional_blur", blurs::directional),
    ("radial_blur", blurs::radial),
    ("lens_blur", blurs::lens),
    ("sharpen", blurs::sharpen),
    ("glow", blurs::glow),
    ("curves", color::curves),
    ("gradient_map", color::gradient_map),
    ("map_range", color::map_range),
    ("hue_saturation", color::hue_saturation),
    ("exposure", color::exposure),
    ("brightness_contrast", color::brightness_contrast),
    ("color_balance", color::color_balance),
    ("white_balance", color::white_balance),
    (app_project::schema::GRADE, grade::draw),
    ("invert", color::invert),
    ("posterize", color::posterize),
    ("chroma_key", key::chroma_key),
    ("luma_key", key::luma_key),
    ("spill_suppressor", key::spill_suppressor),
    ("shrink_grow_matte", key::shrink_grow_matte),
    ("displace", distort::displace),
    ("corner_pin", distort::corner_pin),
    ("lens_distortion", distort::lens_distortion),
    ("lens_straighten", distort::lens_straighten),
    ("mirror_tile", distort::mirror_tile),
    ("pixelate", distort::pixelate),
    ("crop", distort::crop),
    ("transform", distort::transform),
    (schema::CINE_BARS, framing::cine_bars),
    (schema::VIGNETTE, framing::vignette),
    ("gradient", generate::gradient),
    ("shape", generate::shape),
    ("checker", generate::checker),
    ("voronoi", generate::voronoi),
    ("grain", generate::grain),
];

/// What an effect has to work with.
pub(crate) struct Effect<'a> {
    pub passes: &'a mut Passes,
    from: From<'a>,
    moment: Moment,
    /// The layer without the room effects have added around it: left, top, right, bottom in its own pixels. Centres
    /// and sizes count from it, also when the picture was moved.
    pub area: [f64; 4],
    /// Where the picture ends for an effect that reads past its edge: the layer, or all of a picture that has left it.
    pub ends: [f64; 4],
    /// What somebody will look at after this effect, in the same pixels. `None` = not known.
    pub seen: Option<[f64; 4]>,
    /// From these pixels to those of the comp, and how large that is.
    pub to_comp: Mat3,
    pub comp: [f64; 2],
    /// It works on everything below an adjustment layer: the picture is the whole comp and can not grow.
    pub on_adjustment: bool,
    on_shape: bool,
    /// Nothing is to be cut away: see `Setting::whole`.
    is_whole: bool,
    /// Pictures that come in through its values instead of numbers.
    pub wired: &'a [(&'static str, Picture)],
    numbers: &'a [NumbersOn],
}

/// A picture on a value in `READ_BY_TEXEL`, and on which of its two numbers. `None` = both.
pub(crate) type NumbersOn = (&'static str, Option<u8>, Picture);

/// Where its values are.
#[derive(Clone, Copy)]
enum From<'a> {
    Layer(&'a Eval<'a>, &'a Item),
    /// A graph has worked them out already.
    Graph(&'a [(&'static str, Value)]),
}

/// An effect as a node in a graph.
pub(crate) struct Given<'a> {
    pub kind: &'a str,
    pub values: &'a [(&'static str, Value)],
    pub pictures: &'a [(&'static str, Picture)],
    pub numbers: &'a [NumbersOn],
}

impl<'a> Effect<'a> {
    fn new(passes: &'a mut Passes, from: From<'a>, picture: &Picture, setting: Setting) -> Self {
        let Setting { moment, area, seen, to_comp, comp, on_adjustment, on_shape, whole: is_whole } = setting;
        let ends = if picture.loose { picture.edges() } else { area };
        let (wired, numbers) = (&[], &[]);
        Self {
            passes,
            from,
            moment,
            area,
            ends,
            seen,
            to_comp,
            comp,
            on_adjustment,
            on_shape,
            is_whole,
            wired,
            numbers,
        }
    }
}

impl Effect<'_> {
    fn value(&self, param: &str) -> Option<Value> {
        match self.from {
            From::Layer(eval, item) => {
                eval.value(&Address { owner: Thing::Item(item.id), param: ParamKey::new(param) }, self.moment)
            }
            From::Graph(values) => values.iter().find(|(key, _)| *key == param).map(|(_, value)| value.clone()),
        }
    }

    /// From the corners of the layer to those of the surface it is laid on. A graph has added them already.
    fn to_surface(&self) -> Option<[[f64; 2]; 4]> {
        let From::Layer(eval, item) = self.from else { return None };
        let Some(Value::Ref(Some(Thing::Layer(trace)))) = self.value(PIN_TRACE) else { return None };
        let Some(Thing::Layer(layer)) = eval.project().holder(item.id) else { return None };
        surface_on(eval, (trace, layer), self.moment, self.area, self.on_adjustment)
    }

    /// 0 to 1. The few that have no amount are there or not.
    fn amount(&self) -> f64 {
        self.value("amount").and_then(|v| v.number()).map_or(1.0, |n| n / 100.0)
    }

    /// The pictures on the two numbers of a value in `READ_BY_TEXEL`. The value itself is then as far as they go from 0.
    pub fn numbers_on(&self, param: &str) -> [Option<Picture>; 2] {
        [0, 1].map(|n| {
            let on = |part: Option<u8>| part.is_none_or(|p| p == n);
            self.numbers.iter().find(|(key, part, _)| *key == param && on(*part)).map(|(.., p)| p.clone())
        })
    }

    /// A picture that is wired into a value. Only in a graph.
    pub fn picture(&self, param: &str) -> Option<Picture> {
        self.wired.iter().find(|(key, _)| *key == param).map(|(_, picture)| picture.clone())
    }

    /// The frame of the comp, for what is new on every frame.
    pub fn frame_now(&self) -> f64 {
        self.moment.frame
    }
}

/// How far the corners of a layer go to lie on the surface of a trace.
pub(crate) fn surface_on(
    eval: &Eval<'_>,
    (trace, layer): (LayerId, LayerId),
    moment: Moment,
    area: [f64; 4],
    on_adjustment: bool,
) -> Option<[[f64; 2]; 4]> {
    // What lies below an adjustment layer is as large as the comp.
    let to_comp = if on_adjustment { Mat3::IDENTITY } else { eval.layer_matrix(layer, moment) };
    eval.to_surface(trace, moment, area, &to_comp.inverse()?)
}

/// Around an effect: what it is on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Setting {
    pub moment: Moment,
    /// Left, top, right, bottom of the layer, in its own pixels.
    pub area: [f64; 4],
    /// What is looked at after the effect, in the same pixels. `None` = not known.
    pub seen: Option<[f64; 4]>,
    pub to_comp: Mat3,
    pub comp: [f64; 2],
    pub on_adjustment: bool,
    /// It only softens the shape of an adjustment layer.
    pub on_shape: bool,
    /// The layer is wanted as it is without anything cutting it.
    pub whole: bool,
}

/// The effect by itself. `None` = it changes nothing.
pub(crate) fn draw(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    picture: &Picture,
    setting: Setting,
) -> Option<Picture> {
    let draw = drawer(item.kind.as_str())?;
    laid_on(passes, eval, item, picture, setting, |effect| draw(effect, picture))
}

fn laid_on(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    picture: &Picture,
    setting: Setting,
    draw: impl FnOnce(&mut Effect<'_>) -> Option<Picture>,
) -> Option<Picture> {
    let mut effect = Effect::new(passes, From::Layer(eval, item), picture, setting);
    if effect.amount() <= 0.0 {
        return None;
    }
    // At rest it still lies on the picture with its blend mode, so nothing jumps when a value leaves its neutral place.
    let is_blended = blend::number(&effect.choice("blend")) != blend::NORMAL;
    draw(&mut effect).or_else(|| is_blended.then(|| picture.clone()))
}

/// How many frames earlier and later Clean Matte wants to see.
pub(crate) fn frames_around(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    picture: &Picture,
    setting: Setting,
) -> Vec<f64> {
    clean_matte::frames_around(&Effect::new(passes, From::Layer(eval, item), picture, setting))
}

/// How finely Clean Matte asks a model for the edge. `None` = it does not.
pub(crate) fn detail_asked(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    picture: &Picture,
    setting: Setting,
) -> Option<f64> {
    clean_matte::detail_asked(&Effect::new(passes, From::Layer(eval, item), picture, setting))
}

/// What the model gets then.
pub(crate) fn asked(passes: &mut Passes, eval: &Eval<'_>, item: &Item, sight: &Sight, setting: Setting) -> Picture {
    clean_matte::asked(&mut Effect::new(passes, From::Layer(eval, item), &sight.picture, setting), sight)
}

/// The one effect that also gets the layer as it is without anything cutting it, and at other moments.
pub(crate) fn clean_matte(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    (now, others): (&Sight, &[Sight]),
    setting: Setting,
) -> Option<Picture> {
    laid_on(passes, eval, item, &now.picture, setting, |effect| clean_matte::draw(effect, now, others))
}

/// A picture that the camera is not focused on. The blur goes past its edge.
pub(crate) fn out_of_focus(passes: &mut Passes, picture: &Picture, radius: f64, setting: Setting) -> Picture {
    let mut effect = Effect::new(passes, From::Graph(&[]), picture, setting);
    let blur = gaussian_blur::Blur::even(radius, Outside::Empty);
    if !blur.is_seen(picture) {
        return picture.clone();
    }
    let start = effect.grown(picture, blur.reach());
    blur.draw(&mut effect, &start)
}

/// The picture with room for what is painted beside it, as far as somebody will look at it.
pub(crate) fn with_room(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    (picture, wanted): (&Picture, Sides),
    setting: Setting,
) -> Picture {
    let mut effect = Effect::new(passes, From::Layer(eval, item), picture, setting);
    let sides = effect.worth_drawing(picture, wanted);
    effect.framed(picture, sides)
}

/// What the effect before this one has to show, when `setting.seen` is looked at after this one.
pub(crate) fn needed(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    picture: &Picture,
    setting: Setting,
) -> Option<[f64; 4]> {
    let effect = Effect::new(passes, From::Layer(eval, item), picture, setting);
    if effect.amount() <= 0.0 { setting.seen } else { effect.needed(item.kind.as_str(), setting.seen?) }
}

fn drawer(kind: &str) -> Option<Draw> {
    let found = DRAWERS.iter().find(|(name, _)| *name == kind).map(|(_, draw)| *draw);
    if found.is_none() {
        log::error!("effect {kind} can not be drawn");
    }
    found
}

/// The effect as a node. How it is laid on is the graph's business, which has the same for all nodes.
pub(crate) fn draw_given(
    passes: &mut Passes,
    given: &Given<'_>,
    picture: &Picture,
    setting: Setting,
) -> Option<Picture> {
    let mut effect = Effect::new(passes, From::Graph(given.values), picture, setting);
    effect.wired = given.pictures;
    effect.numbers = given.numbers;
    drawer(given.kind)?(&mut effect, picture)
}

/// Effects that take a second picture, and the way in for it.
pub(crate) const MORE_PICTURES: &[(&str, &str)] = &[("displace", "displace_map")];

/// Values that an effect reads from a wired picture by itself, for each texel. The others are drawn at a few levels and
/// mixed, which shows as several pictures on top of each other when the value moves something.
pub(crate) const READ_BY_TEXEL: &[(&str, &str)] = &[("displace", "displace_strength")];

/// Whether the same values give another picture on the next frame.
pub(crate) fn changes_with_time(kind: &str) -> bool {
    kind == "grain"
}

/// Whether it is another picture when the layer has another place in the comp.
pub(crate) fn follows_comp(kind: &str) -> bool {
    kind == schema::CINE_BARS
}

/// The effect laid on what was there: its blend mode, how much of it, and only inside its mask, which lies over `after`.
pub(crate) fn mixed(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    (before, after, mask): (&Picture, Picture, Option<&Texture>),
    setting: Setting,
) -> Picture {
    let mut effect = Effect::new(passes, From::Layer(eval, item), before, setting);
    let amount = effect.amount();
    let mode = blend::number(&effect.choice("blend"));
    let is_over = crate::paintings::is_paint(item);
    if !is_over && amount >= 1.0 && mode == blend::NORMAL && mask.is_none() {
        return after;
    }
    let before = effect.moved(before, &after);
    let rows = [[amount, mode as f64, f64::from(u8::from(mask.is_some())), f64::from(u8::from(is_over))]];
    let mut pictures: Vec<&Texture> = vec![&before.texture, &after.texture];
    pictures.extend(mask);
    let texture = effect.draw(shader!("mix_effect"), &rows, &pictures, after.texture.size());
    Picture { texture, ..after }
}

#[cfg(test)]
mod tests {
    use super::DRAWERS;
    use app_project::{Family, schema};

    #[test]
    fn every_effect_he_can_add_is_drawn() {
        // `crate::stack` cuts with a mask by itself. A graph is drawn by `crate::graph`, and `crate::denoise` needs more of
        // the film than one picture. What is painted is laid on by `crate::paintings`. Clean Matte gets two pictures, and
        // `crate::flare` needs to know what else is in the comp.
        let all = schema::items(Family::Effect).iter().map(|i| i.key);
        let mut described: Vec<_> = all
            .filter(|kind| !["mask", "paint", schema::GRAPH_EFFECT, schema::DENOISE].contains(kind))
            .filter(|kind| ![schema::CLEAN_MATTE, schema::LENS_FLARE].contains(kind))
            .collect();
        let mut drawn: Vec<_> = DRAWERS.iter().map(|(kind, _)| *kind).collect();
        described.sort_unstable();
        drawn.sort_unstable();
        assert_eq!(drawn, described);
    }
}
