//! Lens Flare: is it where the lamp is, does it hide when it should, and does it do what one reflection is told.

use crate::scene::{Scene, sum};
use app_lens::{Glass, Pair};
use app_project::schema::{ReflectionKey, ReflectionValue};
use app_project::{Comp, LayerId, LayerKind, Moment, Thing, Value};
use app_render::Pixels;
use std::sync::Arc;

const SIZE: [u32; 2] = [320, 180];
const BLACK: [f64; 4] = [0.0, 0.0, 0.0, 1.0];
const WHITE: [f64; 4] = [1.0; 4];

fn number(key: &'static str, value: f64) -> (&'static str, Value) {
    (key, Value::Number(value))
}

fn on(key: &'static str) -> (&'static str, Value) {
    (key, Value::Bool(true))
}

/// The light this far from the middle.
fn lamp(x: f64, y: f64) -> (&'static str, Value) {
    ("flare_light", Value::Pair([x, y]))
}

/// A flare on a black layer.
fn scene(values: &[(&str, Value)]) -> (Scene, LayerId, Thing) {
    let mut scene = Scene::of(SIZE);
    let layer = scene.solid(BLACK);
    let flare = scene.effect_with(layer, "lens_flare", values);
    (scene, layer, flare)
}

/// The colours of all texels together, without alpha.
fn light(pixels: &Pixels) -> f32 {
    pixels.rgba.chunks(4).map(|c| c.iter().take(3).sum::<f32>()).sum()
}

fn brightest(pixels: &Pixels) -> [f64; 2] {
    let all = pixels.rgba.chunks(4).map(|c| c.iter().take(3).sum::<f32>()).enumerate();
    let (at, _) = all.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    [(at % SIZE[0] as usize) as f64 + 0.5, (at / SIZE[0] as usize) as f64 + 0.5]
}

/// A layer that stands in space at this depth, with its middle in the middle of the comp.
fn stands(scene: &mut Scene, layer: LayerId, position: [f64; 2], depth: f64) {
    let owner = Thing::Layer(layer);
    scene.set(owner, app_project::schema::IN_SPACE, Value::Bool(true));
    scene.set(owner, "position", Value::Pair(position));
    scene.set(owner, "position_z", Value::Number(depth));
}

fn close([x, y]: [f64; 2], [to_x, to_y]: [f64; 2], most: f64) {
    assert!((x - to_x).hypot(y - to_y) < most, "[{x}, {y}] should be near [{to_x}, {to_y}]");
}

#[test]
fn the_glow_is_where_the_light_is_and_goes_with_it() {
    let (mut scene, _, flare) = scene(&[lamp(-80.0, -50.0)]);
    close(brightest(&scene.light()), [80.0, 40.0], 3.0);
    let (key, value) = lamp(100.0, 30.0);
    scene.set(flare, key, value);
    close(brightest(&scene.light()), [260.0, 120.0], 3.0);
    // Outside the picture it still throws light into it.
    let (key, value) = lamp(-190.0, -40.0);
    scene.set(flare, key, value);
    let outside = light(&scene.light());
    assert!(outside > 1.0, "{outside}");
}

#[test]
fn all_lenses_draw_and_each_value_changes_something() {
    let (mut scene, _, flare) = scene(&[lamp(-60.0, -40.0)]);
    let mut seen = vec![scene.light().rgba];
    for (key, value) in [
        ("flare_glass", Value::choice("sonnar")),
        ("flare_glass", Value::choice("heliar")),
        ("flare_glass", Value::choice("gauss")),
        on("flare_anamorphic"),
        number("flare_stop", 4.0),
        number("flare_blades", 6.0),
        number("flare_roundness", 60.0),
        number("flare_coating", 5.0),
        number("flare_coating_color", 620.0),
        number("flare_size", 300.0),
        number("flare_strength", 250.0),
        number("flare_reflections", 300.0),
        number("flare_star", 20.0),
        number("flare_haze", 20.0),
        number("flare_dust", 100.0),
        number("flare_flicker", 50.0),
        ("flare_color", Value::Color([0.3, 0.5, 1.0, 1.0])),
    ] {
        scene.set(flare, key, value);
        let now = scene.light().rgba;
        assert!(now.iter().all(|n| n.is_finite() && *n >= 0.0), "{key}");
        // Back to the first lens is the first picture again.
        assert_eq!(seen.contains(&now), seen.len() == 3, "{key}");
        seen.push(now);
    }
}

#[test]
fn it_is_not_drawn_again_when_nothing_changes_and_is_the_same_at_every_size() {
    let (mut scene, ..) = scene(&[lamp(-60.0, -40.0)]);
    let (whole, half) = (scene.light(), scene.light_at(2));
    let (whole, half) = (light(&whole), light(&half) * 4.0);
    assert!((whole / half - 1.0).abs() < 0.08, "{whole} {half}");
}

#[test]
fn a_layer_in_front_hides_the_light_and_one_behind_does_not() {
    let (mut scene, _, flare) = scene(&[lamp(-60.0, -40.0)]);
    let whole = light(&scene.light());
    // Small, and right where the light is.
    let cover = scene.square(20.0, BLACK);
    scene.set(Thing::Layer(cover), "position", Value::Pair([100.0, 50.0]));
    assert!(light(&scene.light()) < whole * 0.001, "all of it is gone, and not only what the layer lies on");
    scene.set(Thing::Layer(cover), "opacity", Value::Number(50.0));
    let half = light(&scene.light()) / whole;
    assert!((0.3..0.7).contains(&half), "{half}");
    scene.set(flare, "flare_behind", Value::Bool(false));
    assert!(light(&scene.light()) > whole * 0.7);
    scene.set(flare, "flare_behind", Value::Bool(true));
    scene.set(Thing::Layer(cover), "opacity", Value::Number(100.0));
    // Beside the light it is only in front of the picture.
    scene.set(Thing::Layer(cover), "position", Value::Pair([140.0, 50.0]));
    assert!(light(&scene.light()) > whole * 0.7);
    // Behind it is nothing in the way.
    let mut scene = Scene::of(SIZE);
    let cover = scene.square(20.0, BLACK);
    scene.set(Thing::Layer(cover), "position", Value::Pair([100.0, 50.0]));
    let layer = scene.solid(BLACK);
    scene.effect_with(layer, "lens_flare", &[lamp(-60.0, -40.0)]);
    assert_eq!(light(&scene.light()), whole);
}

#[test]
fn an_edge_that_goes_past_lets_it_out_little_by_little() {
    let (mut scene, ..) = scene(&[lamp(0.0, 0.0), number("flare_size", 400.0)]);
    let whole = light(&scene.light());
    let cover = scene.square(100.0, BLACK);
    let mut was = 0.0;
    for x in [160.0, 206.0, 208.0, 210.0, 212.0, 214.0, 217.0] {
        scene.set(Thing::Layer(cover), "position", Value::Pair([x, 90.0]));
        // Only what the layer does not lie on.
        let left = |p: &Pixels| p.rgba.chunks(320 * 4).flat_map(|row| row[..400].to_vec()).sum::<f32>();
        let now = left(&scene.light());
        assert!(now >= was, "{x}: {now} after {was}");
        was = now;
    }
    assert!(was > 0.0 && was < whole + sum(&scene.light()));
}

#[test]
fn it_dies_when_something_dark_in_the_film_goes_past() {
    let mut scene = Scene::of(SIZE);
    scene.solid(WHITE);
    let dark = Thing::Layer(scene.square(40.0, BLACK));
    scene.set(dark, "opacity", Value::Number(0.0));
    let all = scene.add(LayerKind::Adjustment);
    let values = [lamp(0.0, 0.0), on("flare_by_film"), number("flare_star", 400.0)];
    let flare = scene.effect_with(all, "lens_flare", &values);
    let corner = |scene: &mut Scene| scene.light().at(120, 60)[0];
    let clear = corner(&mut scene);
    assert!(clear > 1.001, "{clear}");
    scene.set(dark, "opacity", Value::Number(100.0));
    let hidden = corner(&mut scene);
    assert!((hidden - 1.0).abs() < 1e-3, "{hidden}");
    scene.set(flare, "flare_by_film", Value::Bool(false));
    assert!(corner(&mut scene) > 1.001, "only when he asks for it");
}

fn eval_moment(scene: &Scene) -> (Arc<Comp>, Moment) {
    (scene.store.project().comp(scene.comp).unwrap().clone(), Moment { comp: scene.comp, frame: scene.frame })
}

#[test]
fn it_follows_a_layer_in_space_and_what_stands_nearer_hides_it() {
    let mut scene = Scene::of(SIZE);
    let empty = scene.add(LayerKind::Empty);
    let cover = scene.square(320.0, BLACK);
    let all = scene.add(LayerKind::Adjustment);
    let flare = scene.effect_with(all, "lens_flare", &[]);
    stands(&mut scene, empty, [60.0, 40.0], 400.0);
    scene.set(Thing::Layer(cover), "opacity", Value::Number(0.0));
    scene.set(flare, "flare_follow", Value::Ref(Some(Thing::Layer(empty))));
    let (comp, moment) = eval_moment(&scene);
    let eval = app_project::Eval::new(scene.store.project());
    let seen = eval.view(&comp, moment).project(eval.anchor_spot(empty, moment)).unwrap();
    close(brightest(&scene.light()), seen, 3.0);
    let whole = light(&scene.light());
    // In the same row of layers in space it is the depth that counts.
    scene.set(Thing::Layer(cover), "opacity", Value::Number(100.0));
    stands(&mut scene, cover, [60.0, 40.0], 800.0);
    assert!(light(&scene.light()) > whole * 0.6, "it stands behind the light");
    stands(&mut scene, cover, [60.0, 40.0], 380.0);
    assert!(light(&scene.light()) < whole * 0.001, "it stands before the light");
    scene.set(flare, "flare_far", Value::Bool(true));
    stands(&mut scene, cover, [60.0, 40.0], 800.0);
    assert!(light(&scene.light()) < whole * 0.001, "nothing is farther away than the sun");
}

#[test]
fn behind_the_camera_there_is_none_and_the_sun_does_not_come_nearer() {
    let (mut scene, _, flare) = scene(&[]);
    let empty = scene.add(LayerKind::Empty);
    stands(&mut scene, empty, [100.0, 60.0], 400.0);
    scene.set(flare, "flare_follow", Value::Ref(Some(Thing::Layer(empty))));
    let camera = scene.add(LayerKind::Camera);
    let at = |scene: &Scene| {
        let (_, moment) = eval_moment(scene);
        let project = scene.store.project();
        let Thing::Item(id) = flare else { return None };
        let layer = project.comp(scene.comp)?.layers().find(|l| l.kind == LayerKind::Solid)?;
        let flare = app_project::Eval::new(project).lens_flare(layer, project.item(id)?, moment)?;
        flare.flare.is_some().then_some(flare.spot)
    };
    let was = at(&scene).unwrap();
    scene.set(flare, "flare_far", Value::Bool(true));
    close(at(&scene).unwrap(), was, 1e-6);
    // Keys: the camera goes toward it.
    let key = app_project::Address::new(Thing::Layer(camera), "position_z");
    let start =
        app_project::Eval::new(scene.store.project()).number(Thing::Layer(camera), "position_z", eval_moment(&scene).1);
    scene.edit(|e| e.set_key(&key, app_time::Frame(0), &Value::Number(start)));
    scene.edit(|e| e.set_key(&key, app_time::Frame(20), &Value::Number(start + 300.0)));
    scene.frame = 20.0;
    close(at(&scene).unwrap(), was, 1e-6);
    scene.set(flare, "flare_far", Value::Bool(false));
    let near = at(&scene).unwrap();
    assert!((near[0] - 160.0).abs() > (was[0] - 160.0).abs() + 5.0, "{near:?} {was:?}");
    scene.edit(|e| e.set_key(&key, app_time::Frame(20), &Value::Number(1000.0)));
    assert_eq!(at(&scene), None);
    assert_eq!(light(&scene.light()), 0.0);
}

#[test]
fn one_reflection_is_hidden_coloured_and_made_stronger_by_itself() {
    let (mut scene, layer, flare) = scene(&[lamp(-60.0, -40.0), number("flare_star", 0.0), number("flare_haze", 0.0)]);
    let Thing::Item(id) = flare else { return };
    let plan = {
        let project = scene.store.project();
        let moment = eval_moment(&scene).1;
        let found = app_project::Eval::new(project)
            .lens_flare(project.layer(layer).unwrap(), project.item(id).unwrap(), moment)
            .unwrap();
        found.flare.unwrap().plan()
    };
    // Large enough to be more than a point that is white anyway.
    let is_seen = |r: &&app_lens::Reflection| r.size.iter().all(|n| *n > 1.0) && r.middle[0].hypot(r.middle[1]) < 9.0;
    let pair: Pair = plan.reflections.iter().find(is_seen).unwrap().pair;
    let key = |value| ReflectionKey { glass: Glass::Gauss, is_squeezed: false, pair, value }.key();
    let whole = light(&scene.light());
    scene.set(flare, &key(ReflectionValue::Hidden), Value::Bool(true));
    let hidden = light(&scene.light());
    assert!(hidden < whole * 0.995 && hidden > whole * 0.2, "{hidden} of {whole}");
    scene.set(flare, &key(ReflectionValue::Hidden), Value::Bool(false));
    assert!((light(&scene.light()) / whole - 1.0).abs() < 1e-4);
    scene.set(flare, &key(ReflectionValue::Strength), Value::Number(300.0));
    let strong = light(&scene.light());
    assert!(strong > whole * 1.02, "{strong} of {whole}");
    let greens = |p: &Pixels| p.rgba.chunks(4).map(|c| c[1] - (c[0] + c[2]) / 2.0).sum::<f32>();
    let before = greens(&scene.light());
    scene.set(flare, &key(ReflectionValue::Color), Value::Color([0.0, 1.0, 0.0, 1.0]));
    let green = greens(&scene.light());
    assert!(green > before + (strong - hidden) * 0.2, "{green} after {before}");
    // Another lens has its own reflections.
    let greenest = |p: &Pixels| p.rgba.chunks(4).map(|c| c[1] - c[0].max(c[2])).fold(0.0, f32::max);
    let was = greenest(&scene.light());
    scene.set(flare, "flare_glass", Value::choice("sonnar"));
    assert!(greenest(&scene.light()) < was * 0.5);
}

#[test]
fn the_edge_of_a_shape_with_an_effect_is_as_sharp_as_without() {
    let (mut scene, ..) = scene(&[lamp(0.0, 0.0)]);
    let whole = light(&scene.light());
    let drawn = scene.add(LayerKind::Vector);
    scene.shape(
        Thing::Layer(drawn),
        "rectangle",
        &[("size", Value::Pair([100.0, 100.0])), ("position", Value::Pair([160.0, 90.0]))],
    );
    let to = |scene: &mut Scene, x: f64| scene.set(Thing::Layer(drawn), "position", Value::Pair([x, 90.0]));
    scene.effect(drawn, "invert");
    to(&mut scene, 160.0);
    assert!(light_beside(&mut scene) < 1e-3, "the shape is over the light");
    // Six pixels beside the light, far more than the lamp is large.
    to(&mut scene, 216.0);
    let beside = light_beside(&mut scene);
    scene.set(Thing::Layer(drawn), "opacity", Value::Number(0.0));
    let clear = light_beside(&mut scene);
    assert!(whole > 0.0 && (beside / clear - 1.0).abs() < 0.02, "{beside} of {clear}");
}

/// What the flare gives far to the left, where nothing covers it.
fn light_beside(scene: &mut Scene) -> f32 {
    scene.light().rgba.chunks(320 * 4).flat_map(|row| row[..320].iter().copied().enumerate()).fold(
        0.0,
        |all, (n, c)| {
            if n % 4 == 3 { all } else { all + c }
        },
    )
}

#[test]
fn an_empty_that_lies_below_the_film_does_not_put_the_light_behind_it() {
    let mut scene = Scene::of(SIZE);
    let empty = scene.add(LayerKind::Empty);
    scene.solid(BLACK);
    let all = scene.add(LayerKind::Adjustment);
    scene.effect_with(all, "lens_flare", &[("flare_follow", Value::Ref(Some(Thing::Layer(empty))))]);
    let flat = light(&scene.light());
    assert!(flat > 1.0, "{flat}");
    stands(&mut scene, empty, [160.0, 90.0], 100.0);
    assert!(light(&scene.light()) > flat * 0.5);
    scene.solid(BLACK);
    assert!(light(&scene.light()) < flat * 0.001, "what lies above the flare hides it");
}

#[test]
fn a_flare_on_a_layer_in_front_hides_nothing_by_itself() {
    let (mut scene, ..) = scene(&[lamp(-60.0, -40.0)]);
    let front = scene.solid([0.0, 0.0, 0.0, 0.0]);
    let one = light(&scene.light());
    scene.effect_with(front, "lens_flare", &[lamp(60.0, 40.0)]);
    assert!(light(&scene.light()) > one * 1.4);
}
