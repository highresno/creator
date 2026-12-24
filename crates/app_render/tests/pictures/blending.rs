//! Every blend mode against numbers worked out by hand from the prototype's formulas.

use crate::scene::Scene;
use app_project::{Thing, Value, schema::BLEND_MODES};

/// Below and above, as they are picked.
const PAIRS: [[[f64; 4]; 2]; 2] =
    [[[0.82, 0.3, 0.1, 1.0], [0.2, 0.6, 0.95, 1.0]], [[0.35, 0.55, 0.7, 1.0], [0.75, 0.4, 0.25, 1.0]]];

/// What is seen, for each of the pairs.
const WANTED: &[(&str, [[f32; 3]; 2])] = &[
    ("normal", [[0.200, 0.600, 0.950], [0.750, 0.400, 0.250]]),
    ("darken", [[0.200, 0.300, 0.100], [0.350, 0.400, 0.250]]),
    ("multiply", [[0.156, 0.165, 0.093], [0.254, 0.206, 0.163]]),
    ("color_burn", [[0.100, 0.000, 0.053], [0.133, 0.000, 0.000]]),
    ("linear_burn", [[0.020, 0.000, 0.050], [0.100, 0.000, 0.000]]),
    ("darker_color", [[0.820, 0.300, 0.100], [0.750, 0.400, 0.250]]),
    ("add", [[0.839, 0.659, 0.955], [0.811, 0.662, 0.735]]),
    ("lighten", [[0.820, 0.600, 0.950], [0.750, 0.550, 0.700]]),
    ("screen", [[0.827, 0.641, 0.951], [0.780, 0.635, 0.719]]),
    ("color_dodge", [[1.000, 0.750, 1.000], [1.000, 0.917, 0.933]]),
    ("lighter_color", [[0.200, 0.600, 0.950], [0.350, 0.550, 0.700]]),
    ("overlay", [[0.712, 0.360, 0.190], [0.525, 0.460, 0.550]]),
    ("soft_light", [[0.731, 0.350, 0.295], [0.471, 0.501, 0.595]]),
    ("hard_light", [[0.328, 0.440, 0.910], [0.675, 0.440, 0.350]]),
    ("linear_light", [[0.220, 0.500, 1.000], [0.850, 0.350, 0.200]]),
    ("vivid_light", [[0.550, 0.375, 1.000], [0.700, 0.438, 0.400]]),
    ("pin_light", [[0.400, 0.300, 0.900], [0.500, 0.550, 0.500]]),
    ("hard_mix", [[1.000, 0.000, 1.000], [1.000, 0.000, 0.000]]),
    ("difference", [[0.801, 0.532, 0.945], [0.681, 0.396, 0.663]]),
    ("exclusion", [[0.815, 0.622, 0.946], [0.747, 0.606, 0.704]]),
    ("subtract", [[0.801, 0.000, 0.000], [0.000, 0.396, 0.663]]),
    ("divide", [[1.000, 0.517, 0.108], [0.476, 1.000, 1.000]]),
    ("hue", [[0.069, 0.453, 0.789], [0.719, 0.474, 0.369]]),
    ("saturation", [[0.838, 0.296, 0.088], [0.278, 0.564, 0.778]]),
    ("color", [[0.056, 0.456, 0.806], [0.805, 0.455, 0.305]]),
    ("luminosity", [[0.964, 0.444, 0.244], [0.295, 0.495, 0.645]]),
];

#[test]
fn every_blend_mode_gives_what_the_prototype_gives() {
    let names: Vec<_> = WANTED.iter().map(|(mode, _)| *mode).collect();
    assert_eq!(names, BLEND_MODES);
    for (i, [below, above]) in PAIRS.into_iter().enumerate() {
        let mut scene = Scene::new();
        scene.solid(below);
        let top = Thing::Layer(scene.solid(above));
        for (mode, wanted) in WANTED {
            scene.set(top, "blend", Value::choice(mode));
            let is = scene.shown(1).at(5, 5);
            let far = is.iter().zip(wanted[i]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(far < 0.006, "{mode}: {is:?} should be {:?}", wanted[i]);
        }
    }
}

#[test]
fn where_only_one_of_the_two_is_it_is_seen_as_it_is() {
    for mode in BLEND_MODES {
        let mut scene = Scene::new();
        let below = Thing::Layer(scene.solid([0.8, 0.3, 0.1, 1.0]));
        scene.set(below, "solid_size", Value::Pair([20.0, 32.0]));
        let top = Thing::Layer(scene.solid([0.2, 0.6, 0.9, 1.0]));
        scene.set(top, "blend", Value::choice(mode));
        scene.set(top, "solid_size", Value::Pair([64.0, 16.0]));
        let is = scene.shown(1);
        let whole = |x, y| (0..64).filter(|i| is.at(*i, y)[3] > 0.5).count() == x;
        assert!(whole(64, 8) && whole(20, 24), "{mode}");
        let alone = is.at(60, 8);
        assert!((alone[0] - 0.2).abs() < 0.006 && (alone[2] - 0.9).abs() < 0.006, "{mode}: {alone:?}");
    }
}
