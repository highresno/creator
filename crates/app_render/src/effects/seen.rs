//! What an effect has to be given, so that all that is seen after it is right. With it, a picture is only as large as
//! somebody will look at, and nothing that comes back into view later is lost.

use super::Effect;
use super::blurs::glow_blurs;
use super::distort::{pin_matrix, transform_matrix};
use super::tools::{Sides, moved_sides, together, wider};
use app_geom::Mat3;
use std::f64::consts::{FRAC_PI_4, SQRT_2};

impl Effect<'_> {
    /// `seen` = what is looked at after this effect, in pixels of the layer. `None` = it can not be known.
    pub(super) fn needed(&self, kind: &str, seen: Sides) -> Option<Sides> {
        let radius = self.number("radius");
        let from = match kind {
            "gaussian_blur" => wider(seen, self.gaussian().reach()),
            "sharpen" => wider(seen, [radius * 1.5; 2]),
            "glow" => {
                let [largest, ..] = glow_blurs(self);
                wider(seen, largest.reach())
            }
            "directional_blur" => wider(seen, [self.number("length") / 2.0; 2]),
            "lens_blur" => wider(seen, [radius + 2.0; 2]),
            "pixelate" => wider(seen, [self.number("pixel_size"); 2]),
            "displace" => wider(seen, self.pair("displace_strength").map(f64::abs)),
            "shrink_grow_matte" => {
                let far = self.number("matte_size").abs() * SQRT_2 + self.number("matte_feather") * 1.5;
                wider(seen, [far; 2])
            }
            app_project::schema::CLEAN_MATTE => {
                let far = self.number("matte_clean") * 2.0 + self.number("matte_hair") * 2.0;
                wider(seen, [far + self.number("matte_size").abs() * SQRT_2 + self.number("matte_feather") * 1.5; 2])
            }
            app_project::schema::GRADE => super::grade::needed(self, seen),
            "radial_blur" => {
                let ([x, y], [mx, my]) = (self.pair("center"), self.middle());
                around([mx + x, my + y], seen, (self.share("strength") * FRAC_PI_4).exp())
            }
            "lens_distortion" => {
                let ([w, h], middle) = (self.size(), self.middle());
                let bend = (self.share("lens_bend") * 0.8 + self.share("lens_dispersion") * 0.2).max(0.0);
                let far = farthest(middle, seen) / (w.hypot(h) / 2.0).max(1e-6);
                around(middle, seen, 1.0 + bend * far * far)
            }
            "lens_straighten" => {
                let ([w, h], middle) = (self.size(), self.middle());
                let far = (farthest(middle, seen) / (w.hypot(h) / 2.0).max(1e-6)).powi(2);
                let [bend, edge] = ["straight_bend", "straight_edge"].map(|param| self.share(param).max(0.0));
                around(middle, seen, 1.0 + bend * far + edge * far * far)
            }
            "transform" => back(&transform_matrix(self), seen)?,
            "corner_pin" => back(&pin_matrix(self), seen)?,
            "mirror_tile" => self.area,
            // Anything may be in a graph.
            app_project::schema::GRAPH_EFFECT => return None,
            // The others change each texel by itself, or make a picture from nothing.
            _ => seen,
        };
        // What was there is mixed in again by the amount and the mask.
        Some(together(from, seen)).filter(|sides| sides.iter().all(|n| n.is_finite()))
    }
}

/// Scaled to nothing = nothing of it is needed.
fn back(matrix: &Mat3, seen: Sides) -> Option<Sides> {
    let Some(inverse) = matrix.inverse() else { return Some(seen) };
    // A hair more, for the smooth edge.
    moved_sides(&inverse, wider(seen, [2.0; 2]))
}

fn farthest([x, y]: [f64; 2], [left, top, right, bottom]: Sides) -> f64 {
    (x - left).abs().max((right - x).abs()).hypot((y - top).abs().max((bottom - y).abs()))
}

/// Everything as far from the middle as the farthest corner, and so many times more.
fn around(middle @ [x, y]: [f64; 2], seen: Sides, times: f64) -> Sides {
    let far = farthest(middle, seen) * times;
    [x - far, y - far, x + far, y + far]
}
