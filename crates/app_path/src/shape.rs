//! What a shape is at a moment, read from its values once.

use crate::area::Combine;
use crate::contour::{moved_path, outline, vec2};
use crate::form::{ellipse, polygon, rectangle, star};
use crate::round::rounded;
use app_geom::draw::{Cap, Join, Pen, Side};
use app_project::content::{Gradient, Path};
use app_project::{Eval, Family, Item, ItemId, Moment, Thing, Value, Values};
use kurbo::{Affine, BezPath};
use std::sync::Arc;

/// Longer corners than this are cut off, in half widths.
const MITER_LIMIT: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    /// Points he can move.
    Path,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InkKind {
    Color([f64; 4]),
    Linear(Arc<Gradient>),
    Radial(Arc<Gradient>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    pub ink: InkKind,
    pub opacity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offset {
    pub distance: f64,
    pub join: Join,
}

/// The part of the outline that shows, 0..1. `end` may be before `start` or past 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trim {
    pub start: f64,
    pub end: f64,
}

/// Every copy is one more step away from the first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repeat {
    pub copies: u32,
    pub position: [f64; 2],
    pub rotation: f64,
    pub scale: f64,
    /// Of the last copy; the ones between go evenly there.
    pub opacity: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShapeValues {
    pub item: ItemId,
    /// In the shape's own pixels, around its middle.
    pub path: Arc<Path>,
    /// From there to the layer.
    pub place: Affine,
    pub position: [f64; 2],
    pub corner_radius: f64,
    pub combine: Combine,
    pub fill: Option<Paint>,
    pub stroke: Option<(Paint, Pen)>,
    /// Where a gradient starts and ends, in shares of the shape's box from its middle.
    pub gradient: [[f64; 2]; 2],
    pub opacity: f64,
    pub offset: Option<Offset>,
    pub trim: Option<Trim>,
    pub repeat: Option<Repeat>,
}

impl Form {
    pub fn from_code(code: &str) -> Self {
        match code {
            "ellipse" => Self::Ellipse,
            "polygon" => Self::Polygon,
            "star" => Self::Star,
            "path" => Self::Path,
            _ => Self::Rectangle,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Rectangle => "rectangle",
            Self::Ellipse => "ellipse",
            Self::Polygon => "polygon",
            Self::Star => "star",
            Self::Path => "path",
        }
    }
}

/// The shapes of a vector layer or a mask that are on, bottom first. The parts of a mask without an outline are not
/// here.
pub fn shapes(eval: &Eval<'_>, holder: Thing, moment: Moment) -> Vec<ShapeValues> {
    outlines(eval, holder, moment, |i| i.enabled)
}

/// The same with the ones that are hidden.
pub fn all_shapes(eval: &Eval<'_>, holder: Thing, moment: Moment) -> Vec<ShapeValues> {
    outlines(eval, holder, moment, |_| true)
}

fn outlines(eval: &Eval<'_>, holder: Thing, moment: Moment, wanted: impl Fn(&Item) -> bool) -> Vec<ShapeValues> {
    let items = eval.project().items(holder).map_or(&[][..], |items| items.of(Family::Shape));
    let outlines = items.iter().filter(|i| i.kind.as_str() == "outline" && wanted(i));
    outlines.map(|i| read(i.id, &eval.values(Thing::Item(i.id), moment))).collect()
}

pub(crate) fn corners(values: &Values<'_>) -> usize {
    values.number("points").round().max(3.0) as usize
}

/// The outline a shape has now, in its own pixels. `corners` = of a polygon or star.
pub(crate) fn own_path(values: &Values<'_>, corners: usize) -> Arc<Path> {
    let size = values.pair("size");
    let made = match Form::from_code(&values.choice("form")) {
        Form::Path => {
            let Some(Value::Path(path)) = values.get("path") else { return Arc::default() };
            return path;
        }
        Form::Rectangle => rectangle(size),
        Form::Ellipse => ellipse(size),
        Form::Polygon => polygon(size, corners),
        Form::Star => star(size, corners, values.share("inner_radius")),
    };
    Arc::new(Path { contours: vec![made] })
}

pub(crate) fn read(item: ItemId, values: &Values<'_>) -> ShapeValues {
    let position = values.pair("position");
    let scale = values.pair("scale").map(|s| s / 100.0);
    let turn = values.number("rotation").to_radians();
    let place =
        Affine::translate(vec2(position)) * Affine::rotate(turn) * Affine::scale_non_uniform(scale[0], scale[1]);
    let is_ellipse = Form::from_code(&values.choice("form")) == Form::Ellipse;
    ShapeValues {
        item,
        path: own_path(values, corners(values)),
        place,
        position,
        corner_radius: if is_ellipse { 0.0 } else { values.number("corner_radius") },
        combine: Combine::from_code(&values.choice("combine")),
        fill: ink(values, "fill").map(|ink| Paint { ink, opacity: values.share("fill_opacity") }),
        stroke: ink(values, "stroke").map(|ink| (Paint { ink, opacity: 1.0 }, pen(values))),
        gradient: ["gradient_start", "gradient_end"].map(|end| values.pair(end).map(|n| n / 100.0)),
        opacity: values.share("opacity"),
        offset: values.is_on("offset_on").then(|| Offset {
            distance: values.number("offset_distance"),
            join: Join::from_code(&values.choice("offset_join")),
        }),
        trim: values.is_on("trim_on").then(|| {
            let shift = values.share("trim_shift");
            Trim { start: values.share("trim_start") + shift, end: values.share("trim_end") + shift }
        }),
        repeat: values.is_on("repeat_on").then(|| Repeat {
            copies: values.number("repeat_copies").round().max(0.0) as u32,
            position: values.pair("repeat_position"),
            rotation: values.number("repeat_rotation"),
            scale: values.share("repeat_scale"),
            opacity: values.share("repeat_opacity"),
        }),
    }
}

fn ink(values: &Values<'_>, what: &str) -> Option<InkKind> {
    let kind = values.choice(what);
    if &*kind == "color" {
        return Some(InkKind::Color(values.color(&format!("{what}_color"))));
    }
    let Some(Value::Gradient(gradient)) = values.get(&format!("{what}_gradient")) else { return None };
    match &*kind {
        "linear" => Some(InkKind::Linear(gradient)),
        "radial" => Some(InkKind::Radial(gradient)),
        _ => None,
    }
}

fn pen(values: &Values<'_>) -> Pen {
    let (dash, gap) = (values.number("dash"), values.number("dash_gap"));
    Pen {
        width: values.number("stroke_width"),
        side: Side::from_code(&values.choice("stroke_side")),
        join: Join::from_code(&values.choice("stroke_join")),
        cap: Cap::from_code(&values.choice("stroke_cap")),
        miter_limit: MITER_LIMIT,
        // Without a gap of its own it is as long as the dash.
        dash: (dash > 0.0).then_some([dash, if gap > 0.0 { gap } else { dash }]),
        dash_shift: values.number("dash_shift"),
    }
}

/// How many times bigger than the shape a copy may be, and how far away in pixels.
const LARGEST_COPY: f64 = 1e4;
const FARTHEST_COPY: f64 = 1e7;

impl ShapeValues {
    /// The outline on the layer, before other shapes, offset, trim and copies. This is the line the tools show.
    pub fn outline(&self) -> BezPath {
        let path = moved_path(&self.path, &self.place);
        if self.corner_radius <= 0.0 {
            return outline(&path);
        }
        let mut out = BezPath::new();
        // After the scale: a stretched shape keeps round corners.
        path.contours.iter().for_each(|c| rounded(c, self.corner_radius, &mut out));
        out
    }

    /// Where the copies lie, and how much they show. One when it is not repeated.
    pub(crate) fn copies(&self) -> Vec<(Affine, f64)> {
        let Some(repeat) = self.repeat else { return vec![(Affine::IDENTITY, 1.0)] };
        let middle = vec2(self.position);
        let step = Affine::translate(middle + vec2(repeat.position))
            * Affine::rotate(repeat.rotation.to_radians())
            * Affine::scale(repeat.scale)
            * Affine::translate(-middle);
        let last = f64::from(repeat.copies.saturating_sub(1)).max(1.0);
        // Copies that grow are soon bigger than anything can show; there they end.
        let is_near = |place: &Affine| {
            let [a, b, c, d, x, y] = place.as_coeffs();
            [a, b, c, d].iter().all(|n| n.abs() < LARGEST_COPY) && x.abs().max(y.abs()) < FARTHEST_COPY
        };
        let next = |place: &Affine| Some(*place * step).filter(is_near);
        let places = std::iter::successors(Some(Affine::IDENTITY), next);
        let opacity = |i: u32| 1.0 + (repeat.opacity - 1.0) * f64::from(i) / last;
        (0..repeat.copies).zip(places).map(|(i, place)| (place, opacity(i))).collect()
    }
}
