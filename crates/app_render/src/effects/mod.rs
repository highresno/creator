//! How effects are drawn. What they are called and which values they have is in `app_project`'s schema; a new effect is
//! a line there, a file here and a line in `DRAWERS`.

mod blurs;
mod color;
mod distort;
mod gaussian_blur;
mod generate;
mod key;
mod tools;

use crate::blend;
use crate::passes::{Passes, shader};
use crate::picture::Picture;
use crate::pool::Texture;
use app_project::{Address, Eval, Item, Moment, ParamKey, Thing, Value};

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
    ("invert", color::invert),
    ("posterize", color::posterize),
    ("chroma_key", key::chroma_key),
    ("luma_key", key::luma_key),
    ("spill_suppressor", key::spill_suppressor),
    ("shrink_grow_matte", key::shrink_grow_matte),
    ("displace", distort::displace),
    ("corner_pin", distort::corner_pin),
    ("lens_distortion", distort::lens_distortion),
    ("mirror_tile", distort::mirror_tile),
    ("pixelate", distort::pixelate),
    ("crop", distort::crop),
    ("transform", distort::transform),
    ("gradient", generate::gradient),
    ("shape", generate::shape),
    ("checker", generate::checker),
    ("voronoi", generate::voronoi),
    ("grain", generate::grain),
];

/// What an effect has to work with.
pub(crate) struct Effect<'a> {
    pub passes: &'a mut Passes,
    eval: &'a Eval<'a>,
    item: &'a Item,
    moment: Moment,
    /// The layer without the room effects have added around it: left, top, right, bottom in its own pixels. A picture
    /// that was moved has no layer around it, only itself.
    pub area: [f64; 4],
    /// What can be seen of the layer's plane, in the same pixels. `None` = not known.
    pub seen: Option<[f64; 4]>,
    /// It works on everything below an adjustment layer: the picture is the whole comp and can not grow.
    pub on_adjustment: bool,
    on_shape: bool,
    /// Pictures that come in through its values instead of numbers.
    pub wired: &'a [(&'static str, Picture)],
}

impl<'a> Effect<'a> {
    fn new(passes: &'a mut Passes, eval: &'a Eval<'a>, item: &'a Item, picture: &Picture, setting: Setting) -> Self {
        let Setting { moment, area, on_adjustment, on_shape } = setting;
        let area = if picture.loose { picture.edges() } else { area };
        Self { passes, eval, item, moment, area, seen: None, on_adjustment, on_shape, wired: &[] }
    }
}

impl Effect<'_> {
    fn value(&self, param: &str) -> Option<Value> {
        self.eval.value(&Address { owner: Thing::Item(self.item.id), param: ParamKey::new(param) }, self.moment)
    }

    /// 0 to 1. The few that have no amount are there or not.
    fn amount(&self) -> f64 {
        self.value("amount").and_then(|v| v.number()).map_or(1.0, |n| n / 100.0)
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

/// Around an effect: what it is on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Setting {
    pub moment: Moment,
    /// Left, top, right, bottom of the layer, in its own pixels.
    pub area: [f64; 4],
    pub on_adjustment: bool,
    /// It only softens the shape of an adjustment layer.
    pub on_shape: bool,
}

/// The effect by itself. `None` = it changes nothing.
pub(crate) fn draw(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    picture: &Picture,
    setting: Setting,
) -> Option<Picture> {
    let Some((_, draw)) = DRAWERS.iter().find(|(kind, _)| *kind == item.kind.as_str()) else {
        log::error!("effect {} can not be drawn", item.kind.as_str());
        return None;
    };
    let mut effect = Effect::new(passes, eval, item, picture, setting);
    if effect.amount() <= 0.0 { None } else { draw(&mut effect, picture) }
}

/// The effect laid on what was there: its blend mode, how much of it, and only inside its mask, which lies over `after`.
pub(crate) fn mixed(
    passes: &mut Passes,
    eval: &Eval<'_>,
    item: &Item,
    (before, after, mask): (&Picture, Picture, Option<&Texture>),
    setting: Setting,
) -> Picture {
    let mut effect = Effect::new(passes, eval, item, before, setting);
    let amount = effect.amount();
    let mode = blend::number(&effect.choice("blend"));
    if amount >= 1.0 && mode == blend::NORMAL && mask.is_none() {
        return after;
    }
    let before = effect.moved(before, &after);
    let rows = [[amount, mode as f64, f64::from(u8::from(mask.is_some())), 0.0]];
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
        // `crate::stack` cuts with a mask by itself. A graph gets a drawer of its own, with the Nodes panel.
        let all = schema::items(Family::Effect).iter().map(|i| i.key);
        let mut described: Vec<_> = all.filter(|kind| !["mask", schema::GRAPH_EFFECT].contains(kind)).collect();
        let mut drawn: Vec<_> = DRAWERS.iter().map(|(kind, _)| *kind).collect();
        described.sort_unstable();
        drawn.sort_unstable();
        assert_eq!(drawn, described);
    }
}
