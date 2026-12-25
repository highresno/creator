//! The line of a wire, and what crosses it.

type Point = [f64; 2];

/// Steps in one bend.
const STEPS: u32 = 24;
/// Closer than this a wire is level.
const LEVEL: f64 = 0.25;

/// From an output to an input. Straight when they are level, else a bend; back to the left it goes round below.
pub fn route(a: Point, b: Point) -> Vec<Point> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    if dx >= 0.0 && dy.abs() < LEVEL {
        return vec![a, b];
    }
    let reach = if dx >= 0.0 { (dx * 0.48).min(160.0) } else { (48.0 - dx * 0.35).min(200.0) };
    let mut line = vec![a];
    if dx < 0.0 && dy.abs() < 48.0 {
        // It must not fold over itself.
        let middle = [f64::midpoint(a[0], b[0]), a[1].max(b[1]) + 64.0];
        bend(&mut line, a, middle, [reach, -reach]);
        bend(&mut line, middle, b, [-reach, reach]);
    } else {
        bend(&mut line, a, b, [reach, reach]);
    }
    line
}

/// While one end hangs on the pointer. Back to the left it is straight: the pointer has no side to go round to, and a bend
/// as large as the one between two nodes would be a ring when the ends are close.
pub fn loose(a: Point, b: Point) -> Vec<Point> {
    if b[0] < a[0] { vec![a, b] } else { route(a, b) }
}

fn bend(line: &mut Vec<Point>, a: Point, b: Point, reach: [f64; 2]) {
    let (p, q) = ([a[0] + reach[0], a[1]], [b[0] - reach[1], b[1]]);
    for step in 1..=STEPS {
        let t = f64::from(step) / f64::from(STEPS);
        let u = 1.0 - t;
        let weigh =
            |k: fn(Point) -> f64| u * u * u * k(a) + 3.0 * u * u * t * k(p) + 3.0 * u * t * t * k(q) + t * t * t * k(b);
        line.push([weigh(|p| p[0]), weigh(|p| p[1])]);
    }
}

fn pieces(line: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    line.iter().copied().zip(line.iter().copied().skip(1))
}

/// How far a point is from a line.
pub fn distance(p: Point, line: &[Point]) -> f64 {
    pieces(line).map(|(a, b)| app_geom::from_line(p, a, b)).fold(f64::INFINITY, f64::min)
}

/// Where a straight cut crosses a line first.
pub fn crossing([a, b]: [Point; 2], line: &[Point]) -> Option<Point> {
    let r = [b[0] - a[0], b[1] - a[1]];
    pieces(line).find_map(|(c, d)| {
        let s = [d[0] - c[0], d[1] - c[1]];
        let across = r[0] * s[1] - r[1] * s[0];
        if across.abs() < 1e-9 {
            return None;
        }
        let from = [c[0] - a[0], c[1] - a[1]];
        let (t, u) = ((from[0] * s[1] - from[1] * s[0]) / across, (from[0] * r[1] - from[1] * r[0]) / across);
        let inside = 0.0..=1.0;
        (inside.contains(&t) && inside.contains(&u)).then(|| [a[0] + t * r[0], a[1] + t * r[1]])
    })
}

/// Does a line go through a box (left, top, right, bottom)?
pub fn crosses_box(line: &[Point], [low, high]: [Point; 2]) -> bool {
    pieces(line).any(|(a, b)| {
        let (mut start, mut end) = (0.0_f64, 1.0_f64);
        for (a, b, low, high) in [(a[0], b[0], low[0], high[0]), (a[1], b[1], low[1], high[1])] {
            let d = b - a;
            if d.abs() < 1e-12 {
                if a < low || a > high {
                    return false;
                }
                continue;
            }
            let (u, v) = ((low - a) / d, (high - a) / d);
            start = start.max(u.min(v));
            end = end.min(u.max(v));
        }
        start <= end
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loose_wire_never_goes_past_its_ends() {
        let a = [100.0, 100.0];
        for x in -60..=60 {
            for y in -60..=60 {
                let b = [a[0] + f64::from(x) * 4.0, a[1] + f64::from(y) * 4.0];
                let line = loose(a, b);
                assert_eq!((line.first(), line.last()), (Some(&a), Some(&b)));
                for p in line {
                    for k in 0..2 {
                        let (low, high) = (a[k].min(b[k]) - 1e-9, a[k].max(b[k]) + 1e-9);
                        assert!((low..=high).contains(&p[k]), "{b:?}: {p:?}");
                    }
                }
            }
        }
    }
}
