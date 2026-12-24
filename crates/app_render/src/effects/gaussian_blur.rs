//! Exact up to a sigma of 6 texels. Above that the picture is halved until the rest is small, and what the halving
//! blurred already is taken off, so the look is the same and a radius that is animated does not jump.

use super::Effect;
use super::tools::Outside;
use crate::passes::shader;
use crate::picture::Picture;

pub const LARGEST_SIGMA: f64 = 6.0;
/// The radius he sets is three sigma: where the blur has all but faded.
pub const SIGMAS: f64 = 3.0;
/// How far the shader reaches, in sigma.
const REACH: f64 = 3.5;
/// Below this nothing can be seen.
const SMALLEST_SIGMA: f64 = 0.15;

pub fn draw(effect: &mut Effect<'_>, picture: &Picture) -> Option<Picture> {
    let blur = Blur { outside: effect.blur_edges(picture), ..effect.gaussian() };
    if !blur.is_seen(picture) {
        return None;
    }
    let start = if blur.outside == Outside::Empty { effect.grown(picture, blur.reach()) } else { picture.clone() };
    let blurred = blur.draw(effect, &start);
    if effect.switch("blur_alpha") {
        return Some(blurred);
    }
    Some(effect.changed_with(shader!("effects/keep_alpha"), &[], &start, &[&blurred.texture]))
}

impl Effect<'_> {
    /// As his values say, with nothing outside.
    pub(super) fn gaussian(&self) -> Blur {
        let dimensions = self.choice("dimensions");
        Blur {
            radius: self.number("radius"),
            along: [dimensions != "vertical", dimensions != "horizontal"],
            outside: Outside::Empty,
            on_display: !self.switch("linear_light"),
        }
    }
}

/// The one good blur, for every effect that needs one.
pub struct Blur {
    /// In pixels of the layer.
    pub radius: f64,
    /// Across, down.
    pub along: [bool; 2],
    pub outside: Outside,
    /// Blurs display values instead of light.
    pub on_display: bool,
}

impl Blur {
    pub fn even(radius: f64, outside: Outside) -> Self {
        Self { radius, along: [true; 2], outside, on_display: false }
    }

    fn sigma(&self, picture: &Picture) -> f64 {
        self.radius * picture.detail / SIGMAS
    }

    pub fn is_seen(&self, picture: &Picture) -> bool {
        self.sigma(picture) >= SMALLEST_SIGMA
    }

    /// How far it goes past the picture, in pixels of the layer.
    pub fn reach(&self) -> [f64; 2] {
        self.along.map(|on| if on { self.radius * REACH / SIGMAS } else { 0.0 })
    }

    /// In the same place and size. Give it room first when it may go past the edge.
    pub fn draw(&self, effect: &mut Effect<'_>, picture: &Picture) -> Picture {
        let sigma = self.sigma(picture);
        if !self.is_seen(picture) {
            return picture.clone();
        }
        let times = self.along.map(|on| if on { halvings(sigma) } else { 0 });
        let mut now = effect.halved(&picture.texture, times);
        let size = now.size();
        let [area, how] = effect.edge_rows(picture, &now, self.outside);
        let on_display = f64::from(u8::from(self.on_display));
        let ([w, h], [across, down]) = (size.map(f64::from), times);
        let ways = [([1.0 / w, 0.0], across), ([0.0, 1.0 / h], down)];
        for (([x, y], times), _) in ways.into_iter().zip(self.along).filter(|(_, on)| *on) {
            let rows = [[x, y, left_over(sigma, times), on_display], area, how];
            now = effect.draw(shader!("effects/blur"), &rows, &[&now], size);
        }
        Picture { texture: effect.full_size(now, picture, self.outside), ..picture.clone() }
    }
}

fn halvings(sigma: f64) -> u32 {
    (sigma / LARGEST_SIGMA).log2().ceil().max(0.0) as u32
}

/// The sigma still to do, in texels of the halved picture. Halving n times and scaling up again blurs too.
fn left_over(sigma: f64, times: u32) -> f64 {
    let four = 4f64.powi(times as i32);
    let done = if times == 0 { 0.0 } else { 0.25 * (four - 1.0) / 3.0 + four / 6.0 };
    (sigma * sigma - done).max(0.04).sqrt() / 2f64.powi(times as i32)
}
