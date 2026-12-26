//! What goes around a picture: cinema bars and a vignette.

use super::Effect;
use super::tools::{moved_sides, wider};
use crate::compose::matrix_rows;
use crate::passes::shader;
use crate::picture::Picture;
use app_project::{CineBars, Vignette};

/// They lie where the frame of the comp is, wherever the layer is, also beside it.
pub fn cine_bars(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let (own, amount) = (effect.number("bars_ratio"), effect.share("bars_amount"));
    let bars = CineBars::new(effect.comp, &effect.choice("bars_format"), own, amount)?;
    // A hair more, for the smooth edge.
    let [w, h] = effect.comp;
    let comp = wider([0.0, 0.0, w, h], [2.0; 2]);
    // Seen from behind or from the side there is no telling how far they go.
    let all = effect.to_comp.inverse().and_then(|from_comp| moved_sides(&from_comp, comp));
    let start = match all.or(effect.seen).filter(|sides| sides.iter().all(|n| n.is_finite())) {
        Some(all) => {
            let sides = effect.worth_drawing(picture, all);
            let start = effect.framed(picture, sides);
            if start.edges() == picture.edges() { start } else { effect.loosened(&start) }
        }
        None => picture.clone(),
    };
    let [a, b, c] = matrix_rows(&effect.to_comp);
    let ([x, y], [across, down]) = (start.origin, start.covers());
    let rows = [a, b, c, [x, y, across, down], bars.free(), comp, effect.color("bars_color")];
    Some(effect.changed(shader!("effects/cine_bars"), &rows, &start))
}

pub fn vignette(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let amount = effect.share("vignette");
    if amount == 0.0 {
        return None;
    }
    let [midpoint, roundness, feather] =
        ["vignette_midpoint", "vignette_roundness", "vignette_feather"].map(|param| effect.share(param));
    let Vignette { half: [w, h], power, edge: [from, to], .. } =
        Vignette::new(effect.size(), midpoint, roundness, feather);
    let ([mx, my], [x, y], [ox, oy]) = (effect.middle(), effect.pair("center"), picture.origin);
    let [across, down] = picture.covers();
    let rows = [
        [mx + x - ox, my + y - oy, across, down],
        [w, h, power, amount],
        [from, to, 0.0, 0.0],
        effect.color("vignette_color"),
    ];
    Some(effect.changed(shader!("effects/vignette"), &rows, picture))
}
