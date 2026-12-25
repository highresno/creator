/// How the numbers in a file stand for light. From the makers' own papers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Srgb,
    Linear,
    /// 563/256, as Adobe wrote it down.
    AdobeRgb,
    ProPhoto,
    /// Sony.
    SLog3,
    /// ARRI, at EI 800.
    LogC3,
    LogC4,
    /// RED.
    Log3G10,
    /// Blackmagic Design.
    BmdFilm5,
    /// Canon.
    CLog3,
    /// Panasonic.
    VLog,
    /// DJI.
    DLog,
    /// White is 203 nits (BT.2408).
    Pq,
    /// White is 75 % of the signal (BT.2408).
    Hlg,
}

/// The number in the file, 0 to 1, as light. White is 1.
pub fn to_linear(curve: Curve, x: f64) -> f64 {
    let ten = |x: f64| 10f64.powf(x);
    match curve {
        Curve::Srgb if x <= 0.04045 => x / 12.92,
        Curve::Srgb => ((x + 0.055) / 1.055).powf(2.4),
        Curve::Linear => x,
        Curve::AdobeRgb => x.max(0.0).powf(563.0 / 256.0),
        Curve::ProPhoto => x.max(0.0).powf(1.8),
        Curve::SLog3 if x >= 171.210_294_692_9 / 1023.0 => ten((x * 1023.0 - 420.0) / 261.5) * 0.19 - 0.01,
        Curve::SLog3 => (x * 1023.0 - 95.0) * 0.01125 / (171.210_294_692_9 - 95.0),
        Curve::LogC3 if x > 5.367655 * 0.010591 + 0.092809 => (ten((x - 0.385537) / 0.24719) - 0.052272) / 5.555556,
        Curve::LogC3 => (x - 0.092809) / 5.367655,
        Curve::LogC4 => log_c4(x),
        Curve::Log3G10 if x < 0.0 => x / 15.1927 - 0.01,
        Curve::Log3G10 => (ten(x / 0.224282) - 1.0) / 155.975327 - 0.01,
        Curve::BmdFilm5 if x < 0.005 * BMD_SLOPE + BMD_START => (x - BMD_START) / BMD_SLOPE,
        Curve::BmdFilm5 => ((x - 0.530_013_339_229_193_9) / 0.086_928_760_654_912_24).exp() - 0.005_494_072_432_257_808,
        Curve::CLog3 => 0.9 * c_log3(x),
        Curve::VLog if x < 0.181 => (x - 0.125) / 5.6,
        Curve::VLog => ten((x - 0.598206) / 0.241514) - 0.00873,
        Curve::DLog if x <= 0.14 => (x - 0.0929) / 6.025,
        Curve::DLog => (ten(3.89616 * x - 2.27752) - 0.0108) / 0.9892,
        Curve::Pq => {
            let v = x.max(0.0).powf(32.0 / 2523.0);
            ((v - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * v)).powf(16384.0 / 2610.0) * 10000.0 / 203.0
        }
        Curve::Hlg if x <= 0.5 => x * x / 3.0 / HLG_WHITE,
        Curve::Hlg => (((x - 0.559_910_73) / 0.178_832_77).exp() + 0.284_668_92) / 12.0 / HLG_WHITE,
    }
}

const BMD_SLOPE: f64 = 8.283_605_932_402_494;
const BMD_START: f64 = 0.092_465_753_424_657_53;
const HLG_WHITE: f64 = 0.264_962_56;

fn log_c4(x: f64) -> f64 {
    let a = (262_144.0 - 16.0) / 117.45;
    let (b, c) = ((1023.0 - 95.0) / 1023.0, 95.0 / 1023.0);
    if x < 0.0 {
        let s = 7.0 * std::f64::consts::LN_2 * 2f64.powf(7.0 - 14.0 * c / b) / (a * b);
        let t = (2f64.powf(14.0 * (-c / b) + 6.0) - 64.0) / a;
        return x * s + t;
    }
    (2f64.powf(14.0 * (x - c) / b + 6.0) - 64.0) / a
}

fn c_log3(x: f64) -> f64 {
    if x < 0.097465473 {
        -(10f64.powf((0.12783901 - x) / 0.36726845) - 1.0) / 14.98325
    } else if x <= 0.15277891 {
        (x - 0.12512219) / 1.9754798
    } else {
        (10f64.powf((x - 0.12240537) / 0.36726845) - 1.0) / 14.98325
    }
}

/// Light as the number a screen wants (sRGB).
pub fn from_linear(x: f64) -> f64 {
    match x {
        x if x <= 0.0 => 0.0,
        x if x <= 0.0031308 => x * 12.92,
        x => 1.055 * x.powf(1.0 / 2.4) - 0.055,
    }
}

/// Up to here light stays as it is.
const KNEE: f64 = 0.7;

/// Soft highlights: light above the knee bends towards white and never reaches it.
pub fn soften(x: f64) -> f64 {
    if x <= KNEE {
        return x;
    }
    let over = (x - KNEE) / (1.0 - KNEE);
    KNEE + (1.0 - KNEE) * over / (over + 1.0)
}

/// A colour gets softer as a whole, after its brightest part, so it keeps its hue.
pub fn soften_color(light: [f64; 3]) -> [f64; 3] {
    let most = light.into_iter().fold(KNEE, f64::max);
    light.map(|x| x * soften(most) / most)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Curve; 14] = [
        Curve::Srgb,
        Curve::Linear,
        Curve::AdobeRgb,
        Curve::ProPhoto,
        Curve::SLog3,
        Curve::LogC3,
        Curve::LogC4,
        Curve::Log3G10,
        Curve::BmdFilm5,
        Curve::CLog3,
        Curve::VLog,
        Curve::DLog,
        Curve::Pq,
        Curve::Hlg,
    ];

    /// Where the makers say that a grey card of 18 % lies in the file.
    #[test]
    fn grey_is_where_the_makers_say() {
        for (curve, code) in [
            (Curve::SLog3, 420.0 / 1023.0),
            (Curve::LogC3, 0.391),
            (Curve::LogC4, 0.2784),
            (Curve::Log3G10, 1.0 / 3.0),
            (Curve::BmdFilm5, 0.3836),
            (Curve::CLog3, 0.343),
            (Curve::VLog, 0.4233),
            (Curve::DLog, 0.3988),
        ] {
            let light = to_linear(curve, code);
            assert!((light - 0.18).abs() < 0.0015, "{curve:?}: {light}");
        }
        assert!((to_linear(Curve::Hlg, 0.75) - 1.0).abs() < 1e-4);
        assert!((to_linear(Curve::Pq, 0.5807) - 1.0).abs() < 2e-3);
    }

    #[test]
    fn more_in_the_file_is_never_less_light() {
        for curve in ALL {
            let light: Vec<f64> = (-50..=1050).map(|n| to_linear(curve, f64::from(n) / 1000.0)).collect();
            assert!(light.windows(2).all(|w| w[0] <= w[1] + 1e-3), "{curve:?}");
            assert!(light.iter().all(|x| x.is_finite()), "{curve:?}");
        }
    }

    #[test]
    fn soft_light_never_gets_to_white() {
        assert_eq!(soften(0.5), 0.5);
        assert!(soften(1.0) > 0.7 && soften(1.0) < soften(8.0) && soften(1e9) <= 1.0);
    }
}
