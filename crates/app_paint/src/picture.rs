use crate::walk::{Dab, StrokeShapes, is_sharp};
use app_geom::area::one_area;
use app_geom::draw::{Cap, Drawn, Ink, Join, Mark as OutlineMark, Pen, Side};
use app_project::content::{BrushStroke, Drawing};
use kurbo::{Affine, BezPath, Circle, Point, Rect, Shape};
use std::ops::Range;
use std::sync::Arc;

/// One stroke to lay over what is there. Its opacity counts once, however often it crosses itself, so a stroke that is
/// not fully opaque or not sharp is put together by itself first.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedStroke {
    /// Takes away what is below. In a mask it also takes away from the shapes below.
    pub erase: bool,
    pub opacity: f64,
    pub mark: Mark,
    pub bounds: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// A clean edge, drawn as every other outline.
    Outline(Drawn),
    /// Soft touches laid over each other, each `flow` strong and fading out as `dab_opacity` says.
    Dabs { dabs: Vec<Dab>, hardness: f64, flow: f64, color: [f64; 4] },
}

/// How much of the paint there is in a dab, `share` = 0 in the middle and 1 at the edge.
pub fn dab_opacity(hardness: f64, share: f64) -> f64 {
    if share >= 1.0 {
        return 0.0;
    }
    let fade = ((share - hardness) / (1.0 - hardness).max(1e-6)).clamp(0.0, 1.0);
    0.5 + 0.5 * (std::f64::consts::PI * fade).cos()
}

/// The strokes to draw, in order. `part` = from where to where the drawing is painted, 0..1 of the length of all its
/// strokes together. `tolerance` = how close two spots of a sharp stroke may be to count as one, in pixels of the layer.
pub fn painted(drawing: &Drawing, part: Range<f64>, shapes: &mut StrokeShapes, tolerance: f64) -> Vec<PaintedStroke> {
    let known: Vec<_> = drawing.strokes.iter().map(|s| (s, shapes.of(s))).collect();
    let total: f64 = known.iter().map(|(_, shape)| shape.length).sum();
    let (from, to) = (part.start.min(part.end) * total, part.start.max(part.end) * total);
    let mut before = 0.0;
    let mut out = Vec::new();
    for (stroke, shape) in known {
        let (a, b) = (from - before, to - before);
        before += shape.length;
        if to > from && b > 1e-9 && a < shape.length - 1e-9 {
            // The whole stroke, also when rounding says that a hair is missing.
            let b = if b >= shape.length - 1e-9 { f64::INFINITY } else { b };
            let mark = if !is_sharp(stroke) {
                soft(stroke, &shape.dabs, &(a..b))
            } else if a <= 0.0 && b == f64::INFINITY {
                Mark::Outline(shapes.whole(stroke, tolerance, || sharp(stroke, &shape.dabs, tolerance)))
            } else {
                Mark::Outline(sharp(stroke, &cut(&shape.dabs, &(a..b)), tolerance))
            };
            out.push(PaintedStroke { erase: stroke.erase, opacity: stroke.opacity, mark, bounds: shape.bounds });
        }
    }
    out
}

fn soft(stroke: &BrushStroke, dabs: &[Dab], part: &Range<f64>) -> Mark {
    let dabs = dabs.iter().filter(|d| part.start <= d.along && d.along <= part.end).copied().collect();
    Mark::Dabs { dabs, hardness: stroke.hardness, flow: stroke.flow, color: stroke.color }
}

/// Starts and stops between two dabs, so a line that draws itself grows evenly.
fn cut(dabs: &[Dab], part: &Range<f64>) -> Vec<Dab> {
    let mut out: Vec<Dab> = Vec::new();
    let mut last: Option<Dab> = None;
    for dab in dabs {
        if let Some(from) = last {
            let spot = |along: f64| {
                let t = (along - from.along) / (dab.along - from.along).max(1e-9);
                Dab { at: from.at.lerp(dab.at, t), radius: from.radius + (dab.radius - from.radius) * t, along }
            };
            let inside = |along: &f64| from.along < *along && *along < dab.along;
            out.extend([part.start, part.end].into_iter().filter(inside).map(spot));
        }
        if part.start <= dab.along && dab.along <= part.end {
            out.push(*dab);
        }
        last = Some(*dab);
    }
    out
}

fn sharp(stroke: &BrushStroke, dabs: &[Dab], tolerance: f64) -> Drawn {
    let mut spots: Vec<Dab> = Vec::new();
    for (i, dab) in dabs.iter().enumerate() {
        let same = |q: &Dab| q.at.distance(dab.at) < tolerance && (q.radius - dab.radius).abs() < tolerance / 7.0;
        if i + 1 == dabs.len() || !spots.last().is_some_and(same) {
            spots.push(*dab);
        }
    }
    let first = spots.first().copied();
    let width = first.map_or(0.0, |d| d.radius * 2.0);
    let is_even = spots.len() > 1 && spots.iter().all(|d| (d.radius * 2.0 - width).abs() < 1e-3);
    let mut outline = BezPath::new();
    if is_even {
        for spot in &spots {
            if outline.elements().is_empty() { outline.move_to(spot.at) } else { outline.line_to(spot.at) }
        }
    } else {
        let mut last: Option<Dab> = None;
        for spot in &spots {
            outline.extend(Circle::new(spot.at, spot.radius).path_elements(tolerance.max(1e-3) / 4.0));
            last.into_iter().for_each(|from| bridge(&from, spot, &mut outline));
            last = Some(*spot);
        }
        if spots.len() > 1 {
            outline = one_area(&outline, tolerance.max(1e-3) / 4.0);
        }
    }
    let pen = Pen {
        width,
        side: Side::Center,
        join: Join::Round,
        cap: Cap::Round,
        miter_limit: 1.0,
        dash: None,
        dash_shift: 0.0,
    };
    Drawn {
        outline: Arc::new(outline),
        mark: if is_even { OutlineMark::Stroke(pen) } else { OutlineMark::Fill },
        ink: Ink::Color(stroke.color),
        opacity: 1.0,
        place: Affine::IDENTITY,
        blur: 0.0,
        clip: None,
    }
}

/// What lies between two circles. It goes round the same way as the circles, so together they are one area.
fn bridge(from: &Dab, to: &Dab, out: &mut BezPath) {
    let way = to.at - from.at;
    if way.hypot() < 1e-6 {
        return;
    }
    let across = kurbo::Vec2::new(way.y, -way.x).normalize();
    out.move_to(from.at + across * from.radius);
    out.line_to(to.at + across * to.radius);
    out.line_to(to.at - across * to.radius);
    out.line_to(from.at - across * from.radius);
    out.close_path();
}

/// Around all paint of a drawing. `None` when nothing is painted.
pub fn bounds(drawing: &Drawing, shapes: &mut StrokeShapes) -> Option<Rect> {
    let paint = drawing.strokes.iter().filter(|s| !s.erase);
    paint.map(|s| shapes.of(s).bounds).reduce(|a, b| a.union(b))
}

/// Is there paint under the pointer? `reach` = how close is close enough. What was erased later still counts.
pub fn is_painted(drawing: &Drawing, at: [f64; 2], reach: f64, shapes: &mut StrokeShapes) -> bool {
    let point = Point::from((at[0], at[1]));
    drawing.strokes.iter().filter(|s| !s.erase).any(|stroke| {
        let shape = shapes.of(stroke);
        shape.bounds.inflate(reach, reach).contains(point)
            && shape.dabs.iter().any(|d| d.at.distance(point) <= d.radius + reach)
    })
}
