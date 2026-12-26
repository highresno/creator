//! Grade: all that gives a picture its light and its colours, in one effect. It has so many values that they come in
//! sections, each with a switch of its own.

use super::effects::percent;
use super::{DefaultValue, ItemSpec, ParamSpec};
use crate::graph::Section;
use crate::{Name, ParamKey};

pub const GRADE: &str = "grade";
/// These two sections are not drawn as rows under each other.
pub const MIXER: &str = "mixer";
pub const WHEELS: &str = "wheels";
/// What the mixer changes, and for which colours. A value is called `mix_` and both.
pub const MIXED: [&[&str]; 2] =
    [&["hue", "saturation", "luminance"], &["red", "orange", "yellow", "green", "aqua", "blue", "purple", "magenta"]];

/// The sections an effect can have: their switch, and whether they are closed until he opens them.
/// Named in `app_labels` under `section.<key>`.
pub const SECTIONS: &[(&str, &str, bool)] = &[
    ("light", "light_on", false),
    ("color", "color_on", false),
    ("curve", "curve_on", true),
    (MIXER, "mixer_on", true),
    (WHEELS, "wheels_on", false),
    ("detail", "detail_on", true),
    ("vignette", "vignette_on", true),
];

/// As the sections he makes in a graph himself.
pub fn section(key: &str) -> Option<Section> {
    let (key, switch, closed) = SECTIONS.iter().find(|(k, ..)| *k == key)?;
    let name = Name::Word(format!("section.{key}").into());
    Some(Section { key: ParamKey::new(key), name, closed: *closed, switch: Some(ParamKey::new(switch)) })
}

/// From -100 to 100, and nothing in the middle.
const fn hundred(key: &'static str) -> ParamSpec {
    ParamSpec::number(key, 0.0).range(-100.0, 100.0).feel(0.5, 10.0, 0)
}

const fn switch(key: &'static str) -> ParamSpec {
    ParamSpec::switch(key, true)
}

const fn mix(key: &'static str) -> ParamSpec {
    hundred(key).in_section(MIXER)
}

const fn wheel(key: &'static str) -> ParamSpec {
    ParamSpec::new(key, DefaultValue::NoTint).range(-100.0, 100.0).feel(0.5, 10.0, 0).in_section(WHEELS)
}

/// A bright grey with a little blue, as haze in daylight is.
const HAZE: [f64; 4] = [0.8, 0.84, 0.88, 1.0];

pub(super) const EFFECT: ItemSpec = ItemSpec {
    key: GRADE,
    category: "color",
    params: &[
        switch("light_on").in_section("light"),
        ParamSpec::number("exposure", 0.0).range(-5.0, 5.0).feel(0.02, 0.5, 2).in_section("light"),
        hundred("contrast").in_section("light"),
        hundred("grade_highlights").in_section("light"),
        hundred("grade_shadows").in_section("light"),
        hundred("grade_whites").in_section("light"),
        hundred("grade_blacks").in_section("light"),
        switch("color_on").in_section("color"),
        hundred("temperature").in_section("color"),
        hundred("tint").in_section("color"),
        hundred("vibrance").in_section("color"),
        hundred("saturation").in_section("color"),
        switch("curve_on").in_section("curve"),
        ParamSpec::new("curves", DefaultValue::StraightCurves).in_section("curve"),
        switch("mixer_on").in_section(MIXER),
        mix("mix_hue_red"),
        mix("mix_hue_orange"),
        mix("mix_hue_yellow"),
        mix("mix_hue_green"),
        mix("mix_hue_aqua"),
        mix("mix_hue_blue"),
        mix("mix_hue_purple"),
        mix("mix_hue_magenta"),
        mix("mix_saturation_red"),
        mix("mix_saturation_orange"),
        mix("mix_saturation_yellow"),
        mix("mix_saturation_green"),
        mix("mix_saturation_aqua"),
        mix("mix_saturation_blue"),
        mix("mix_saturation_purple"),
        mix("mix_saturation_magenta"),
        mix("mix_luminance_red"),
        mix("mix_luminance_orange"),
        mix("mix_luminance_yellow"),
        mix("mix_luminance_green"),
        mix("mix_luminance_aqua"),
        mix("mix_luminance_blue"),
        mix("mix_luminance_purple"),
        mix("mix_luminance_magenta"),
        switch("wheels_on").in_section(WHEELS),
        wheel("wheel_shadows"),
        hundred("wheel_shadows_light").in_section(WHEELS),
        wheel("wheel_midtones"),
        hundred("wheel_midtones_light").in_section(WHEELS),
        wheel("wheel_highlights"),
        hundred("wheel_highlights_light").in_section(WHEELS),
        wheel("wheel_global"),
        hundred("wheel_global_light").in_section(WHEELS),
        percent("wheel_blending", 50.0, 0.0, 100.0).in_section(WHEELS),
        hundred("wheel_balance").in_section(WHEELS),
        switch("detail_on").in_section("detail"),
        hundred("grade_texture").in_section("detail"),
        hundred("grade_clarity").in_section("detail"),
        hundred("grade_dehaze").in_section("detail"),
        ParamSpec::color("haze_color", HAZE).in_section("detail"),
        switch("vignette_on").in_section("vignette"),
        hundred("vignette").in_section("vignette"),
        percent("vignette_midpoint", 50.0, 0.0, 100.0).in_section("vignette"),
        hundred("vignette_roundness").in_section("vignette"),
        percent("vignette_feather", 50.0, 0.0, 100.0).in_section("vignette"),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_has_its_switch_first_and_what_is_in_it_stands_together() {
        let mut left = SECTIONS.iter();
        let mut now = None;
        for spec in EFFECT.params {
            if spec.section != now {
                let (key, switch, _) = left.next().expect("a section is there twice, or is not in the list");
                assert_eq!((spec.section, &*spec.key), (Some(*key), *switch));
                assert!(section(key).is_some());
                now = spec.section;
            }
        }
        assert_eq!(left.next(), None);
    }

    #[test]
    fn the_mixer_has_every_colour_three_times() {
        let [what, colors] = MIXED;
        for key in what.iter().flat_map(|w| colors.iter().map(move |c| format!("mix_{w}_{c}"))) {
            assert!(EFFECT.params.iter().any(|p| p.key == key), "{key}");
        }
    }
}
