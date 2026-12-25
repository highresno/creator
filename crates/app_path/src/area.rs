//! Adding, cutting and growing areas, and the area a pen covers. Everything fills non-zero, as on screen.

use app_geom::area::{Ring, from_rings, rings};
use app_geom::draw::{Cap, Join, Pen, Side};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle, StrokeStyle};
use kurbo::{BezPath, ParamCurveCurvature, PathEl, PathSeg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combine {
    /// Not at all: a picture of its own.
    Own,
    Add,
    Subtract,
    Intersect,
    Exclude,
}

impl Combine {
    pub fn from_code(code: &str) -> Self {
        match code {
            "add" => Self::Add,
            "subtract" => Self::Subtract,
            "intersect" => Self::Intersect,
            "exclude" => Self::Exclude,
            _ => Self::Own,
        }
    }
}

/// Two areas become one. Open lines count as if they were closed.
pub fn combine(a: &BezPath, b: &BezPath, how: Combine, tolerance: f64) -> BezPath {
    let rule = match how {
        Combine::Own | Combine::Add => OverlayRule::Union,
        Combine::Subtract => OverlayRule::Difference,
        Combine::Intersect => OverlayRule::Intersect,
        Combine::Exclude => OverlayRule::Xor,
    };
    let (a, b) = (rings(a, tolerance), rings(b, tolerance));
    from_rings(a.overlay(&b, rule, FillRule::NonZero).into_iter().flatten())
}

/// Moves the edge outwards, or inwards when `by` is below 0. An open line has no inside: it stays as it is.
pub fn grow(path: &BezPath, by: f64, join: Join, tolerance: f64) -> BezPath {
    if by == 0.0 {
        return path.clone();
    }
    let (mut closed, mut open) = (BezPath::new(), BezPath::new());
    for line in path.subpaths() {
        let is_closed = matches!(line.last(), Some(PathEl::ClosePath));
        if is_closed { &mut closed } else { &mut open }.extend(line.iter().copied());
    }
    let mut solid = rings(&closed, tolerance).simplify_shape(FillRule::NonZero);
    if by < 0.0 {
        // Nothing is left of these, and finding that out by moving their edges takes seconds.
        solid.retain(|shape| shape.first().is_some_and(|edge| shortest_way_across(edge) > -2.0 * by));
    }
    let join = match join {
        // The sharpest corner that stays sharp: four times as long as the offset.
        Join::Miter => LineJoin::Miter(2.0 * 0.25_f64.asin()),
        Join::Round => LineJoin::Round(arc_step(by.abs(), tolerance)),
        Join::Bevel => LineJoin::Bevel,
    };
    let style = OutlineStyle::new(by).line_join(join);
    let mut out = from_rings(solid.outline(&style).into_iter().flatten());
    out.extend(open);
    out
}

/// The angle a straight piece of a circle may cover.
fn arc_step(radius: f64, tolerance: f64) -> f64 {
    2.0 * (1.0 - (tolerance / radius).min(1.0)).acos()
}

/// What a pen covers when it follows the outline.
pub fn stroke_area(path: &BezPath, pen: &Pen, tolerance: f64) -> BezPath {
    if pen.width <= 0.0 || path.elements().is_empty() {
        return BezPath::new();
    }
    let closed = path.subpaths().all(|line| matches!(line.last(), Some(PathEl::ClosePath)));
    let side = if closed { pen.side } else { Side::Center };
    let width = if side == Side::Center { pen.width } else { pen.width * 2.0 };
    let join = match pen.join {
        Join::Miter => kurbo::Join::Miter,
        Join::Round => kurbo::Join::Round,
        Join::Bevel => kurbo::Join::Bevel,
    };
    let cap = match pen.cap {
        Cap::Butt => kurbo::Cap::Butt,
        Cap::Round => kurbo::Cap::Round,
        Cap::Square => kurbo::Cap::Square,
    };
    let mut style = kurbo::Stroke::new(width).with_join(join).with_caps(cap).with_miter_limit(pen.miter_limit);
    if let Some([dash, gap]) = pen.dash.filter(|d| d.iter().sum::<f64>() > 0.0) {
        // More pieces than anybody can see would only take time.
        let length = path.segments().map(|s| kurbo::ParamCurveArclen::arclen(&s, 1.0)).sum::<f64>();
        if length / (dash + gap) < MOST_DASHES {
            style = style.with_dashes((-pen.dash_shift).rem_euclid(dash + gap), [dash, gap]);
        }
    }
    let area = if closed && pen.dash.is_none() && turns_inside_out(path, width / 2.0) {
        // The inner edge then runs over the outer one the other way round, and the two cancel each other out: holes.
        let limit = 2.0 * (1.0 / pen.miter_limit.max(1.0)).asin();
        let join = match pen.join {
            Join::Miter => LineJoin::Miter(limit),
            Join::Round => LineJoin::Round(arc_step(width / 2.0, tolerance)),
            Join::Bevel => LineJoin::Bevel,
        };
        let pieces = rings(path, tolerance).stroke(StrokeStyle::new(width).line_join(join), true);
        from_rings(pieces.into_iter().flatten())
    } else {
        kurbo::stroke(path.iter(), &style, &Default::default(), tolerance)
    };
    match side {
        Side::Center => area,
        Side::Inside => combine(&area, path, Combine::Intersect, tolerance),
        Side::Outside => combine(&area, path, Combine::Subtract, tolerance),
    }
}

/// The pen reaches further in than a curve is round, or than a side is long.
fn turns_inside_out(path: &BezPath, reach: f64) -> bool {
    let bends =
        |curve: &dyn Fn(f64) -> f64| [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().any(|t| curve(t).abs() * reach > 1.0);
    path.segments().any(|piece| match piece {
        PathSeg::Line(line) => (line.p1 - line.p0).hypot() < reach,
        PathSeg::Quad(quad) => bends(&|t| quad.curvature(t)),
        PathSeg::Cubic(cubic) => bends(&|t| cubic.curvature(t)),
    })
}

const MOST_DASHES: f64 = 20_000.0;

fn shortest_way_across(ring: &Ring) -> f64 {
    let across = |i: usize| {
        let spots = || ring.iter().map(move |p| p[i]);
        spots().fold(f64::NEG_INFINITY, f64::max) - spots().fold(f64::INFINITY, f64::min)
    };
    across(0).min(across(1))
}
