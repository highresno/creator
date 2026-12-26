//! Outlines: points and handles, what can be done to them, and what a vector layer looks like at a moment.
//!
//! Vector layers and masks hold the same shapes (`Family::Shape`) and use the same functions here; so does every tool
//! that touches a point. Curves stay curves as long as they can. Only adding, cutting and offsetting need short straight
//! lines; `tolerance` says how far those may be from the curve, in pixels of the layer.

mod area;
mod change;
mod contour;
mod edge;
mod form;
mod picture;
mod points;
mod round;
mod shape;
mod trim;

pub use area::{Combine, combine, grow, stroke_area};
pub use change::{
    Modifier, NewShape, add_part, add_shape, center_path, change_points, convert_to_path, set_form, set_modifier,
};
pub use contour::{bounds, is_straight, outline, outline_bounds, segment, segment_count, to_point};
pub use edge::{EdgePoint, soft_edge};
pub use form::{ellipse, polygon, rectangle, star};
pub use picture::{Repeated, ShapePicture, VectorPicture, vector_picture};
pub use points::{
    Near, Part, PointAt, PointHit, bend, flip, insert, is_corner, is_smooth, make_smooth, move_points, nearest,
    point_at, remove, reverse, set_closed, set_handle,
};
pub use round::rounded;
pub use shape::{Form, InkKind, Offset, Paint, Repeat, ShapeValues, Trim, all_shapes, shapes};
pub use trim::trimmed;
