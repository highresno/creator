//! Pictures from nothing. On a layer they cover it, and the blend mode and the amount say how; in a graph nothing goes
//! in. And grain, which lies on the picture that is there.

use super::Effect;
use super::color::ramp;
use crate::passes::shader;
use crate::picture::Picture;

/// Three rows that say where the picture is made: the layer in the texture, the sizes, and centre and rotation.
fn spot(effect: &Effect<'_>, picture: &Picture) -> [[f64; 4]; 3] {
    let ([w, h], [across, down], [x, y]) = (picture.covers(), effect.size(), effect.pair("center"));
    let (sin, cos) = effect.number("rotation").to_radians().sin_cos();
    [effect.sides_in(picture), [w, h, across, down], [x, y, cos, sin]]
}

pub fn gradient(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let [area, sizes, turn] = spot(effect, picture);
    let ([.., w, h], [.., cos, sin]) = (sizes, turn);
    let kind = effect.place_of("ramp_type", &["linear", "radial", "angular"]);
    // 100 % = from edge to edge, whatever way it is turned.
    let whole = if kind == 0.0 { cos.abs() * w + sin.abs() * h } else { w.min(h) };
    let size = (whole * effect.share("ramp_size")).max(0.01);
    let is_soft = f64::from(u8::from(effect.choice("ramp_between") != "constant"));
    let ramp = ramp(effect);
    let rows = [area, sizes, turn, [kind, size, is_soft, 0.0]];
    let texture = effect.draw(shader!("effects/gradient"), &rows, &[&ramp], picture.texture.size());
    Some(Picture { texture, ..picture.clone() })
}

pub fn shape(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let [area, sizes, turn] = spot(effect, picture);
    let kind = effect.place_of("shape_type", &["rectangle", "ellipse", "polygon", "star"]);
    let [w, h] = effect.pair("shape_size");
    let form = [w, h, effect.number("shape_round"), effect.number("shape_feather")];
    let sides = effect.number("shape_sides").round().max(3.0);
    let rows = [area, sizes, turn, form, [kind, sides, effect.number("shape_depth"), 0.0], effect.color("shape_color")];
    Some(effect.changed(shader!("effects/shape"), &rows, picture))
}

pub fn checker(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let [area, sizes, turn] = spot(effect, picture);
    let [w, h] = effect.pair("check_size").map(|n| n.max(1.0));
    let check = [w, h, 1.0 / picture.detail, 0.0];
    let rows = [area, sizes, turn, check, effect.color("color_a"), effect.color("color_b")];
    Some(effect.changed(shader!("effects/checker"), &rows, picture))
}

pub fn voronoi(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let [area, sizes, turn] = spot(effect, picture);
    let cells = ["cell_scale", "cell_randomness", "cell_evolution", "cell_seed"].map(|param| effect.number(param));
    let output = effect.place_of("cell_output", &["distance", "color", "edges"]);
    let rows = [area, sizes, turn, cells, [output, 0.0, 0.0, 0.0]];
    Some(effect.changed(shader!("effects/voronoi"), &rows, picture))
}

pub fn grain(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let strength = effect.share("grain_strength");
    if strength <= 0.0 {
        return None;
    }
    // New on every frame, and the same each time that frame is drawn.
    let frame = if effect.switch("grain_animate") { effect.frame_now().floor() } else { 0.0 };
    let seed = frame * 7.0 + effect.number("grain_seed").round() * 7919.0;
    let ([w, h], [x, y], [ox, oy]) = (picture.covers(), effect.middle(), picture.origin);
    let rows = [
        [strength, effect.number("grain_size").max(0.5), seed, effect.flag("grain_color")],
        [w, h, effect.share("grain_midtones"), 0.0],
        [(x - ox) / w, (y - oy) / h, 0.0, 0.0],
    ];
    Some(effect.changed(shader!("effects/grain"), &rows, picture))
}
