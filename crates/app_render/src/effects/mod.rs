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
/// Blend mode and amount are not its business: they are the same for every effect and are done here.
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
        if let Some(Value::Choice(code)) = self.value(param) { code.to_string() } else { String::new() }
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
        Picture { texture, origin, detail: picture.detail }
    }
}

/// The effects of a layer, in order, on its picture.
pub(crate) fn draw_all(
    passes: &mut Passes,
    eval: &Eval<'_>,
    items: &[Item],
    moment: Moment,
    start: Picture,
    (area, on_adjustment): ([f64; 4], bool),
) -> Picture {
    let mut picture = start;
    for item in items.iter().filter(|i| i.enabled) {
        let Some((_, draw)) = DRAWERS.iter().find(|(kind, _)| *kind == item.kind.as_str()) else {
            log::error!("effect {} can not be drawn", item.kind.as_str());
            continue;
        };
        let mut effect = Effect { passes, eval, item, moment, area, on_adjustment };
        let amount = effect.number("amount") / 100.0;
        if amount <= 0.0 {
            continue;
        }
        let Some(after) = draw(&mut effect, &picture) else { continue };
        let mode = blend::number(&effect.choice("blend"));
        picture = if amount >= 1.0 && mode == blend::NORMAL {
            after
        } else {
            mixed(&mut effect, &picture, after, amount, mode)
        };
    }
    picture
}

fn mixed(effect: &mut Effect<'_>, before: &Picture, after: Picture, amount: f64, mode: usize) -> Picture {
    let room = [0, 1].map(|i| before.origin.get(i).unwrap_or(&0.0) - after.origin.get(i).unwrap_or(&0.0));
    let before = effect.grown(before, room);
    let (size, rows) = (after.texture.size(), [[amount, mode as f64, 0.0, 0.0]]);
    let texture = effect.draw(shader!("mix_effect"), &rows, &[&before.texture, &after.texture], size);
    Picture { texture, ..after }
}

#[cfg(test)]
mod tests {
    use super::DRAWERS;
    use app_project::{Family, schema};

    #[test]
    fn every_effect_he_can_add_is_drawn() {
        let mut described: Vec<_> = schema::items(Family::Effect).iter().map(|i| i.key).collect();
        let mut drawn: Vec<_> = DRAWERS.iter().map(|(kind, _)| *kind).collect();
        described.sort_unstable();
        drawn.sort_unstable();
        assert_eq!(drawn, described);
    }
}
