//! Effects that move the pixels of a picture.

use super::Effect;
use super::tools::{Outside, moved_sides};
use crate::compose::matrix_rows;
use crate::passes::shader;
use crate::picture::Picture;
use app_geom::Mat3;

pub fn displace(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let strength @ [x, y] = effect.pair("displace_strength");
    let outside = effect.edges();
    if strength == [0.0; 2] {
        // Loose already, so an effect after it does not change its edge when it starts to move.
        return (outside == Outside::Empty).then(|| effect.loosened(picture));
    }
    let reach = if outside == Outside::Empty { strength.map(f64::abs) } else { [0.0; 2] };
    let start = effect.grown(picture, reach);
    let [area, how] = effect.edge_rows(&start, &start.texture, outside);
    let [w, h] = start.covers();
    let noise = [effect.number("displace_size").max(1.0), effect.number("displace_evolution")];
    let map = effect.picture("displace_map").map(|map| effect.moved(&map, &start));
    let [size, evolution] = noise;
    let has_map = f64::from(u8::from(map.is_some()));
    let numbers = effect.numbers_on("displace_strength");
    let [[place_x, inside_x], [place_y, inside_y]] = numbers
        .each_ref()
        .map(|n| n.as_ref().map_or([[0.0; 4]; 2], |n| n.as_numbers((start.origin, start.covers()), effect.area)));
    let [on_x, on_y] = numbers.each_ref().map(|n| f64::from(u8::from(n.is_some())));
    let rows = [
        [x / w, y / h, size, evolution],
        area,
        how,
        [w, h, has_map, 0.0],
        effect.middle_in(&start),
        [on_x, on_y, x.abs(), y.abs()],
        place_x,
        inside_x,
        place_y,
        inside_y,
    ];
    // Each has its own place in the shader. One that is not there is not read.
    let [for_x, for_y] = numbers.each_ref().map(|n| n.as_ref().unwrap_or(&start));
    let more = [map.as_ref().unwrap_or(&start), for_x, for_y].map(|p| &*p.texture);
    let made = effect.changed_with(shader!("effects/displace"), &rows, &start, &more);
    Some(Picture { loose: made.loose || outside == Outside::Empty, ..made })
}

pub(crate) const CORNERS: [&str; 4] = ["pin_top_left", "pin_top_right", "pin_bottom_right", "pin_bottom_left"];

/// How far each corner goes: to the surface of a track, and as far from there as he has said.
fn pins(effect: &Effect<'_>) -> [[f64; 2]; 4] {
    let mut pins = CORNERS.map(|param| effect.pair(param));
    for (pin, [x, y]) in pins.iter_mut().zip(effect.to_surface().into_iter().flatten()) {
        *pin = [pin[0] + x, pin[1] + y];
    }
    pins
}

/// Where Corner Pin takes a point of the layer.
pub fn pin_matrix(effect: &Effect<'_>) -> Mat3 {
    let ([w, h], [left, top, ..]) = (effect.size().map(|n| n.max(1e-6)), effect.area);
    let [a, b, c, d] = pins(effect).map(|[x, y]| [x / w, y / h]);
    let to = unit_to([a, [1.0 + b[0], b[1]], [1.0 + c[0], 1.0 + c[1]], [d[0], 1.0 + d[1]]]);
    let from_unit = Mat3::moved([left, top]).after(&Mat3::scaled([w, h]));
    from_unit.after(&to).after(&Mat3::scaled([1.0 / w, 1.0 / h])).after(&Mat3::moved([-left, -top]))
}

/// Each corner is moved on its own and the picture follows in perspective.
pub fn corner_pin(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    if pins(effect) == [[0.0; 2]; 4] {
        return Some(effect.loosened(picture));
    }
    let to = pin_matrix(effect);
    let Some(from) = to.inverse() else { return Some(empty(effect, picture)) };
    // A corner behind the eye reaches endlessly far.
    let far = moved_sides(&to, picture.edges()).unwrap_or([-1e6, -1e6, 1e6, 1e6]);
    let frame = effect.frame(picture, effect.new_place(picture, far));
    let [r0, r1, r2] = matrix_rows(&from);
    let ([x, y], [w, h], [ox, oy], [ow, oh]) = (frame.origin, frame.covers(), picture.origin, picture.covers());
    let rows = [r0, r1, r2, [x, y, w, h], [ox, oy, ow, oh]];
    let texture = effect.draw(shader!("effects/corner_pin"), &rows, &[&picture.texture], frame.size);
    Some(Picture { texture, origin: frame.origin, detail: frame.detail, loose: true })
}

/// Takes the corners of the square 0..1 to these four: top left, top right, bottom right, bottom left.
fn unit_to([[ax, ay], [bx, by], [cx, cy], [dx, dy]]: [[f64; 2]; 4]) -> Mat3 {
    let ([x, y], [x1, y1], [x2, y2]) = ([ax - bx + cx - dx, ay - by + cy - dy], [bx - cx, by - cy], [dx - cx, dy - cy]);
    let size = x1 * y2 - x2 * y1;
    let size = if size.abs() < 1e-9 { 1e-9 } else { size };
    let (g, h) = ((x * y2 - x2 * y) / size, (x1 * y - x * y1) / size);
    Mat3([[bx - ax + g * bx, dx - ax + h * dx, ax], [by - ay + g * by, dy - ay + h * dy, ay], [g, h, 1.0]])
}

fn empty(effect: &mut Effect<'_>, picture: &Picture) -> Picture {
    let texture = effect.passes.room(picture.texture.size());
    effect.passes.clear(&texture);
    Picture { texture, loose: true, ..picture.clone() }
}

pub fn lens_distortion(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let (bend, dispersion) = (effect.share("lens_bend"), effect.share("lens_dispersion"));
    if bend == 0.0 && dispersion == 0.0 {
        return None;
    }
    let [area, how] = effect.edge_rows(picture, &picture.texture, effect.edges());
    let half = effect.size().map(|n| n / 2.0);
    let ([x, y], [w, h]) = (half, picture.covers());
    let diagonal = x.hypot(y);
    // Fill frame: the nearest edge stays where it is.
    let taken_back = if effect.switch("lens_fill") { (x.min(y) / diagonal).powi(2) } else { 0.0 };
    let rows = [[bend * 0.8, dispersion, taken_back, diagonal], area, how, [w, h, 0.0, 0.0], effect.middle_in(picture)];
    Some(effect.changed(shader!("effects/lens_distortion"), &rows, picture))
}

/// Takes the bend of the lens out of a film. The middle stays, and what is there is as large as before.
pub fn lens_straighten(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let (bend, edge) = (effect.share("straight_bend"), effect.share("straight_edge"));
    if bend == 0.0 && edge == 0.0 {
        return None;
    }
    let [area, how] = effect.edge_rows(picture, &picture.texture, effect.edges());
    let ([x, y], [w, h]) = (effect.size().map(|n| n / 2.0), picture.covers());
    let rows = [[bend, edge, x.hypot(y), 0.0], area, how, [w, h, 0.0, 0.0], effect.middle_in(picture)];
    Some(effect.changed(shader!("effects/lens_straighten"), &rows, picture))
}

pub fn mirror_tile(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let ([x, y], offset) = (effect.pair("tiles"), effect.pair("tile_offset"));
    if [x, y] == [1.0; 2] && offset == [0.0; 2] {
        return None;
    }
    // Many tiles are small: from a smaller picture, so nothing is skipped.
    let times = [x, y].map(|n| (n / 4.0).log2().floor().max(0.0) as u32);
    let small = effect.halved(&picture.texture, times);
    let [_, how] = effect.edge_rows(picture, &small, Outside::Extend);
    let area = effect.sides_in(picture);
    let ([w, h], [ox, oy]) = (picture.texture.size().map(f64::from), offset.map(|n| n / 100.0));
    let rows = [[x, y, ox, oy], area, how, [1.0 / w, 1.0 / h, effect.flag("tile_mirror"), 0.0]];
    let texture = effect.draw(shader!("effects/mirror_tile"), &rows, &[&small], picture.texture.size());
    Some(Picture { texture, ..picture.clone() })
}

pub fn pixelate(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let size = effect.number("pixel_size");
    let texels = size * picture.detail;
    if texels <= 1.0 {
        return None;
    }
    let times = (texels / 8.0).log2().floor().max(0.0) as u32;
    let small = effect.halved(&picture.texture, [times; 2]);
    let ([x, y], [ox, oy], [w, h]) = (effect.middle(), picture.origin, picture.covers());
    let rows = [[(x - ox) / w, (y - oy) / h, size / w, size / h]];
    let texture = effect.draw(shader!("effects/pixelate"), &rows, &[&small], picture.texture.size());
    Some(Picture { texture, ..picture.clone() })
}

/// From the edges of the layer. A side at 0 cuts nothing, unless all of them are soft.
pub fn crop(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let cuts = ["crop_left", "crop_top", "crop_right", "crop_bottom"].map(|param| effect.number(param));
    let feather = effect.number("crop_feather");
    if cuts == [0.0; 4] && feather == 0.0 {
        return None;
    }
    let far = |cut: f64| if cut > 0.0 || feather > 0.0 { cut } else { -1e6 };
    let ([l, t, r, b], [ox, oy]) = (effect.area, picture.origin);
    let [cl, ct, cr, cb] = cuts.map(far);
    let kept = [l + cl - ox, t + ct - oy, r - cr - ox, b - cb - oy];
    let [w, h] = picture.covers();
    Some(effect.changed(shader!("effects/crop"), &[kept, [w, h, feather, picture.detail]], picture))
}

/// Where Transform takes a point of the layer. The anchor and the position count from the middle of the layer.
pub fn transform_matrix(effect: &Effect<'_>) -> Mat3 {
    let [anchor, position, scale] = ["anchor", "position", "scale"].map(|param| effect.pair(param));
    let ([mx, my], [ax, ay], [px, py]) = (effect.middle(), anchor, position);
    Mat3::moved([mx + ax + px, my + ay + py])
        .after(&Mat3::rotated(effect.number("rotation")))
        .after(&Mat3::scaled(scale.map(|n| n / 100.0)))
        .after(&Mat3::moved([-mx - ax, -my - ay]))
}

/// A transform of its own, before the layer's.
pub fn transform(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let opacity = effect.share("opacity");
    let to = transform_matrix(effect);
    if to == Mat3::IDENTITY && opacity >= 1.0 {
        return Some(effect.loosened(picture));
    }
    let Some(from) = to.inverse().filter(|_| opacity > 0.0) else { return Some(empty(effect, picture)) };
    let sides = moved_sides(&to, picture.edges()).unwrap_or(picture.edges());
    let frame = effect.frame(picture, effect.new_place(picture, sides));
    // Smaller than half: from a smaller picture, so nothing is skipped.
    let [sx, sy] = effect.pair("scale").map(|n| n.abs() / 100.0);
    let times = [sx, sy].map(|n| (1.0 / n.max(1e-4)).log2().floor().max(0.0) as u32);
    let small = effect.halved(&picture.texture, times);
    let [r0, r1, _] = matrix_rows(&from);
    let ([x, y], [w, h], [ox, oy], [ow, oh]) = (frame.origin, frame.covers(), picture.origin, picture.covers());
    let soft = [sx * frame.detail, sy * frame.detail, opacity, 0.0];
    let rows = [r0, r1, [x, y, w, h], [ox, oy, ow, oh], soft];
    let texture = effect.draw(shader!("effects/transform"), &rows, &[&small], frame.size);
    Some(Picture { texture, origin: frame.origin, detail: frame.detail, loose: true })
}
