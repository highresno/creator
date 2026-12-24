use super::Curves;

impl Curves {
    /// What a channel makes of `x`: a smooth curve through the points that never swings past them. Beyond its ends it
    /// stays at the end's value. The ONE curve, for effects, nodes and the field that draws it.
    pub fn at(&self, channel: usize, x: f64) -> f64 {
        self.channels.get(channel).map_or(x, |points| at(points, x))
    }
}

fn at(points: &[[f64; 2]], x: f64) -> f64 {
    let (Some([first, low]), Some([last, high])) = (points.first(), points.last()) else { return x };
    if x <= *first {
        return *low;
    }
    if x >= *last {
        return *high;
    }
    let after = points.partition_point(|p| p[0] < x).max(1);
    let slope = |i: usize| -> Option<f64> {
        let ([ax, ay], [bx, by]) = (points.get(i)?, points.get(i + 1)?);
        Some((by - ay) / (bx - ax).max(1e-6))
    };
    // How steep the curve is in a point: flat at a top, else between its two sides and never so steep that it swings out.
    let tangents = |i: usize| -> Option<[f64; 2]> {
        let here = slope(i)?;
        if here == 0.0 {
            return Some([0.0; 2]);
        }
        let between = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) if a * b <= 0.0 => 0.0,
            (Some(a), Some(b)) => f64::midpoint(a, b),
            (one, other) => one.or(other).unwrap_or(0.0),
        };
        let start = between(i.checked_sub(1).and_then(slope), Some(here));
        let end = between(Some(here), slope(i + 1));
        let size = (start / here).hypot(end / here);
        let held = if size > 3.0 { 3.0 / size } else { 1.0 };
        Some([start * held, end * held])
    };
    let i = after - 1;
    let (Some([ax, ay]), Some([bx, by]), Some([start, end])) = (points.get(i), points.get(after), tangents(i)) else {
        return *high;
    };
    let width = bx - ax;
    let t = (x - ax) / width.max(1e-6);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * ay
        + (t3 - 2.0 * t2 + t) * width * start
        + (3.0 * t2 - 2.0 * t3) * by
        + (t3 - t2) * width * end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_goes_through_its_points_and_never_past_them() {
        let mut curves = Curves::straight();
        curves.channels[0] = vec![[0.0, 0.0], [0.4, 0.9], [0.6, 0.9], [1.0, 0.2]];
        for [x, y] in curves.channels[0].clone() {
            assert!((curves.at(0, x) - y).abs() < 1e-9);
        }
        assert!((0..=100).all(|i| (0.0..=0.9 + 1e-9).contains(&curves.at(0, f64::from(i) / 100.0))));
        assert_eq!([curves.at(0, -1.0), curves.at(0, 2.0)], [0.0, 0.2]);
        assert!((Curves::straight().at(1, 0.3) - 0.3).abs() < 1e-9);
    }
}
