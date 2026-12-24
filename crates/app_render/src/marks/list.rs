//! What is to be drawn, bottom first, already in texels of the picture it goes on.

use app_geom::draw::{Drawn, Ink, Mark as Drawing};
use app_paint::{Mark as Paint, PaintedStroke};
use app_path::EdgePoint;
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape, Vec2};

/// How far a straight piece may be from its curve, in texels.
const TOLERANCE: f64 = 0.02;
/// The largest sigma that is blurred texel by texel. Softer marks are kept at half the size, or a quarter ...
const LARGEST_SIGMA: f64 = 4.0;
/// Below this nothing can be seen of a blur.
const SMALLEST_SIGMA: f64 = 0.15;
/// How far a blur reaches, in sigma. The shader stops there too.
const REACH: f64 = 3.0;

/// How it goes onto what is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Lay {
    Over,
    /// Takes away what is there.
    Erase,
}

/// What a mark covers. In texels of the sheet, counted from the corner of the mark's place.
#[derive(Debug)]
pub(super) enum Cover {
    /// Straight lines, start and end.
    Lines(Vec<[f64; 4]>),
    /// Middle, where the fade begins and where it ends; how strong each is.
    Dabs(Vec<[f64; 4]>, f64),
    /// Corners of triangles, and how far each has faded.
    Soft(Vec<[f64; 3]>),
    /// Everything: only the ink says what is seen.
    All,
}

#[derive(Debug)]
pub(super) struct Mark {
    pub cover: Cover,
    /// The texels of the target it can touch: left, top, right, bottom.
    pub place: Rect,
    /// The part of the sheet it needs, in texels of the target. Larger than `place` when it is blurred.
    pub room: Rect,
    /// Sheet texels for each texel of the target.
    pub detail: f64,
    /// Sigma, in sheet texels.
    pub blur: f64,
    pub ink: Ink,
    pub opacity: f64,
    /// From the target to the ink's pixels.
    pub to_ink: Affine,
    /// The cut, and from the target to the pixels it is in.
    pub clip: Option<(Rect, Affine)>,
    pub lay: Lay,
}

/// A list of marks for a picture of `size` texels.
#[derive(Debug)]
pub(crate) struct Marks {
    pub(super) size: [u32; 2],
    pub(super) all: Vec<Mark>,
}

struct Look<'a> {
    ink: &'a Ink,
    opacity: f64,
    /// In texels of the target.
    sigma: f64,
    clip: Option<(Rect, Affine)>,
    lay: Lay,
}

impl Marks {
    pub fn new(size: [u32; 2]) -> Self {
        Self { size, all: Vec::new() }
    }

    fn sheet(&self) -> Rect {
        Rect::new(0.0, 0.0, f64::from(self.size[0]), f64::from(self.size[1]))
    }

    /// `to_texels` = from pixels of the layer to texels of the picture.
    pub fn draw(&mut self, drawn: &Drawn, to_texels: Affine) {
        let clip = drawn.clip.map(|rect| (rect, to_texels));
        self.outline(drawn, to_texels, (drawn.opacity, clip, Lay::Over));
    }

    fn outline(&mut self, drawn: &Drawn, to_texels: Affine, (opacity, clip, lay): (f64, Option<(Rect, Affine)>, Lay)) {
        let place = to_texels * drawn.place;
        let scale = size_of(place);
        if scale <= 0.0 || !scale.is_finite() || !place.is_finite() {
            return;
        }
        let pen_area;
        let outline = match &drawn.mark {
            Drawing::Fill => &*drawn.outline,
            // A line thinner than a texel is drawn as one, only fainter: the area is right by itself.
            Drawing::Stroke(pen) => {
                pen_area = app_path::stroke_area(&drawn.outline, pen, TOLERANCE / scale);
                &pen_area
            }
        };
        let sigma = drawn.blur / 2.0 * size_of(to_texels);
        let look = Look { ink: &drawn.ink, opacity, sigma, clip, lay };
        let bounds = place.transform_rect_bbox(outline.bounding_box());
        self.put(bounds, place, &look, |to_sheet| Cover::Lines(lines(outline, to_sheet * place)));
    }

    /// One brush stroke. Its opacity counts once, however often it crosses itself.
    pub fn stroke(&mut self, stroke: &PaintedStroke, to_texels: Affine) {
        let lay = if stroke.erase { Lay::Erase } else { Lay::Over };
        match &stroke.mark {
            Paint::Outline(drawn) => self.outline(drawn, to_texels, (stroke.opacity * drawn.opacity, None, lay)),
            Paint::Dabs { dabs, hardness, flow, color } => {
                let scale = size_of(to_texels);
                let ink = Ink::Color(*color);
                let look = Look { ink: &ink, opacity: stroke.opacity, sigma: 0.0, clip: None, lay };
                let bounds = to_texels.transform_rect_bbox(stroke.bounds).inflate(1.0, 1.0);
                self.put(bounds, to_texels, &look, |to_sheet| {
                    let place = to_sheet * to_texels;
                    let dab = |d: &app_paint::Dab| {
                        let (at, radius) = (place * d.at, d.radius * scale);
                        // At least a texel to fade in, so a hard edge is smooth too.
                        let from = (radius * hardness).min(radius - 0.5);
                        [at.x, at.y, from, radius.max(from + 1.0)]
                    };
                    Cover::Dabs(dabs.iter().map(dab).collect(), *flow)
                });
            }
        }
    }

    /// An outline with one plain ink, for masks.
    pub fn fill(&mut self, outline: &BezPath, to_texels: Affine, opacity: f64, lay: Lay) {
        let look = Look { ink: &WHITE, opacity, sigma: 0.0, clip: None, lay };
        let bounds = to_texels.transform_rect_bbox(outline.bounding_box());
        self.put(bounds, to_texels, &look, |to_sheet| Cover::Lines(lines(outline, to_sheet * to_texels)));
    }

    /// What lies outside a soft edge: from the edge out until it has faded.
    pub fn soft_edge(&mut self, edge: &[EdgePoint], to_texels: Affine, opacity: f64, lay: Lay) {
        let straight = to_texels.with_translation(Vec2::ZERO);
        let points: Vec<_> = edge
            .iter()
            .map(|e| {
                let (at, fade) = (to_texels * e.at, (straight * e.fade.to_point()).to_vec2());
                // It begins a little inside, or there would be a line where it meets the smooth edge of the shape.
                let inner = if fade.hypot() > 1e-6 { at - fade.normalize() * 1.5 } else { at };
                (inner, at, at + fade)
            })
            .collect();
        let boxes = points.iter().map(|(a, _, c)| Rect::from_points(*a, *c));
        let Some(bounds) = boxes.reduce(|a, b| a.union(b)) else { return };
        let look = Look { ink: &WHITE, opacity, sigma: 0.0, clip: None, lay };
        self.put(bounds, to_texels, &look, |to_sheet| {
            let mut corners = Vec::with_capacity(points.len() * 12);
            for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
                let mut quad = |ends: [(Point, f64); 4]| {
                    let corner = |i: usize| {
                        ends.get(i).map(|(at, faded)| {
                            let at = to_sheet * *at;
                            [at.x, at.y, *faded]
                        })
                    };
                    corners.extend([0, 1, 2, 2, 1, 3].into_iter().filter_map(corner));
                };
                quad([(a.0, 0.0), (b.0, 0.0), (a.1, 0.0), (b.1, 0.0)]);
                quad([(a.1, 0.0), (b.1, 0.0), (a.2, 1.0), (b.2, 1.0)]);
            }
            Cover::Soft(corners)
        });
    }

    /// Ink all over the picture. `to_texels` = from the ink's pixels.
    pub fn everywhere(&mut self, ink: &Ink, to_texels: Affine, opacity: f64) {
        let look = Look { ink, opacity, sigma: 0.0, clip: None, lay: Lay::Over };
        self.put(self.sheet(), to_texels, &look, |_| Cover::All);
    }

    /// `cover` gets the way from texels of the target to texels of the sheet, counted from the corner of its room.
    fn put(&mut self, bounds: Rect, to_ink: Affine, look: &Look<'_>, cover: impl FnOnce(Affine) -> Cover) {
        if look.opacity <= 0.0 || !bounds.is_finite() || to_ink.determinant().abs() < 1e-12 {
            return;
        }
        let blurs = look.sigma > SMALLEST_SIGMA;
        let halvings = if blurs { (look.sigma / LARGEST_SIGMA).log2().ceil().max(0.0) as i32 } else { 0 };
        let detail = 0.5_f64.powi(halvings);
        let reach = if blurs { look.sigma * REACH } else { 0.0 };
        let mut place = bounds.inflate(reach, reach).intersect(self.sheet().inflate(reach, reach));
        if let Some((clip, to_texels)) = look.clip {
            // What is blurred into the clip from outside counts too.
            place = place.intersect(to_texels.transform_rect_bbox(clip).inflate(reach + 1.0, reach + 1.0));
        }
        if place.width() <= 0.0 || place.height() <= 0.0 {
            return;
        }
        // On whole texels of the sheet.
        let step = 1.0 / detail;
        let down = |n: f64| (n / step).floor() * step;
        let up = |n: f64| (n / step).ceil() * step;
        let room = Rect::new(down(place.x0), down(place.y0), up(place.x1), up(place.y1));
        let place = room.intersect(self.sheet());
        if place.width() <= 0.0 || place.height() <= 0.0 {
            return;
        }
        let to_sheet = Affine::scale(detail) * Affine::translate(-room.origin().to_vec2());
        self.all.push(Mark {
            cover: cover(to_sheet),
            place,
            room,
            detail,
            blur: if blurs { look.sigma * detail } else { 0.0 },
            ink: look.ink.clone(),
            opacity: look.opacity,
            to_ink: to_ink.inverse(),
            clip: look.clip.map(|(rect, to_texels)| (rect, to_texels.inverse())),
            lay: look.lay,
        });
    }
}

const WHITE: Ink = Ink::Color([1.0; 4]);

/// How many texels a pixel becomes, sideways and downwards taken together.
fn size_of(place: Affine) -> f64 {
    place.determinant().abs().sqrt()
}

/// The outline in straight lines, every part of it closed.
fn lines(outline: &BezPath, place: Affine) -> Vec<[f64; 4]> {
    let mut out = Vec::new();
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    let mut line = |from: Point, to: Point| {
        // Upright lines have nothing below them.
        if from.x != to.x {
            out.push([from.x, from.y, to.x, to.y]);
        }
    };
    kurbo::flatten((place * outline).iter(), TOLERANCE, |el| match el {
        PathEl::MoveTo(p) => {
            line(last, start);
            (start, last) = (p, p);
        }
        PathEl::LineTo(p) => {
            line(last, p);
            last = p;
        }
        PathEl::ClosePath => {
            line(last, start);
            last = start;
        }
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
    });
    line(last, start);
    out
}
