//! The ONE list of colour profiles, and the way from each of them to the space everything is worked out in: linear
//! light with the primaries of Rec.709, without limits. 1 is white, light above white is above 1.
//!
//! Panels, small pictures and the engine all read this list. The engine draws the same curves on the graphics card and
//! its tests hold them up against [`to_linear`].

mod curve;
mod main_color;
mod picked;

pub use curve::{Curve, from_linear, soften, soften_color, to_linear};
pub use main_color::{LabelTone, main_color};
pub use picked::{Channel, Model, Picked, STOPS, Written, hex, hue_color, with_lightness};

/// What kind of picture a profile is for. The menu has a line between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Finished pictures.
    Display,
    /// Finished pictures that are brighter than white.
    Hdr,
    /// Straight from a camera.
    Log,
}

/// How much of the brightness is red, green and blue in Rec.709. In the shaders: `light_of` in `light.wgsl`.
pub const BRIGHTNESS: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// How bright a colour is to the eye.
pub fn brightness(color: [f64; 3]) -> f64 {
    color.iter().zip(BRIGHTNESS).map(|(c, part)| c * part).sum()
}

/// Row by row.
pub type Matrix = [[f64; 3]; 3];

#[derive(Debug, PartialEq)]
pub struct Profile {
    /// Code name: it is in the project files. The words are in `app_labels` under `color_profile.`.
    pub code: &'static str,
    pub group: Group,
    pub curve: Curve,
    /// From its primaries to those of Rec.709.
    pub to_rec709: Matrix,
}

impl Profile {
    /// Has light above white, so it means something to soften it.
    pub fn is_bright(&self) -> bool {
        self.group != Group::Display
    }

    /// A colour as it is in the file, 0 to 1, as linear light.
    pub fn to_linear(&self, color: [f64; 3]) -> [f64; 3] {
        self.with_primaries(color.map(|x| to_linear(self.curve, x)))
    }

    fn with_primaries(&self, light: [f64; 3]) -> [f64; 3] {
        self.to_rec709.map(|row| row.iter().zip(light).map(|(a, b)| a * b).sum())
    }

    /// Light that has been through the curve, as the screen shows it, 0 to 1. For small pictures; the engine does this
    /// on the card.
    pub fn shown(&self, light: [f64; 3], soft: bool) -> [f64; 3] {
        let light = self.with_primaries(light);
        let light = if soft { soften_color(light) } else { light };
        light.map(|x| from_linear(x).clamp(0.0, 1.0))
    }
}

/// In the order of the menu. S-Log3 is the first of the logs: his camera is a Sony.
pub fn profiles() -> impl Iterator<Item = &'static Profile> {
    FINISHED.iter().chain(CAMERAS)
}

pub fn profile(code: &str) -> Option<&'static Profile> {
    profiles().find(|p| p.code == code)
}

/// What a file is taken for when it does not say.
pub fn usual(is_still: bool) -> &'static str {
    if is_still { "srgb" } else { "rec709" }
}

/// Where there is nothing to say about colours.
pub const PLAIN: &Profile = &new("rec709", Group::Display, Curve::Srgb, SAME);

const SAME: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const P3: Matrix = [[1.22494, -0.22494, 0.0], [-0.042057, 1.042057, 0.0], [-0.019638, -0.078636, 1.098274]];
const ADOBE_RGB: Matrix = [[1.398356, -0.398356, 0.0], [0.0, 1.0, 0.0], [0.0, -0.042929, 1.042929]];
/// Its white is that of paper (D50), brought to ours as ICC does it (Bradford).
const PROPHOTO: Matrix =
    [[2.034381, -0.727636, -0.306745], [-0.228826, 1.231743, -0.002917], [-0.008559, -0.153267, 1.161826]];
const REC2020: Matrix =
    [[1.660491, -0.587641, -0.07285], [-0.12455, 1.1329, -0.008349], [-0.018151, -0.100579, 1.11873]];

const fn new(code: &'static str, group: Group, curve: Curve, to_rec709: Matrix) -> Profile {
    Profile { code, group, curve, to_rec709 }
}

/// Of the cameras' own primaries.
const SLOG3_SGAMUT3CINE: Matrix =
    [[1.626947, -0.540139, -0.086809], [-0.178516, 1.417941, -0.239425], [-0.044436, -0.19592, 1.240356]];
const SLOG3_SGAMUT3: Matrix =
    [[1.877915, -0.794169, -0.083746], [-0.176807, 1.351, -0.174193], [-0.026201, -0.148422, 1.174623]];
const ARRI_LOGC3: Matrix =
    [[1.617524, -0.537286, -0.080238], [-0.070573, 1.334613, -0.26404], [-0.021102, -0.226954, 1.248056]];
const ARRI_LOGC4: Matrix =
    [[1.893123, -0.780882, -0.112242], [-0.2057, 1.340257, -0.134557], [-0.012706, -0.152185, 1.164891]];
const RED_LOG3G10: Matrix =
    [[1.981975, -0.900433, -0.081546], [-0.178143, 1.500469, -0.322324], [-0.101796, -0.535263, 1.63706]];
const BMD_FILM_GEN5: Matrix =
    [[1.568424, -0.522705, -0.045719], [-0.08636, 1.344948, -0.258561], [-0.052042, -0.249142, 1.300917]];
const CANON_CLOG3: Matrix =
    [[1.923861, -0.798761, -0.125101], [-0.204311, 1.495899, -0.291588], [-0.023685, -0.420127, 1.443812]];
const PANASONIC_VLOG: Matrix =
    [[1.806574, -0.695698, -0.110879], [-0.170089, 1.305955, -0.135865], [-0.025206, -0.154468, 1.179674]];
const DJI_DLOG: Matrix =
    [[1.674842, -0.579967, -0.094927], [-0.098125, 1.334046, -0.235877], [-0.041009, -0.243022, 1.283755]];

const FINISHED: &[Profile] = &[
    new("rec709", Group::Display, Curve::Srgb, SAME),
    new("srgb", Group::Display, Curve::Srgb, SAME),
    new("display_p3", Group::Display, Curve::Srgb, P3),
    new("rec2020", Group::Display, Curve::Srgb, REC2020),
    new("adobe_rgb", Group::Display, Curve::AdobeRgb, ADOBE_RGB),
    new("prophoto", Group::Display, Curve::ProPhoto, PROPHOTO),
    new("linear", Group::Display, Curve::Linear, SAME),
    new("rec2100_pq", Group::Hdr, Curve::Pq, REC2020),
    new("rec2100_hlg", Group::Hdr, Curve::Hlg, REC2020),
];

const CAMERAS: &[Profile] = &[
    new("slog3_sgamut3cine", Group::Log, Curve::SLog3, SLOG3_SGAMUT3CINE),
    new("slog3_sgamut3", Group::Log, Curve::SLog3, SLOG3_SGAMUT3),
    new("arri_logc3", Group::Log, Curve::LogC3, ARRI_LOGC3),
    new("arri_logc4", Group::Log, Curve::LogC4, ARRI_LOGC4),
    new("red_log3g10", Group::Log, Curve::Log3G10, RED_LOG3G10),
    new("bmd_film_gen5", Group::Log, Curve::BmdFilm5, BMD_FILM_GEN5),
    new("canon_clog3", Group::Log, Curve::CLog3, CANON_CLOG3),
    new("panasonic_vlog", Group::Log, Curve::VLog, PANASONIC_VLOG),
    new("dji_dlog", Group::Log, Curve::DLog, DJI_DLOG),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_and_grey_stay_without_a_tint() {
        for p in profiles() {
            for row in p.to_rec709 {
                assert!((row.iter().sum::<f64>() - 1.0).abs() < 3e-4, "{}", p.code);
            }
        }
    }

    #[test]
    fn a_finished_picture_comes_back_as_it_was() {
        let color = [0.2, 0.5, 0.9];
        for code in ["rec709", "srgb"] {
            let profile = profile(code).unwrap();
            let back = profile.shown(color.map(|x| to_linear(profile.curve, x)), false);
            assert!(back.iter().zip(color).all(|(a, b)| (a - b).abs() < 1e-9));
        }
    }

    #[test]
    fn a_code_name_is_there_once() {
        for p in profiles() {
            assert_eq!(profile(p.code), Some(p));
            assert_eq!(profiles().filter(|o| o.code == p.code).count(), 1);
        }
        assert!(profile(usual(true)).is_some() && profile(usual(false)).is_some());
    }
}
