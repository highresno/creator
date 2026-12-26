//! The form of a vignette. The engine that draws it and the viewer where he drags it both ask here.

use app_geom::Point;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vignette {
    /// Half across and half down where the distance is 1.
    pub half: [f64; 2],
    /// 2 = an ellipse. The higher, the more it is like the picture's own rectangle.
    pub power: f64,
    /// The distances where it begins and where it is all there.
    pub edge: [f64; 2],
    /// Halfway between them when it is soft: the line he drags.
    middle: f64,
}

/// The distance of the line at a midpoint of 0, and how much nearer it comes until 1.
const FAR: f64 = 1.4;
const NEARER: f64 = 1.2;

impl Vignette {
    /// `size` = of the picture. The others as shares, the roundness from -1 to 1.
    pub fn new(size: [f64; 2], midpoint: f64, roundness: f64, feather: f64) -> Self {
        let [w, h] = size.map(|n| (n / 2.0).max(1e-3));
        let round = roundness.max(0.0);
        let half = [w, h].map(|n| n + (w.hypot(h) - n) * round);
        let middle = FAR - midpoint * NEARER;
        let soft = feather / 2.0;
        // Never quite sharp, so the edge is smooth.
        let edge = [middle - soft * middle, middle + soft * (FAR - middle) + 0.02];
        Self { half, power: 2.0 + (-roundness).max(0.0) * 6.0, edge, middle }
    }

    /// How far out a point is, counted from the centre.
    pub fn distance(&self, [x, y]: Point) -> f64 {
        let [w, h] = self.half;
        ((x.abs() / w).powf(self.power) + (y.abs() / h).powf(self.power)).powf(1.0 / self.power)
    }

    /// The line he drags, counted from the centre.
    pub fn line(&self) -> impl Iterator<Item = Point> + use<> {
        const STEPS: u8 = 128;
        let ([w, h], bend, far) = (self.half.map(|n| n * self.middle), 2.0 / self.power, STEPS);
        (0..far).map(move |n| {
            let (sin, cos) = (f64::from(n) / f64::from(far) * std::f64::consts::TAU).sin_cos();
            [w * cos.signum() * cos.abs().powf(bend), h * sin.signum() * sin.abs().powf(bend)]
        })
    }

    /// How much the midpoint changes when the line is pulled from one point to another.
    pub fn midpoint_by(&self, from: Point, to: Point) -> f64 {
        (self.distance(from) - self.distance(to)) / NEARER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_as_far_out_as_the_midpoint_says_and_follows_the_pointer() {
        for roundness in [-1.0, 0.0, 0.7] {
            let form = Vignette::new([1920.0, 1080.0], 0.5, roundness, 0.5);
            assert!(form.line().all(|at| (form.distance(at) - 0.8).abs() < 1e-9), "{roundness}");
            let by = form.midpoint_by([400.0, 0.0], [300.0, 0.0]);
            let new = Vignette::new([1920.0, 1080.0], 0.5 + by, roundness, 0.5);
            let across = |v: &Vignette| v.line().next().unwrap()[0];
            assert!((across(&form) - across(&new) - 100.0).abs() < 1e-6, "{roundness}");
        }
    }
}
