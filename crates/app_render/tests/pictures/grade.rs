//! Grade, held up against what its maths says, and what must hold for film: nothing flickers, and all the light of a log
//! film is there for it.

use crate::films::{Files, film};
use crate::scene::{SIZE, Scene, near};
use app_media::{Coding, Layout, Picture};
use app_project::{LayerId, Thing, Value};
use app_render::{Pixels, Tapped};

const LOG: &str = "slog3_sgamut3cine";

fn number(n: f64) -> Value {
    Value::Number(n)
}

/// A film where each texel has the grey that `of` gives, as the file has it.
fn greys(scene: &mut Scene, of: impl Fn(u32, u32) -> u8, profile: Option<&str>) -> LayerId {
    let texels = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)));
    let bytes = texels.flat_map(|(x, y)| [of(x, y), of(x, y), of(x, y), 255]).collect();
    let picture = Picture::from_planes(SIZE, Layout::Rgba8, Coding::default(), vec![bytes]).unwrap();
    let layer = film(scene, Files::of(picture), SIZE);
    let media = scene.store.project().layer(layer).unwrap().kind.media().unwrap();
    scene.edit(|e| {
        let item = e.media_item(media)?;
        item.color.picked = profile.map(Into::into);
        item.color.soft_highlights = profile.is_some();
        Ok(())
    });
    layer
}

fn apart(a: &Pixels, b: &Pixels) -> f32 {
    a.rgba.iter().zip(&b.rgba).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

#[test]
fn exposure_and_white_balance_are_about_light() {
    let mut scene = Scene::new();
    let layer = scene.solid([0.5, 0.5, 0.5, 1.0]);
    let grey = app_color::to_linear(app_color::Curve::Srgb, 0.5) as f32;
    scene.effect_with(
        layer,
        "grade",
        &[("exposure", number(2.0)), ("temperature", number(100.0)), ("tint", number(-40.0))],
    );
    near(scene.light().at(9, 9), [grey * 4.0 * 1.35, grey * 4.0 * 1.1, grey * 4.0 * 0.65, 1.0]);
}

#[test]
fn a_section_that_is_off_does_nothing() {
    let mut scene = Scene::new();
    let layer = scene.solid([0.7, 0.4, 0.2, 1.0]);
    let before = scene.light();
    let values = [
        ("light_on", "exposure"),
        ("color_on", "saturation"),
        ("mixer_on", "mix_luminance_orange"),
        ("wheels_on", "wheel_global_light"),
        ("detail_on", "grade_dehaze"),
        ("vignette_on", "vignette"),
    ];
    for (switch, value) in values {
        let effect = scene.effect_with(layer, "grade", &[(value, number(-60.0))]);
        assert!(apart(&before, &scene.light()) > 0.02, "{value} changes nothing");
        scene.set(effect, switch, Value::Bool(false));
        assert!(apart(&before, &scene.light()) < 1e-3, "{switch} leaves something");
        scene.turn_off(effect);
    }
}

/// What a texel becomes may only depend on what is close to it. A light that comes on elsewhere is what makes a filter
/// flicker that measures the whole picture.
#[test]
fn a_light_far_away_changes_nothing_here() {
    let values = [
        ("grade_highlights", number(-100.0)),
        ("grade_shadows", number(80.0)),
        ("grade_whites", number(60.0)),
        ("grade_blacks", number(-60.0)),
        ("grade_dehaze", number(50.0)),
    ];
    let at = |lamp: u8| {
        let mut scene = Scene::new();
        let layer = greys(&mut scene, |x, _| if x > 58 { lamp } else { (x * 4) as u8 }, None);
        scene.effect_with(layer, "grade", &values);
        let light = scene.light();
        [4, 14, 24].map(|x| light.at(x, 16))
    };
    for (dark, bright) in at(0).into_iter().zip(at(255)) {
        near(bright, dark);
    }
}

#[test]
fn wheels_leave_black_and_white_alone_and_go_the_way_they_are_pulled() {
    let mut scene = Scene::new();
    let layer = greys(&mut scene, |x, _| [0, 128, 255][x.min(2) as usize], None);
    scene.effect_with(layer, "grade", &[("wheel_global", Value::Pair([100.0, 0.0]))]);
    let light = scene.light();
    near(light.at(0, 9), [0.0, 0.0, 0.0, 1.0]);
    near(light.at(9, 9), [1.0; 4]);
    let [r, g, b, _] = light.at(1, 9);
    assert!(r > g + 0.05 && (g - b).abs() < 0.01, "to the right is red: {r} {g} {b}");
}

/// Soft highlights comes after Grade, so there is more than white to take back. A film without Grade looks as before.
#[test]
fn grade_has_all_the_light_of_a_log_film() {
    let of = |x: u32, _| (x * 4) as u8;
    let mut scene = Scene::new();
    let layer = greys(&mut scene, of, Some(LOG));
    let plain = scene.light();
    let grade = scene.effect_with(layer, "grade", &[]);
    assert!(apart(&plain, &scene.light()) < 0.003, "Grade at rest changes a log film");
    scene.set(grade, "exposure", number(-2.0));
    let darker = scene.light();
    let profile = app_color::profile(LOG).unwrap();
    for x in [20, 40, 50, 60] {
        let own = profile.to_linear([f64::from(x) * 4.0 / 255.0; 3]).map(|n| n / 4.0);
        let [wanted, ..] = app_color::soften_color(own);
        let [is, ..] = darker.at(x, 9);
        assert!((f64::from(is) - wanted).abs() < 0.006, "at {x}: {is} should be {wanted}");
    }
    scene.set(grade, "amount", number(0.0));
    assert!(apart(&plain, &scene.light()) < 0.003, "without any of it the film is as it was");
}

#[test]
fn what_is_empty_stays_empty_and_an_edge_does_not_glow() {
    let mut scene = Scene::new();
    let layer = scene.square(16.0, [0.5, 0.5, 0.5, 1.0]);
    let plain = scene.light();
    let values =
        [("grade_highlights", 100.0), ("grade_shadows", 100.0), ("grade_clarity", 100.0), ("grade_dehaze", 40.0)];
    scene.effect_with(layer, "grade", &values.map(|(key, n)| (key, number(n))));
    let graded = scene.light();
    let alpha = |p: &Pixels| p.rgba.iter().skip(3).step_by(4).copied().collect::<Vec<_>>();
    assert_eq!(alpha(&plain), alpha(&graded));
    // Even grey becomes one other even grey, also at the edge.
    near(graded.at(25, 9), graded.at(32, 16));
}

/// For the histogram and the pipettes: small, from the same drawing, and only of what is asked for.
#[test]
fn what_goes_in_and_comes_out_is_seen_and_what_is_lost_is_marked() {
    let mut scene = Scene::new();
    let layer = greys(&mut scene, |x, _| if x < 32 { 128 } else { 255 }, None);
    let Thing::Item(effect) = scene.effect_with(layer, "grade", &[("exposure", number(-1.0))]) else {
        panic!("not an effect")
    };
    let mut shot = scene.shot();
    shot.look.tapped = vec![Tapped { effect, before: true, clipped: [false; 2] }];
    let plain = scene.light_as(&shot);
    assert_eq!(plain, scene.light(), "looking changes nothing");
    let _ = scene.light_as(&shot);
    let seen = scene.renderer.seen_effects().unwrap();
    let [seen] = seen.as_slice() else { panic!("one was asked for") };
    let grey = app_color::to_linear(app_color::Curve::Srgb, 128.0 / 255.0);
    let half = (app_color::from_linear(grey / 2.0) * 255.0).round() as u8;
    assert!(seen.after.rgba[0].abs_diff(half) < 2 && seen.after.rgba[3] == 255, "{:?}", &seen.after.rgba[..4]);
    let before = seen.before.as_ref().unwrap();
    assert_eq!(before.edges, [0.0, 0.0, 64.0, 32.0]);
    near(before.light.at(2, 2), [grey as f32, grey as f32, grey as f32, 1.0]);

    scene.set(Thing::Item(effect), "exposure", number(1.0));
    shot.look.tapped = vec![Tapped { effect, before: false, clipped: [false, true] }];
    let marked = scene.light_as(&shot);
    let [r, g, ..] = marked.at(50, 9);
    assert!(r > 0.99 && g < 0.1, "white is red: {:?}", marked.at(50, 9));
    assert_eq!(marked.at(2, 9), scene.light().at(2, 9));
    assert!(scene.renderer.seen_effects().unwrap().is_empty(), "nobody asked");
}
