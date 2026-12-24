//! Effects that move the pixels of a picture.

use super::Effect;
use super::tools::{Outside, Sides, moved_sides, within};
use crate::passes::shader;
use crate::picture::Picture;
use app_geom::Mat3;

pub fn displace(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let strength @ [x, y] = effect.pair("displace_strength");
    if strength == [0.0; 2] {
        return None;
    }
    let outside = effect.edges();
    let reach = if outside == Outside::Empty { strength.map(f64::abs) } else { [0.0; 2] };
    let start = effect.grown(picture, reach);
    let [area, how] = effect.edge_rows(&start, &start.texture, outside);
    let [w, h] = start.covers();
    let noise = [effect.number("displace_size").max(1.0), effect.number("displace_evolution")];
    let map = effect.picture("displace_map").map(|map| effect.moved(&map, &start));
    let [size, evolution] = noise;
    let has_map = f64::from(u8::from(map.is_some()));
    let rows = [[x / w, y / h, size, evolution], area, how, [w, h, has_map, 0.0]];
    let more: Vec<_> = map.iter().map(|m| &*m.texture).collect();
    Some(effect.changed_with(shader!("effects/displace"), &rows, &start, &more))
}

/// Each corner is moved on its own and the picture follows in perspective.
pub fn corner_pin(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let corners = ["pin_top_left", "pin_top_right", "pin_bottom_right", "pin_bottom_left"];
    let moves = corners.map(|param| effect.pair(param));
    if moves == [[0.0; 2]; 4] {
        return None;
    }
    let ([w, h], [left, top, ..]) = (effect.size(), effect.area);
    let [a, b, c, d] = moves.map(|[x, y]| [x / w, y / h]);
    let to = unit_to([a, [1.0 + b[0], b[1]], [1.0 + c[0], 1.0 + c[1]], [d[0], 1.0 + d[1]]]);
    let Some(from) = to.inverse() else { return Some(empty(effect, picture)) };
    // Where the picture ends, counted in the layer: past the layer when an effect before this one gave it room.
    let ends = within(picture.edges(), [left, top], [w, h]);
    let in_layer = |[l, t, r, b]: Sides| [left + l * w, top + t * h, left + r * w, top + b * h];
    // A corner behind the eye reaches endlessly far.
    let far = moved_sides(&to, ends).unwrap_or([-1e6, -1e6, 1e6, 1e6]);
    let sides = effect.worth_drawing(picture, in_layer(far));
    let start = effect.framed(picture, sides);
    // The matrix is only known up to a factor. In front = above 0, also for a picture that is turned over.
    let [_, _, [.., front]] = from.0;
    let sign = if front < 0.0 { -1.0 } else { 1.0 };
    let [r0, r1, r2] = from.0.map(|[x, y, z]| [x * sign, y * sign, z * sign, 0.0]);
    let rows = [r0, r1, r2, effect.sides_in(&start), ends];
    Some(effect.changed(shader!("effects/corner_pin"), &rows, &start))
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
    Picture { texture, ..picture.clone() }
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
    let rows = [[bend * 0.8, dispersion, taken_back, diagonal], area, how, [w, h, 0.0, 0.0]];
    Some(effect.changed(shader!("effects/lens_distortion"), &rows, picture))
}

pub fn mirror_tile(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let ([x, y], offset) = (effect.pair("tiles"), effect.pair("tile_offset"));
    if [x, y] == [1.0; 2] && offset == [0.0; 2] {
        return None;
    }
    // Many tiles are small: from a smaller picture, so nothing is skipped.
    let times = [x, y].map(|n| (n / 4.0).log2().floor().max(0.0) as u32);
    let small = effect.halved(&picture.texture, times);
    let [area, how] = effect.edge_rows(picture, &small, Outside::Extend);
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

/// A transform of its own, before the layer's. The anchor and the position count from the middle of the layer.
pub fn transform(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let opacity = effect.share("opacity");
    let [anchor, position, scale] = ["anchor", "position", "scale"].map(|param| effect.pair(param));
    let ([mx, my], [ax, ay], [px, py]) = (effect.middle(), anchor, position);
    let scale @ [sx, sy] = scale.map(|n| n / 100.0);
    let to = Mat3::moved([mx + ax + px, my + ay + py])
        .after(&Mat3::rotated(effect.number("rotation")))
        .after(&Mat3::scaled(scale))
        .after(&Mat3::moved([-mx - ax, -my - ay]));
    if to == Mat3::IDENTITY && opacity >= 1.0 {
        return None;
    }
    let Some(from) = to.inverse().filter(|_| opacity > 0.0) else { return Some(empty(effect, picture)) };
    let sides = moved_sides(&to, picture.edges()).unwrap_or(picture.edges());
    let frame = effect.frame(picture, effect.worth_drawing(picture, sides));
    // Smaller than half: from a smaller picture, so nothing is skipped.
    let times = [sx, sy].map(|n| (1.0 / n.abs().max(1e-4)).log2().floor().max(0.0) as u32);
    let small = effect.halved(&picture.texture, times);
    let [[a, b, c], [d, e, f], _] = from.0;
    let ([x, y], [w, h], [ox, oy], [ow, oh]) = (frame.origin, frame.covers(), picture.origin, picture.covers());
    let rows = [
        [a, b, c, 0.0],
        [d, e, f, 0.0],
        [x, y, w, h],
        [ox, oy, ow, oh],
        [sx.abs() * frame.detail, sy.abs() * frame.detail, opacity, 0.0],
    ];
    let texture = effect.draw(shader!("effects/transform"), &rows, &[&small], frame.size);
    Some(Picture { texture, origin: frame.origin, detail: frame.detail, loose: true })
}
