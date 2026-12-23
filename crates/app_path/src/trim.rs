use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg};

const ACCURATE: f64 = 1e-3;

/// One line of the outline, measured.
struct Line {
    sides: Vec<(PathSeg, f64)>,
    length: f64,
    closed: bool,
}

/// The part from `start` to `end`, 0..1 of the length of all lines together. Past the end it goes on from the start.
pub fn trimmed(path: &BezPath, start: f64, end: f64) -> BezPath {
    let (start, end) = if end < start { (end, start) } else { (start, end) };
    if end - start >= 1.0 - 1e-9 {
        return path.clone();
    }
    let lines: Vec<Line> = path.subpaths().map(measure).collect();
    let total: f64 = lines.iter().map(|l| l.length).sum();
    let mut out = BezPath::new();
    if end - start <= 1e-9 || total <= 0.0 {
        return out;
    }
    let (start, end) = (start - start.floor(), end - start.floor());
    let mut before = 0.0;
    for line in &lines {
        let part = |from: f64, to: f64| {
            let (from, to) = ((from * total - before).max(0.0), (to * total - before).min(line.length));
            (to - from > 1e-9).then_some((from, to))
        };
        let (first, again) = (part(start, end), part(0.0, end - 1.0));
        match (first, again) {
            // The end and the start of a closed line are one piece.
            (Some(first), Some(again)) if line.closed && line.length - first.1 < 1e-6 && again.0 <= 0.0 => {
                line.cut(first, true, &mut out);
                line.cut(again, false, &mut out);
            }
            _ => [first, again].into_iter().flatten().for_each(|p| line.cut(p, true, &mut out)),
        }
        before += line.length;
    }
    out
}

fn measure(elements: &[PathEl]) -> Line {
    let sides: Vec<_> = kurbo::segments(elements.iter().copied()).map(|s| (s, s.arclen(ACCURATE))).collect();
    let closed = matches!(elements.last(), Some(PathEl::ClosePath));
    Line { length: sides.iter().map(|(_, l)| l).sum(), sides, closed }
}

impl Line {
    fn cut(&self, (from, to): (f64, f64), mut fresh: bool, out: &mut BezPath) {
        let whole = from <= 0.0 && self.length - to < 1e-6;
        let mut before = 0.0;
        for (side, length) in &self.sides {
            let (a, b) = ((from - before).max(0.0), (to - before).min(*length));
            before += length;
            if b - a <= 1e-12 {
                continue;
            }
            let t = |at: f64| if at >= *length { 1.0 } else { side.inv_arclen(at, ACCURATE) };
            let piece = if a <= 0.0 && b >= *length { *side } else { side.subsegment(t(a)..t(b)) };
            if std::mem::take(&mut fresh) {
                out.move_to(piece.start());
            }
            out.push(piece.as_path_el());
        }
        if whole && self.closed {
            out.close_path();
        }
    }
}
