//! Masks from every source, on a layer, on an effect and on an adjustment layer.

use crate::scene::{RED, Scene, near, sum};
use app_project::content::BrushStroke;
use app_project::{Family, LayerId, LayerKind, Thing, Value};

fn rectangle(scene: &mut Scene, mask: Thing, [x, y]: [f64; 2], size: [f64; 2]) -> Thing {
    let values = [("size", Value::Pair(size)), ("position", Value::Pair([x, y]))];
    Thing::Item(scene.shape(mask, "rectangle", &values))
}

/// White all over, and a mask on it that covers x 22 to 42, y 6 to 26.
fn masked() -> (Scene, LayerId, [Thing; 3]) {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (mask, user) = scene.mask_on(layer, None);
    let shape = rectangle(&mut scene, mask, [32.0, 16.0], [20.0, 20.0]);
    (scene, layer, [mask, user, shape])
}

#[test]
fn a_mask_cuts_the_layer_and_turns_inside_out() {
    let (mut scene, _, [_, user, _]) = masked();
    let is = scene.light();
    near(is.at(22, 16), [1.0; 4]);
    near(is.at(21, 16), [0.0; 4]);
    assert!((sum(&is) - 400.0).abs() < 0.1, "{}", sum(&is));
    scene.set(user, "mask_opacity", Value::Number(50.0));
    near(scene.light().at(30, 16), [0.5; 4]);
    scene.set(user, "mask_opacity", Value::Number(100.0));
    scene.set(user, "mask_invert", Value::Bool(true));
    near(scene.light().at(30, 16), [0.0; 4]);
    near(scene.light().at(5, 5), [1.0; 4]);
}

#[test]
fn a_mask_without_anything_in_it_does_not_cut() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    scene.mask_on(layer, None);
    near(scene.light().at(5, 5), [1.0; 4]);
}

#[test]
fn shapes_add_to_and_take_from_each_other() {
    for (combine, both, only_new, only_old) in
        [("add", 1.0, 1.0, 1.0), ("subtract", 0.0, 0.0, 1.0), ("intersect", 1.0, 0.0, 0.0), ("exclude", 0.0, 1.0, 1.0)]
    {
        let (mut scene, _, [mask, ..]) = masked();
        let new = rectangle(&mut scene, mask, [42.0, 16.0], [20.0, 20.0]);
        scene.set(new, "combine", Value::choice(combine));
        let is = scene.light();
        for (x, wanted) in [(37, both), (47, only_new), (27, only_old)] {
            assert!((is.at(x, 16)[3] - wanted).abs() < 0.01, "{combine} at {x}: {:?}", is.at(x, 16));
        }
    }
}

#[test]
fn one_that_only_takes_away_has_the_whole_layer_to_take_from() {
    let (mut scene, _, [_, _, shape]) = masked();
    scene.set(shape, "combine", Value::choice("subtract"));
    near(scene.light().at(5, 5), [1.0; 4]);
    near(scene.light().at(32, 16), [0.0; 4]);
}

#[test]
fn feather_is_soft_on_both_sides_and_expand_moves_the_edge() {
    let (mut scene, _, [_, user, _]) = masked();
    scene.set(user, "mask_feather", Value::Number(6.0));
    let is = scene.light();
    assert!((is.at(21, 16)[3] + is.at(22, 16)[3] - 1.0).abs() < 0.02, "half at the edge");
    assert!(is.at(18, 16)[3] > 0.01 && is.at(25, 16)[3] < 0.99);
    assert!((sum(&is) - 400.0).abs() < 3.0, "{}", sum(&is));
    scene.set(user, "mask_feather", Value::Number(0.0));
    for (by, inside, outside) in [(4.0, 18, 17), (-4.0, 26, 25)] {
        scene.set(user, "mask_expand", Value::Number(by));
        let is = scene.light();
        let (inside, outside) = (is.at(inside, 16)[3], is.at(outside, 16)[3]);
        assert!(inside > 0.97 && outside < 0.03, "{by}: {inside} {outside}");
    }
}

#[test]
fn a_very_soft_mask_reaches_as_far_as_it_should() {
    let (mut scene, _, [_, user, _]) = masked();
    scene.set(user, "mask_feather", Value::Number(90.0));
    let is = scene.light();
    let (middle, corner) = (is.at(32, 16)[3], is.at(1, 1)[3]);
    // A square of 20 softened with sigma 30.
    assert!((middle - 0.0683).abs() < 0.004, "{middle}");
    assert!(corner > 0.02 && corner < middle, "{corner}");
}

#[test]
fn a_mask_lies_in_the_comp_or_follows_a_layer() {
    for follows in [false, true] {
        let mut scene = Scene::new();
        let layer = scene.solid([1.0; 4]);
        let (mask, _) = scene.mask_on(layer, follows.then_some(layer));
        rectangle(&mut scene, mask, [8.0, 16.0], [8.0, 8.0]);
        scene.set(Thing::Layer(layer), "position", Value::Pair([42.0, 16.0]));
        let is = scene.light();
        near(is.at(18, 16), if follows { [1.0; 4] } else { [0.0; 4] });
        near(is.at(8, 16), [0.0; 4]);
    }
}

#[test]
fn a_mask_on_an_effect_limits_the_effect_and_cuts_nothing() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    scene.set(Thing::Layer(layer), "solid_size", Value::Pair([20.0, 32.0]));
    scene.set(Thing::Layer(layer), "anchor", Value::Pair([10.0, 16.0]));
    let blur = Thing::Item(scene.effect(layer, "gaussian_blur"));
    scene.set(blur, "clip", Value::Bool(false));
    scene.set(blur, "radius", Value::Number(9.0));
    let comp = scene.comp;
    let mask = Thing::Mask(scene.edit(|e| e.add_mask(comp, app_project::Name::Word("test".into()), None)));
    rectangle(&mut scene, mask, [32.0, 0.0], [64.0, 32.0]);
    scene.set(blur, "mask", Value::Ref(Some(mask)));
    let is = scene.light();
    assert!(is.at(20, 8)[3] > 0.1, "blurred above: {:?}", is.at(20, 8));
    near(is.at(20, 24), [0.0; 4]);
    near(is.at(22, 24), [1.0; 4]);
}

#[test]
fn a_gradient_fades_across_the_layer() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (mask, _) = scene.mask_on(layer, None);
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "gradient")));
    scene.set(part, "size", Value::Pair([40.0, 40.0]));
    scene.set(part, "position", Value::Pair([32.0, 16.0]));
    let is = scene.light();
    near(is.at(3, 5), [1.0; 4]);
    near(is.at(60, 5), [0.0; 4]);
    let half = is.at(32, 16)[3];
    assert!((half - 0.4875).abs() < 0.01, "{half}");
}

#[test]
fn a_mask_can_be_painted_and_erased() {
    let (mut scene, _, [mask, ..]) = masked();
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "strokes")));
    let stroke = |erase, points: [[f64; 3]; 2]| BrushStroke {
        erase,
        size: 6.0,
        hardness: 1.0,
        opacity: 1.0,
        flow: 1.0,
        color: RED,
        points: points.to_vec(),
    };
    scene.stroke(part, stroke(false, [[2.0, 16.0, 1.0], [30.0, 16.0, 1.0]]));
    scene.stroke(part, stroke(true, [[32.0, 0.0, 1.0], [32.0, 31.0, 1.0]]));
    let is = scene.light();
    near(is.at(10, 16), [1.0; 4]);
    near(is.at(10, 25), [0.0; 4]);
    near(is.at(38, 16), [1.0; 4]);
    // The eraser cuts the drawn shape too.
    near(is.at(32, 16), [0.0; 4]);
    scene.set(part, "opacity", Value::Number(50.0));
    near(scene.light().at(32, 16), [0.5; 4]);
    near(scene.light().at(10, 16), [0.5; 4]);
}

#[test]
fn another_layer_can_be_the_mask() {
    let mut scene = Scene::new();
    let shown = scene.solid(RED);
    let source = scene.solid([0.5, 0.5, 0.5, 1.0]);
    scene.set(Thing::Layer(source), "solid_size", Value::Pair([16.0, 16.0]));
    scene.set(Thing::Layer(source), "anchor", Value::Pair([8.0, 8.0]));
    // Hidden, and still a source.
    scene.edit(|e| {
        e.layer(source)?.muted = true;
        Ok(())
    });
    let (mask, _) = scene.mask_on(shown, None);
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "matte")));
    near(scene.light().at(5, 5), [1.0, 0.0, 0.0, 1.0]);
    scene.set(part, "layer", Value::Ref(Some(Thing::Layer(source))));
    near(scene.light().at(5, 5), [0.0; 4]);
    near(scene.light().at(32, 16), [1.0, 0.0, 0.0, 1.0]);
    scene.set(part, "matte_from", Value::choice("brightness"));
    near(scene.light().at(32, 16), [0.5, 0.0, 0.0, 0.5]);
}

#[test]
fn a_layer_that_is_its_own_mask_does_not_hang() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (mask, _) = scene.mask_on(layer, None);
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "matte")));
    scene.set(part, "layer", Value::Ref(Some(Thing::Layer(layer))));
    near(scene.light().at(5, 5), [1.0; 4]);
}

#[test]
fn a_mask_on_an_adjustment_layer_limits_what_it_changes() {
    let mut scene = Scene::new();
    let below = Thing::Layer(scene.solid([1.0; 4]));
    scene.set(below, "solid_size", Value::Pair([32.0, 32.0]));
    scene.set(below, "anchor", Value::Pair([0.0, 0.0]));
    scene.set(below, "position", Value::Pair([0.0, 0.0]));
    let id = scene.add(LayerKind::Adjustment);
    let (mask, _) = scene.mask_on(id, None);
    let blur = Thing::Item(scene.effect(id, "gaussian_blur"));
    scene.set(blur, "radius", Value::Number(9.0));
    rectangle(&mut scene, mask, [32.0, 32.0], [64.0, 32.0]);
    let is = scene.light();
    near(is.at(33, 4), [0.0; 4]);
    assert!(is.at(33, 28)[3] > 0.2, "{:?}", is.at(33, 28));
}

#[test]
fn a_blur_that_is_not_cut_softens_the_shape_of_an_adjustment_layer() {
    let mut scene = Scene::new();
    // Stripes, so that a blur is seen everywhere.
    scene.solid([0.0, 0.0, 0.0, 1.0]);
    for x in 0..8 {
        let stripe = Thing::Layer(scene.solid([1.0; 4]));
        scene.set(stripe, "solid_size", Value::Pair([4.0, 32.0]));
        scene.set(stripe, "anchor", Value::Pair([0.0, 0.0]));
        scene.set(stripe, "position", Value::Pair([f64::from(x) * 8.0, 0.0]));
    }
    let id = scene.add(LayerKind::Adjustment);
    let blur = Thing::Item(scene.effect(id, "gaussian_blur"));
    scene.set(blur, "radius", Value::Number(12.0));
    scene.set(Thing::Layer(id), "position", Value::Pair([32.0, 32.0]));
    near(scene.light().at(33, 14), [1.0; 4]);
    scene.set(blur, "clip", Value::Bool(false));
    let is = scene.light();
    assert!(is.at(33, 14)[0] < 0.95, "it should run out past its edge: {:?}", is.at(33, 14));
    near(is.at(33, 2), [1.0; 4]);
}

#[test]
fn half_a_shape_is_half_everywhere_also_where_its_copies_meet() {
    let (mut scene, _, [_, _, shape]) = masked();
    scene.set(shape, "opacity", Value::Number(50.0));
    scene.set(shape, "repeat_on", Value::Bool(true));
    scene.set(shape, "repeat_copies", Value::Number(2.0));
    scene.set(shape, "repeat_position", Value::Pair([5.0, 0.0]));
    for (combine, wanted) in [("add", 0.5), ("subtract", 0.5)] {
        scene.set(shape, "combine", Value::choice(combine));
        let is = scene.light();
        for x in [28, 32, 40] {
            assert!((is.at(x, 16)[3] - wanted).abs() < 0.01, "{combine} at {x}: {:?}", is.at(x, 16));
        }
    }
}

#[test]
fn a_frame_without_a_stroke_covers_nothing_but_a_mask_never_painted_is_no_limit() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (mask, _) = scene.mask_on(layer, None);
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "strokes")));
    near(scene.light().at(5, 5), [1.0; 4]);
    let points = vec![[0.0, 0.0, 1.0], [10.0, 0.0, 1.0]];
    let stroke = BrushStroke { erase: false, size: 8.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color: RED, points };
    scene.stroke(part, stroke);
    assert!(sum(&scene.light()) > 10.0);
    let at = app_project::Address::new(part, "drawing");
    let (now, start) = (app_time::Frame(5), app_time::Frame(0));
    scene.edit(|e| app_paint::new_drawing(e, &at, now, start, Default::default()));
    assert!(sum(&scene.light()) > 10.0);
    assert_eq!(sum(&scene.light_of(5.0)), 0.0);
}

#[test]
fn before_its_first_drawing_a_mask_shows_that_one() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (mask, _) = scene.mask_on(layer, None);
    let part = Thing::Item(scene.edit(|e| e.add_item(mask, Family::Shape, "strokes")));
    let points = vec![[0.0, 0.0, 1.0], [10.0, 0.0, 1.0]];
    let stroke = BrushStroke { erase: false, size: 8.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color: RED, points };
    let at = app_project::Address::new(part, "drawing");
    let (now, start) = (app_time::Frame(5), app_time::Frame(0));
    scene.edit(|e| app_paint::paint(e, &at, now, start, stroke, true));
    let first = sum(&scene.light_of(5.0));
    assert!(first > 10.0);
    assert!((sum(&scene.light_of(0.0)) - first).abs() < 1e-3);
}

#[test]
fn one_that_is_grown_or_shrunk_without_end_is_full_or_empty() {
    let (mut scene, _, [_, user, shape]) = masked();
    let began = std::time::Instant::now();
    for (by, all) in [(60.0, 1.0), (5_000.0, 1.0), (1e9, 1.0), (-60.0, 0.0), (-1e9, 0.0)] {
        scene.set(user, "mask_expand", Value::Number(by));
        let is = scene.light();
        for (x, y) in [(0, 0), (63, 31), (32, 16)] {
            assert!((is.at(x, y)[3] - all).abs() < 0.02, "{by} at {x}, {y}: {:?}", is.at(x, y));
        }
    }
    // One that lies outside comes in when it grows.
    scene.set(shape, "position", Value::Pair([-100.0, 16.0]));
    scene.set(user, "mask_expand", Value::Number(120.0));
    let is = scene.light();
    assert!(is.at(8, 16)[3] > 0.98 && is.at(50, 16)[3] < 0.02, "{:?} {:?}", is.at(8, 16), is.at(50, 16));
    assert!(began.elapsed().as_secs() < 60, "{:?}", began.elapsed());
}
