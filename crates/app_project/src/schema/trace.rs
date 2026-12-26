use super::{DefaultValue, ParamSpec};
use crate::ThingKind;

/// What follows something flat through a film.
pub static TRACE: &[ParamSpec] = &[
    ParamSpec::choice(MOTION, &["auto", "place", "turn", "skew", "perspective"], "auto").setting(),
    ParamSpec::picker(LEAVE_OUT, ThingKind::Mask),
    ParamSpec::new(TRACED, DefaultValue::NoTrace).not_keyable().hidden(),
];

/// How freely it may move: only from place to place, turned and grown too, leaning too, or as anything flat in a room.
pub const MOTION: &str = "trace_motion";
/// What this mask covers is not looked at. The mask may have a movement of its own.
pub const LEAVE_OUT: &str = "trace_leave_out";
/// Where it lies in each frame.
pub const TRACED: &str = "trace";
/// All there is to say of an area that is followed.
pub(crate) const OF_AN_AREA: &[&str] =
    &["form", "path", "size", "points", "inner_radius", "corner_radius", "position", "scale", "rotation"];
/// The kind of a part: one place he has picked himself.
pub const SPOT: &str = "spot";
