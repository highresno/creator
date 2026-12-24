//! Gradients and curves: the colour or the number at a place, for the engine and for the fields that draw them, and
//! what lies between two keyframes.

use super::{Curves, Gradient, Stop, part, part2};

/// How a gradient goes from one stop to the next. The code names are the choices of `ramp_between`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Between {
    #[default]
    Linear,
    Smooth,
    Constant,
}

impl Between {
    pub fn of(code: &str) -> Self {
        match code {
            "smooth" => Self::Smooth,
            "constant" => Self::Constant,
            _ => Self::Linear,
        }
    }
}

impl Gradient {
    pub fn black_to_white() -> Self {
        let stop = |at, [r, g, b]: [f64; 3]| Stop { at, color: [r, g, b, 1.0] };
        Self { stops: vec![stop(0.0, [0.0; 3]), stop(1.0, [1.0; 3])] }
    }

    pub fn is_finite(&self) -> bool {
        !self.stops.is_empty() && self.stops.iter().all(|s| s.at.is_finite() && s.color.iter().all(|c| c.is_finite()))
    }

    /// The colour at a place, 0..1. Outside the stops it is the colour of the nearest.
    pub fn color_at(&self, at: f64, between: Between) -> [f64; 4] {
        let next = self.stops.partition_point(|s| s.at <= at);
        let before = next.checked_sub(1).and_then(|i| self.stops.get(i));
        match (before, self.stops.get(next)) {
            (Some(a), Some(b)) => {
                let far = (at - a.at) / (b.at - a.at).max(1e-9);
                let far = match between {
                    Between::Linear => far,
                    Between::Smooth => far * far * (3.0 - 2.0 * far),
                    Between::Constant => 0.0,
                };
                mix_color(a.color, b.color, far)
            }
            (Some(one), None) | (None, Some(one)) => one.color,
            (None, None) => [0.0; 4],
        }
    }

    /// With as many stops in both, stop goes to stop. Else the two are laid over each other.
    pub(crate) fn mix(&self, other: &Self, amount: f64) -> Self {
        if self.stops.len() == other.stops.len() {
            let stop = |(a, b): (&Stop, &Stop)| Stop {
                at: part(a.at, b.at, amount),
                color: mix_color(a.color, b.color, amount),
            };
            return Self { stops: self.stops.iter().zip(&other.stops).map(stop).collect() };
        }
        let color = |gradient: &Self, at| gradient.color_at(at, Between::Linear);
        let stop = |at| Stop { at, color: mix_color(color(self, at), color(other, at), amount) };
        let places = places(self.stops.iter().chain(&other.stops).map(|s| s.at));
        Self { stops: places.into_iter().map(stop).collect() }
    }
}

fn mix_color([ar, ag, ab, aa]: [f64; 4], [br, bg, bb, ba]: [f64; 4], amount: f64) -> [f64; 4] {
    [part(ar, br, amount), part(ag, bg, amount), part(ab, bb, amount), part(aa, ba, amount)]
}

/// Each place once, in order.
fn places(all: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut all: Vec<f64> = all.collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    all
}

impl Curves {
    pub fn straight() -> Self {
        Self { channels: std::array::from_fn(|_| vec![[0.0, 0.0], [1.0, 1.0]]) }
    }

    pub fn is_finite(&self) -> bool {
        self.channels.iter().all(|c| !c.is_empty() && c.iter().flatten().all(|n| n.is_finite()))
    }

    pub fn is_straight(&self) -> bool {
        *self == Self::straight()
    }

    /// The four lines, ready to be asked: all, red, green, blue.
    pub fn lines(&self) -> [CurveLine; 4] {
        self.channels.each_ref().map(|points| CurveLine::through(points))
    }

    /// With as many points in both, point goes to point. Else the two shapes are mixed.
    pub(crate) fn mix(&self, other: &Self, amount: f64) -> Self {
        let mut out = self.clone();
        for (own, to) in out.channels.iter_mut().zip(&other.channels) {
            if own.len() == to.len() {
                own.iter_mut().zip(to).for_each(|(p, to)| *p = part2(*p, *to, amount));
                continue;
            }
            let (a, b) = (CurveLine::through(own), CurveLine::through(to));
            let places = places(own.iter().chain(to).map(|[x, _]| *x));
            *own = places.into_iter().map(|x| [x, part(a.at(x), b.at(x), amount)]).collect();
        }
        out
    }
}

/// A smooth line through points that never swings past them, and is flat outside them (Fritsch and Carlson).
#[derive(Debug, Clone, PartialEq)]
pub struct CurveLine {
    /// Place, height and slope of each point.
    points: Vec<[f64; 3]>,
}

impl CurveLine {
    /// `points` sorted by x.
    pub fn through(points: &[[f64; 2]]) -> Self {
        let rises: Vec<f64> = points
            .iter()
            .zip(points.iter().skip(1))
            .map(|([x0, y0], [x1, y1])| (y1 - y0) / (x1 - x0).max(1e-6))
            .collect();
        let rise = |i: usize| rises.get(i).copied();
        let mut slopes: Vec<f64> = (0..points.len())
            .map(|i| match (i.checked_sub(1).and_then(rise), rise(i)) {
                (Some(a), Some(b)) if a * b <= 0.0 => 0.0,
                (Some(a), Some(b)) => f64::midpoint(a, b),
                (one, two) => one.or(two).unwrap_or(0.0),
            })
            .collect();
        for (i, rise) in rises.iter().enumerate() {
            let Some([a, b]) = slopes.get_mut(i..i + 2).and_then(|s| s.as_mut_array::<2>()) else { continue };
            let steep = if *rise == 0.0 { f64::INFINITY } else { (*a / rise).hypot(*b / rise) };
            if steep > 3.0 {
                [*a, *b] = [*a * 3.0 / steep, *b * 3.0 / steep];
            }
        }
        Self { points: points.iter().zip(slopes).map(|([x, y], slope)| [*x, *y, slope]).collect() }
    }

    pub fn at(&self, x: f64) -> f64 {
        let next = self.points.partition_point(|[at, ..]| *at <= x);
        let before = next.checked_sub(1).and_then(|i| self.points.get(i));
        match (before, self.points.get(next)) {
            (Some([x0, y0, slope0]), Some([x1, y1, slope1])) => {
                let wide = (x1 - x0).max(1e-9);
                let t = (x - x0) / wide;
                let (t2, t3) = (t * t, t * t * t);
                (2.0 * t3 - 3.0 * t2 + 1.0) * y0
                    + (t3 - 2.0 * t2 + t) * wide * slope0
                    + (3.0 * t2 - 2.0 * t3) * y1
                    + (t3 - t2) * wide * slope1
            }
            (Some([_, y, _]), None) | (None, Some([_, y, _])) => *y,
            (None, None) => x,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_goes_through_its_points_and_never_past_them() {
        let line = CurveLine::through(&[[0.0, 0.0], [0.4, 0.9], [0.5, 0.9], [1.0, 1.0]]);
        for (x, y) in [(-1.0, 0.0), (0.0, 0.0), (0.4, 0.9), (0.45, 0.9), (1.0, 1.0), (2.0, 1.0)] {
            assert!((line.at(x) - y).abs() < 1e-9, "at {x}: {}", line.at(x));
        }
        let all: Vec<f64> = (0..=1000).map(|i| line.at(f64::from(i) / 1000.0)).collect();
        assert!(all.is_sorted_by(|a, b| *b > a - 1e-9), "it goes down somewhere");
        assert!((CurveLine::through(&[[0.0, 0.0], [1.0, 1.0]]).at(0.3) - 0.3).abs() < 1e-9);
    }

    #[test]
    fn a_gradient_goes_from_stop_to_stop_in_three_ways() {
        let ramp = Gradient::black_to_white();
        let at = |x, between| ramp.color_at(x, between)[0];
        assert_eq!([at(-1.0, Between::Linear), at(0.25, Between::Linear), at(2.0, Between::Linear)], [0.0, 0.25, 1.0]);
        assert_eq!([at(0.25, Between::Smooth), at(0.99, Between::Constant)], [0.156_25, 0.0]);
    }

    #[test]
    fn with_more_points_in_one_of_two_keyframes_the_shapes_are_mixed() {
        let mut bent = Curves::straight();
        bent.channels[0].insert(1, [0.5, 1.0]);
        let half = Curves::straight().mix(&bent, 0.5);
        assert_eq!(half.channels[0], vec![[0.0, 0.0], [0.5, 0.75], [1.0, 1.0]]);
        let mut three = Gradient::black_to_white();
        three.stops.insert(1, Stop { at: 0.5, color: [1.0; 4] });
        let half = Gradient::black_to_white().mix(&three, 0.5);
        assert_eq!(half.stops.iter().map(|s| s.color[0]).collect::<Vec<_>>(), [0.0, 0.75, 1.0]);
    }
}
