//! Lens Flare: the reflections of a lamp in a real lens, its star, and the light that is spread by glass and dust.
//! Where everything goes is worked out by `app_lens`; here it is drawn.

mod front;
mod rays;

pub(crate) use rays::{RayPasses, Rays};

use crate::compose::Stage;
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use app_lens::{Flare, Plan, Reflection, TURN, scattered};
use app_project::{Item, Layer, LensFlare, Moment, Thing};
use std::sync::Arc;

/// Texels between the edge of the lamp and its middle, at least, where it is looked for in the film and behind layers.
const LEAST_TO_SEE: f64 = 3.0;

impl Stage<'_> {
    /// The picture with the flare on it. `None` = there is to be none of it.
    pub(crate) fn lens_flare(
        &mut self,
        layer: &Layer,
        item: &Item,
        moment: Moment,
        picture: &Picture,
    ) -> Option<Picture> {
        if self.eval.number(Thing::Item(item.id), "amount", moment) <= 0.0 {
            return None;
        }
        // Without a lamp the picture is still laid on with its blend mode.
        let Some(on) = self.eval.lens_flare(layer, item, moment) else { return Some(picture.clone()) };
        let Some(flare) = &on.flare else { return Some(picture.clone()) };
        let plan = self.passes.rays.plans.of(flare);
        let seen = self.lamp_seen(layer, item, moment, (&on, flare), picture);
        let [sharp, soft, softest] = self.reflections(&on, flare, &plan, picture);
        let rows = light_rows(&on, flare, &plan, picture);
        let light = self.passes.room(picture.texture.size());
        let from = [&*sharp, &soft, &softest, &seen];
        self.passes.draw(shader!("flare/light"), &rows, &from, Onto::Nothing, &light);
        let texture = self.passes.room(picture.texture.size());
        self.passes.draw(shader!("flare/add"), &[], &[&picture.texture, &light], Onto::Nothing, &texture);
        Some(Picture { texture, ..picture.clone() })
    }

    /// How much of the lamp is not hidden, as one texel.
    fn lamp_seen(
        &mut self,
        layer: &Layer,
        item: &Item,
        moment: Moment,
        (on, flare): (&LensFlare, &Flare),
        picture: &Picture,
    ) -> Arc<Texture> {
        let values = self.eval.values(Thing::Item(item.id), moment);
        let grows = on.to_comp.grows_at(on.spot);
        // As fine as the comp is drawn.
        let detail = picture.detail / grows.max(1e-6);
        let radius = flare.lamp.radius * on.scale;
        let front = if values.is_on("flare_behind") {
            let radius = (radius * grows).max(LEAST_TO_SEE / detail);
            self.before_lamp((on.place, layer.id), moment, (on.to_comp.point(on.spot), radius), detail)
        } else {
            None
        };
        let nothing = self.passes.room([1, 1]);
        self.passes.clear(&nothing);
        let radius = radius.max(LEAST_TO_SEE / picture.detail);
        let ([x, y], [left, top], [w, h]) = (on.spot, picture.origin, picture.covers());
        let by_film = f64::from(u8::from(values.is_on("flare_by_film")));
        let rows = [
            [(x - left) / w, (y - top) / h, radius / w, radius / h],
            [by_film, values.share("flare_film_level").max(0.01), 0.0, 0.0],
        ];
        let seen = self.passes.room([1, 1]);
        let from = [front.as_deref().unwrap_or(&nothing), &*picture.texture];
        self.passes.draw(shader!("flare/seen"), &rows, &from, Onto::Nothing, &seen);
        seen
    }

    /// The reflections in three sizes: the more the lamp blurs one, the fewer texels it needs.
    fn reflections(&mut self, on: &LensFlare, flare: &Flare, plan: &Plan, picture: &Picture) -> [Arc<Texture>; 3] {
        let millimetre = on.scale * picture.detail;
        let [w, h] = picture.texture.size().map(f64::from);
        // From -1 to 1, with up as up.
        let [x, y] = [0, 1].map(|n| (on.middle[n] - picture.origin[n]) * picture.detail);
        let place = [x / w * 2.0 - 1.0, 1.0 - y / h * 2.0, millimetre * 2.0 / w, millimetre * 2.0 / h];
        let lamp = flare.lamp.radius * millimetre;
        [(1, 1.4), (2, lamp * 0.6), (4, lamp * 1.1)].map(|(smaller, blur)| {
            let texels = |r: &Reflection| r.seen(plan.lens.squeeze).map(|n| n * millimetre);
            let large = |r: &Reflection| texels(r).into_iter().fold(0.0, f64::max);
            let is_here = |r: &&Reflection| {
                let lamp = r.lamp * millimetre;
                let fits = if lamp > 14.0 && large(r) > 30.0 { 4 } else { if lamp > 4.0 { 2 } else { 1 } };
                !r.is_hidden && fits == smaller
            };
            let (coarse, fine): (Vec<_>, Vec<_>) =
                plan.reflections.iter().filter(is_here).partition(|r| r.is_faint() || large(r) < 60.0);
            let size = picture.texture.size().map(|n| n.div_ceil(smaller));
            let target = self.passes.room(size);
            self.passes.draw_rays(Rays::new(flare, plan, on.dust, place, [&fine, &coarse]), &target);
            if fine.is_empty() && coarse.is_empty() {
                return target;
            }
            let blur = blur.max(1.6);
            [[blur / w, 0.0], [0.0, blur / h]].into_iter().fold(target, |from, [x, y]| {
                let to = self.passes.room(size);
                self.passes.draw(shader!("flare/soften"), &[[x, y, 0.0, 0.0]], &[&from], Onto::Nothing, &to);
                to
            })
        })
    }
}

fn light_rows(on: &LensFlare, flare: &Flare, plan: &Plan, picture: &Picture) -> Vec<[f64; 4]> {
    let ([left, top], [w, h]) = (on.on_film(picture.origin), picture.covers().map(|n| n / on.scale));
    let ([x, y], [r, g, b]) = (flare.lamp.at, flare.lamp.light);
    let mut rows = vec![
        [left, top, w, -h],
        [x, y, flare.lamp.radius, plan.lens.squeeze],
        [r, g, b, on.haze],
        [on.star, on.dust, plan.lens.focal / (2.0 * plan.stop), f64::from(plan.blades)],
        [plan.round, TURN, plan.opening(), 0.0],
    ];
    // No two blades are quite alike. The same ones each time.
    let uneven = |n: usize| scattered(n + 40);
    rows.extend((0..24).step_by(4).map(|n| [n, n + 1, n + 2, n + 3].map(uneven)));
    rows
}
