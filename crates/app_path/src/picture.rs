//! What a vector layer looks like, and what is under the pointer.
//!
//! The order is always: form, round corners, the shapes that add or cut, offset, trim, copies.

use crate::area::{Combine, combine, grow};
use crate::contour::{moved_path, outline, outline_bounds, to_point, vec2, xy};
use crate::edge::{EdgePoint, soft_edge};
use crate::shape::{InkKind, Paint, ShapeValues, shapes};
use crate::trim::trimmed;
use app_geom::draw::{Drawn, Ink, InkStop, Join, Mark, Pen, Side};
use app_project::content::Gradient;
use app_project::{Eval, ItemId, LayerId, LayerKind, Moment, Thing};
use kurbo::{Affine, BezPath, ParamCurveNearest, PathEl, Point, Rect, Shape};
use std::sync::Arc;

/// One of the copies of a shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repeated {
    pub place: Affine,
    pub opacity: f64,
}

/// A shape as it ends up, with everything that adds to it or cuts it.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapePicture {
    pub shape: ShapeValues,
    /// What is filled and stroked, in pixels of the layer.
    pub outline: Arc<BezPath>,
    /// Around the whole outline, also what trim hides. Gradients are counted from it.
    pub bounds: Rect,
    pub copies: Vec<Repeated>,
    /// Only in a mask: the edges that fade, when its points have a soft edge.
    pub soft: Vec<Vec<EdgePoint>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VectorPicture {
    /// Bottom first. In a mask all of them, on a layer only those with a picture of their own.
    pub shapes: Vec<ShapePicture>,
    /// The line of every shape before anything is done to it, for the tools. Bottom first.
    pub lines: Vec<(ItemId, Arc<BezPath>)>,
    in_mask: bool,
}

/// `tolerance` = how far a straight piece may be from the curve, in pixels of the layer. In a mask every shape stays by
/// itself: the engine puts them together, because each has its own opacity and soft edge.
pub fn vector_picture(eval: &Eval<'_>, holder: Thing, moment: Moment, tolerance: f64) -> VectorPicture {
    // What is drawn on a track says where something is, as in a mask, and is no ink either.
    let is_trace = |l: LayerId| eval.project().layer(l).is_some_and(|l| l.kind == LayerKind::Trace);
    let in_mask = match holder {
        Thing::Mask(_) => true,
        Thing::Layer(layer) => is_trace(layer),
        _ => false,
    };
    let mut picture = VectorPicture { in_mask, ..VectorPicture::default() };
    let mut joined: Vec<(ShapeValues, BezPath)> = Vec::new();
    for shape in shapes(eval, holder, moment) {
        let line = shape.outline();
        picture.lines.push((shape.item, Arc::new(line.clone())));
        match joined.last_mut().filter(|_| !in_mask && shape.combine != Combine::Own) {
            Some((_, below)) => *below = combine(below, &helper(&shape, &line, tolerance), shape.combine, tolerance),
            None => joined.push((shape, line)),
        }
    }
    picture.shapes = joined.into_iter().map(|(shape, line)| finish(shape, line, in_mask, tolerance)).collect();
    picture
}

/// The area of a shape that adds to or cuts another one.
fn helper(shape: &ShapeValues, line: &BezPath, tolerance: f64) -> BezPath {
    let mut area = closed(line);
    if let Some(offset) = shape.offset {
        area = grow(&area, offset.distance, offset.join, tolerance);
    }
    let mut all = BezPath::new();
    shape.copies().iter().for_each(|(place, _)| all.extend((*place * &area).iter()));
    all
}

fn finish(shape: ShapeValues, mut line: BezPath, in_mask: bool, tolerance: f64) -> ShapePicture {
    let changed = shape.offset.is_some() || shape.trim.is_some() || shape.repeat.is_some();
    let edges = shape.path.contours.iter().filter(|_| in_mask && !changed);
    let soft: Vec<_> = edges.filter_map(|c| soft_edge(c, shape.place)).collect();
    if !soft.is_empty() {
        line = outline(&moved_path(&shape.path, &shape.place)); // the soft edge starts at the points, not at round corners
    }
    if let Some(offset) = shape.offset {
        line = grow(&line, offset.distance, offset.join, tolerance);
    }
    let at = to_point(shape.position);
    let bounds = outline_bounds(&line).unwrap_or(Rect::from_points(at, at));
    if let Some(trim) = shape.trim {
        line = trimmed(&line, trim.start, trim.end);
    }
    let copies = shape.copies().into_iter().map(|(place, opacity)| Repeated { place, opacity }).collect();
    ShapePicture { shape, outline: Arc::new(line), bounds, copies, soft }
}

/// Every line goes back to its start, as filling does.
fn closed(path: &BezPath) -> BezPath {
    let mut out = BezPath::new();
    for line in path.subpaths() {
        out.extend(line.iter().copied());
        if !matches!(line.last(), Some(PathEl::ClosePath)) {
            out.close_path();
        }
    }
    out
}

fn is_closed(path: &BezPath) -> bool {
    path.subpaths().all(|line| matches!(line.last(), Some(PathEl::ClosePath)))
}

fn near(path: &BezPath, at: Point, reach: f64) -> bool {
    path.segments().any(|side| side.nearest(at, 1e-3).distance_sq <= reach * reach)
}

impl ShapePicture {
    fn ink(&self, kind: &InkKind) -> Ink {
        let [from, to] = self
            .shape
            .gradient
            .map(|[x, y]| self.bounds.center() + vec2([x * self.bounds.width(), y * self.bounds.height()]));
        let stops = |g: &Gradient| g.stops.iter().map(|s| InkStop { at: s.at, color: s.color }).collect();
        match kind {
            InkKind::Color(color) => Ink::Color(*color),
            InkKind::Linear(g) => Ink::Linear { from: xy(from), to: xy(to), stops: stops(g) },
            InkKind::Radial(g) => {
                Ink::Radial { center: xy(from), radius: (to - from).hypot().max(1e-3), stops: stops(g) }
            }
        }
    }

    fn draw(&self, out: &mut Vec<Drawn>) {
        let pen = self.pen();
        for copy in &self.copies {
            let mut put = |paint: &Paint, mark: Mark| {
                out.push(Drawn {
                    outline: Arc::clone(&self.outline),
                    mark,
                    ink: self.ink(&paint.ink),
                    opacity: copy.opacity * self.shape.opacity * paint.opacity,
                    place: copy.place,
                    blur: 0.0,
                    clip: None,
                });
            };
            if let Some(fill) = &self.shape.fill {
                put(fill, Mark::Fill);
            }
            if let Some((paint, pen)) = &pen {
                put(paint, Mark::Stroke(*pen));
            }
        }
    }

    /// The stroke, when there is one. An open line has no inside: the pen goes on the line.
    fn pen(&self) -> Option<(Paint, Pen)> {
        let (paint, mut pen) = self.shape.stroke.clone().filter(|(_, pen)| pen.width > 0.0)?;
        if !is_closed(&self.outline) {
            pen.side = Side::Center;
        }
        Some((paint, pen))
    }

    fn is_inked(&self, at: Point, reach: f64) -> bool {
        let area = closed(&self.outline);
        self.copies.iter().filter(|c| c.place.determinant().abs() > 1e-9).any(|copy| {
            let at = copy.place.inverse() * at;
            let inside = area.winding(at) != 0;
            let on_stroke = self.pen().is_some_and(|(_, pen)| match pen.side {
                Side::Center => near(&self.outline, at, reach.max(pen.width / 2.0)),
                side => near(&self.outline, at, pen.width) && inside == (side == Side::Inside),
            });
            (self.shape.fill.is_some() && inside) || on_stroke || near(&self.outline, at, reach) && self.pen().is_some()
        })
    }
}

impl VectorPicture {
    /// What to draw, bottom first. A mask has no ink: ask for its `shapes`.
    pub fn drawn(&self) -> Vec<Drawn> {
        let mut out = Vec::new();
        if !self.in_mask {
            self.shapes.iter().for_each(|s| s.draw(&mut out));
        }
        out
    }

    /// Around all outlines, for the handles in the viewer. Strokes are not counted.
    pub fn bounds(&self) -> Option<Rect> {
        self.around(|_| 0.0)
    }

    /// Around everything that has ink.
    pub fn ink_bounds(&self) -> Option<Rect> {
        self.around(|shape| {
            let reach = |(_, pen): (Paint, Pen)| {
                let half = if pen.side == Side::Center { pen.width / 2.0 } else { pen.width };
                half * if pen.join == Join::Miter { pen.miter_limit } else { std::f64::consts::SQRT_2 }
            };
            shape.pen().map_or(0.0, reach)
        })
    }

    fn around(&self, more: impl Fn(&ShapePicture) -> f64) -> Option<Rect> {
        let boxes = self.shapes.iter().flat_map(|s| {
            let own = s.bounds.inflate(more(s), more(s));
            s.copies.iter().map(move |c| c.place.transform_rect_bbox(own))
        });
        boxes.reduce(|a, b| a.union(b))
    }

    /// The top shape under a point of the layer: lines first, so a thin line on a big area can be picked. `reach` =
    /// how close is close enough.
    pub fn shape_at(&self, at: [f64; 2], reach: f64) -> Option<ItemId> {
        let point = to_point(at);
        let line = self.lines.iter().rev().find(|(_, line)| near(line, point, reach));
        line.map(|(item, _)| *item).or_else(|| self.ink_at(at, reach))
    }

    /// The same, but only what can be seen: is the pointer on this layer at all? In a mask the area counts.
    pub fn ink_at(&self, at: [f64; 2], reach: f64) -> Option<ItemId> {
        let point = to_point(at);
        if self.in_mask {
            let inside = |line: &BezPath| closed(line).winding(point) != 0;
            return self.lines.iter().rev().find(|(_, line)| inside(line)).map(|(item, _)| *item);
        }
        self.shapes.iter().rev().find(|s| s.is_inked(point, reach)).map(|s| s.shape.item)
    }
}
