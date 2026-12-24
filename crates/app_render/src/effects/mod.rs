//! How effects are drawn. What they are called and which values they have is in `app_project`'s schema; a new effect is
//! a line there, a file here and a line in `DRAWERS`.

mod gaussian_blur;

use crate::blend;
use crate::passes::{Onto, Passes, Shader, shader};
use crate::picture::Picture;
use crate::pool::Texture;
use app_project::{Address, Eval, Item, Moment, ParamKey, Thing, Value};
use std::sync::Arc;

/// Gives the picture with the effect on it. `None` = as it is set now it does nothing.
/// Blend mode, amount and mask are not its business: they are the same for every effect and are done here.
type Draw = fn(&mut Effect<'_>, &Picture) -> Option<Picture>;

const DRAWERS: &[(&str, Draw)] = &[("gaussian_blur", gaussian_blur::draw)];

/// What an effect has to work with.
pub(crate) struct Effect<'a> {
    pub passes: &'a mut Passes,
    eval: &'a Eval<'a>,
    item: &'a Item,
    moment: Moment,
    /// The layer without the room effects have added around it: left, top, right, bottom in its own pixels.
    pub area: [f64; 4],
    /// It works on everything below an adjustment layer: the picture is the whole comp and can not grow.
    pub on_adjustment: bool,
    on_shape: bool,
}

impl<'a> Effect<'a> {
    fn new(passes: &'a mut Passes, eval: &'a Eval<'a>, item: &'a Item, picture: &Picture, setting: Setting) -> Self {
        let Setting { moment, area, on_adjustment, on_shape } = setting;
        let area = if picture.loose { picture.edges() } else { area };
        Self { passes, eval, item, moment, area, on_adjustment, on_shape }
    }
}

impl Effect<'_> {
    fn value(&self, param: &str) -> Option<Value> {
        self.eval.value(&Address { owner: Thing::Item(self.item.id), param: ParamKey::new(param) }, self.moment)
    }

    pub fn number(&self, param: &str) -> f64 {
        self.value(param).and_then(|v| v.number()).unwrap_or(0.0)
    }

    pub fn switch(&self, param: &str) -> bool {
        matches!(self.value(param), Some(Value::Bool(true)))
    }

    /// The code name of what is chosen.
    pub fn choice(&self, param: &str) -> String {
        if self.on_shape && param == "edges" {
            return "extend".to_owned(); // a layer that covers the comp stays whole at the comp's edge
        }
        if let Some(Value::Choice(code)) = self.value(param) { code.to_string() } else { String::new() }
    }

    /// `picture` as it lies under `onto`: with room around it, or a part of it.
    fn moved(&mut self, picture: &Picture, onto: &Picture) -> Picture {
        let ([left, top, right, bottom], [x, y], [w, h]) = (picture.edges(), onto.origin, onto.covers());
        let place = [(left - x) / w, (top - y) / h, (right - left) / w, (bottom - top) / h];
        let texture = self.draw(shader!("place"), &[place], &[&picture.texture], onto.texture.size());
        Picture { texture, ..onto.clone() }
    }

    /// Draws into a new picture of this size.
    pub fn draw(&mut self, shader: Shader, rows: &[[f64; 4]], from: &[&Texture], size: [u32; 2]) -> Arc<Texture> {
        let target = self.passes.room(size);
        self.passes.draw(shader, rows, from, Onto::Nothing, &target);
        target
    }

    /// The same picture with this much empty room around it, in pixels of the layer.
    pub fn grown(&mut self, picture: &Picture, by: [f64; 2]) -> Picture {
        let more = by.map(|n| (n.max(0.0) * picture.detail).ceil() as u32);
        if more == [0, 0] {
            return picture.clone();
        }
        let old = picture.texture.size();
        let size = [old[0] + 2 * more[0], old[1] + 2 * more[1]];
        let part = |texels: u32, whole: u32| f64::from(texels) / f64::from(whole);
        let place = [part(more[0], size[0]), part(more[1], size[1]), part(old[0], size[0]), part(old[1], size[1])];
        let texture = self.draw(shader!("place"), &[place], &[&picture.texture], size);
        let moved = more.map(|n| f64::from(n) / picture.detail);
        let origin = [picture.origin[0] - moved[0], picture.origin[1] - moved[1]];
        Picture { texture, origin, ..picture.clone() }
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
    if effect.number("amount") <= 0.0 { None } else { draw(&mut effect, picture) }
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
    let amount = effect.number("amount") / 100.0;
    let mode = blend::number(&effect.choice("blend"));
    if amount >= 1.0 && mode == blend::NORMAL && mask.is_none() {
        return after;
    }
    let [left, top, ..] = before.edges();
    let room = [left - after.origin[0], top - after.origin[1]];
    let before = if after.texture.size() == before.texture.size() && room == [0.0, 0.0] {
        before.clone()
    } else {
        effect.moved(before, &after)
    };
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
