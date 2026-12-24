use app_project::content::{Contour, Path, PathPoint};
use kurbo::{Affine, BezPath, CubicBez, ParamCurveExtrema, PathSeg, Point, Rect, Vec2};

/// Closer than this is the same place.
pub(crate) const SAME: f64 = 1e-6;

pub fn to_point([x, y]: [f64; 2]) -> Point {
    Point::new(x, y)
}

pub(crate) fn vec2([x, y]: [f64; 2]) -> Vec2 {
    Vec2::new(x, y)
}

pub(crate) fn pair(Vec2 { x, y }: Vec2) -> [f64; 2] {
    [x, y]
}

pub(crate) fn xy(point: Point) -> [f64; 2] {
    pair(point.to_vec2())
}

/// How many sides it has.
pub fn segment_count(contour: &Contour) -> usize {
    match (contour.points.len(), contour.closed) {
        (0 | 1, _) => 0,
        (points, true) => points,
        (points, false) => points - 1,
    }
}

/// Side `i`, from point `i` to the next one.
pub fn segment(contour: &Contour, i: usize) -> Option<CubicBez> {
    if i >= segment_count(contour) {
        return None;
    }
    let (a, b) = (contour.points.get(i)?, contour.points.get((i + 1) % contour.points.len())?);
    let (from, to) = (to_point(a.at), to_point(b.at));
    Some(CubicBez::new(from, from + vec2(a.after), to + vec2(b.before), to))
}

pub(crate) fn segments(contour: &Contour) -> impl Iterator<Item = CubicBez> + '_ {
    (0..segment_count(contour)).filter_map(|i| segment(contour, i))
}

/// Its handles lie on the line between its ends.
pub fn is_straight(side: &CubicBez) -> bool {
    let line = side.p3 - side.p0;
    let off = |p: Point| (p - side.p0).cross(line).abs();
    let near = SAME * (1.0 + line.hypot2());
    let between = |p: Point| (-SAME..=1.0 + SAME).contains(&((p - side.p0).dot(line) / line.hypot2().max(SAME)));
    off(side.p1) < near && off(side.p2) < near && between(side.p1) && between(side.p2)
}

/// The side as a line when it is one, so measuring it is even.
pub(crate) fn as_side(side: CubicBez) -> PathSeg {
    if is_straight(&side) { PathSeg::Line(kurbo::Line::new(side.p0, side.p3)) } else { PathSeg::Cubic(side) }
}

pub(crate) fn push_side(out: &mut BezPath, side: PathSeg) {
    out.push(side.as_path_el());
}

/// The path as an outline to draw or to work on.
pub fn outline(path: &Path) -> BezPath {
    let mut out = BezPath::new();
    for contour in &path.contours {
        contour_outline(contour, &mut out);
    }
    out
}

pub(crate) fn contour_outline(contour: &Contour, out: &mut BezPath) {
    let Some(first) = contour.points.first() else { return };
    out.move_to(to_point(first.at));
    for side in segments(contour) {
        push_side(out, as_side(side));
    }
    if contour.closed {
        out.close_path();
    }
}

/// The smallest box around the curve itself, not its handles. A single point has a box without a size.
pub fn bounds(path: &Path) -> Option<Rect> {
    let boxes = path.contours.iter().flat_map(|c| {
        let points = c.points.iter().map(|p| Rect::from_points(to_point(p.at), to_point(p.at)));
        points.chain(segments(c).map(|s| s.bounding_box())).collect::<Vec<_>>()
    });
    boxes.reduce(|a, b| a.union(b))
}

/// As `bounds`, around lines that are ready to draw.
pub fn outline_bounds(path: &BezPath) -> Option<Rect> {
    let start = path.elements().first()?.end_point()?;
    let points = Rect::from_points(start, start);
    Some(path.segments().map(|s| s.bounding_box()).fold(points, |a, b| a.union(b)))
}

pub(crate) fn moved_point(point: &PathPoint, by: &Affine) -> PathPoint {
    let at = to_point(point.at);
    let turn = |handle: [f64; 2]| pair((*by * (at + vec2(handle))) - (*by * at));
    PathPoint { at: xy(*by * at), before: turn(point.before), after: turn(point.after), feather: point.feather }
}

pub(crate) fn moved_contour(contour: &Contour, by: &Affine) -> Contour {
    Contour { closed: contour.closed, points: contour.points.iter().map(|p| moved_point(p, by)).collect() }
}

/// The same path moved, turned or stretched.
pub(crate) fn moved_path(path: &Path, by: &Affine) -> Path {
    Path { contours: path.contours.iter().map(|c| moved_contour(c, by)).collect() }
}
