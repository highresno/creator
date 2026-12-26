use super::trace::LEAVE_OUT;
use super::{DefaultValue, ParamSpec, Shown, Unit};
use crate::ThingKind;

/// How the camera of a film moved.
pub static SURVEY: &[ParamSpec] = &[
    ParamSpec::picker(LEAVE_OUT, ThingKind::Mask),
    ParamSpec::number(SURVEY_LENGTH, 100.0).not_keyable().at_least(0.1).unit(Unit::Pixels).when(Shown::Measured),
    ParamSpec::new(SURVEYED, DefaultValue::NoSurvey).not_keyable().hidden(),
];

/// How far it is between the two points he has picked for it.
pub const SURVEY_LENGTH: &str = "survey_length";
/// Where the camera was, its lens, and the points.
pub const SURVEYED: &str = "survey";
