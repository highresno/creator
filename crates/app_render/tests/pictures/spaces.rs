//! Layers in space: the camera decides how large they are and what lies in front.

use crate::scene::{RED, Scene, near, sum};
use app_project::content::BrushStroke;
use app_project::{Eval, Family, LayerId, LayerKind, Moment, Name, Thing, Value};
use app_render::{FreeLook, Shot};
use app_time::{Fps, Frame};

const BLUE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
const GREEN: [f64; 4] = [0.0, 1.0, 0.0, 1.0];
/// How far away a thing has its own size on the small comp.
const OWN_SIZE: f64 = 64.0 * 50.0 / 36.0;

fn place(scene: &mut Scene, layer: LayerId, values: &[(&str, f64)]) {
    scene.set(Thing::Layer(layer), "three_d", Value::Bool(true));
    for (param, value) in values {
        scene.set(Thing::Layer(layer), param, Value::Number(*value));
    }
}

/// A square in space.
fn sheet(scene: &mut Scene, side: f64, color: [f64; 4], values: &[(&str, f64)]) -> LayerId {
    let layer = scene.square(side, color);
    place(scene, layer, values);
    layer
}

fn camera(scene: &mut Scene, values: &[(&str, f64)]) -> Thing {
    let camera = Thing::Layer(scene.add(LayerKind::Camera));
    for (param, value) in values {
        scene.set(camera, param, Value::Number(*value));
    }
    camera
}

#[test]
fn nothing_moves_by_a_hair_when_layers_begin_to_stand_in_space() {
    let mut scene = Scene::new();
    let solid = scene.square(14.0, [0.9, 0.4, 0.2, 1.0]);
    scene.set(Thing::Layer(solid), "rotation", Value::Number(33.0));
    scene.effect_with(solid, "gaussian_blur", &[("radius", Value::Number(3.0))]);
    let vector = scene.add(LayerKind::Vector);
    scene.shape(Thing::Layer(vector), "ellipse", &[("size", Value::Pair([20.0, 9.0]))]);
    scene.set(Thing::Layer(vector), "blend", Value::choice("screen"));
    let paint = scene.add(LayerKind::Paint);
    let points = vec![[5.0, 5.0, 1.0], [40.0, 25.0, 1.0]];
    let stroke = BrushStroke { erase: false, size: 4.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color: RED, points };
    scene.stroke(Thing::Layer(paint), stroke);
    let flat = scene.light();
    for layer in [solid, vector, paint] {
        place(&mut scene, layer, &[]);
    }
    assert_eq!(scene.light().rgba, flat.rgba);
    camera(&mut scene, &[]);
    assert_eq!(scene.light().rgba, flat.rgba, "a new camera stands where everything looks as it did");
}

#[test]
fn twice_as_far_away_is_half_as_large_and_behind_the_camera_is_nothing() {
    let mut scene = Scene::new();
    let square = sheet(&mut scene, 16.0, RED, &[("position_z", OWN_SIZE)]);
    let is = scene.light();
    assert!((sum(&is) - 64.0).abs() < 0.1, "{}", sum(&is));
    near(is.at(28, 12), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(27, 12), [0.0; 4]);
    place(&mut scene, square, &[("position_z", -2.0 * OWN_SIZE)]);
    assert_eq!(sum(&scene.light()), 0.0);
}

#[test]
fn the_nearest_lies_on_top_until_a_flat_layer_divides_them() {
    let mut scene = Scene::new();
    sheet(&mut scene, 12.0, RED, &[("position_z", -20.0)]);
    let flat = scene.square(6.0, GREEN);
    scene.set(Thing::Layer(flat), "opacity", Value::Number(0.0));
    sheet(&mut scene, 12.0, BLUE, &[("position_z", 20.0)]);
    near(scene.light().at(32, 16), [0.0, 0.0, 1.0, 1.0]);
    place(&mut scene, flat, &[]);
    near(scene.light().at(32, 16), [1.0, 0.0, 0.0, 1.0]);
    // Seen from the other side it is the other way round.
    camera(&mut scene, &[("position_z", OWN_SIZE), ("rotation_y", 180.0)]);
    near(scene.light().at(32, 16), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn an_empty_and_a_layer_that_is_not_seen_do_not_divide() {
    let mut scene = Scene::new();
    sheet(&mut scene, 12.0, RED, &[("position_z", -20.0)]);
    scene.add(LayerKind::Empty);
    sheet(&mut scene, 12.0, BLUE, &[("position_z", 20.0)]);
    near(scene.light().at(32, 16), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn layers_that_go_through_each_other_are_cut_where_they_meet() {
    let mut scene = Scene::new();
    sheet(&mut scene, 24.0, RED, &[("rotation_y", 45.0)]);
    let other = sheet(&mut scene, 24.0, BLUE, &[("rotation_y", -45.0)]);
    let is = scene.light();
    // Turned to the right, its right side comes nearer.
    near(is.at(36, 16), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(28, 16), [0.0, 0.0, 1.0, 1.0]);
    // Another blend mode is still blended with what lies behind it, on both sides of the cut.
    scene.set(Thing::Layer(other), "blend", Value::choice("add"));
    let is = scene.light();
    near(is.at(28, 16), [1.0, 0.0, 1.0, 1.0]);
    near(is.at(36, 16), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_cut_leaves_no_seam_in_a_layer_that_is_seen_through() {
    let mut scene = Scene::new();
    sheet(&mut scene, 24.0, [1.0; 4], &[("opacity", 50.0)]);
    let whole = scene.light();
    // A small one far up goes through its plane, tilted, so the plane divides all of the large one.
    let small = sheet(&mut scene, 1.0, RED, &[("rotation_y", 70.0), ("rotation", 20.0)]);
    scene.set(Thing::Layer(small), "position", Value::Pair([34.0, 5.0]));
    let is = scene.light();
    for (x, y) in (20..44).flat_map(|x| (8..28).map(move |y| (x, y))) {
        near(is.at(x, y), whole.at(x, y));
    }
}

#[test]
fn twelve_that_all_cross_have_no_gaps_and_are_smooth() {
    let mut scene = Scene::new();
    for i in 0..12 {
        let color = if i % 2 == 0 { RED } else { BLUE };
        sheet(&mut scene, 24.0, color, &[("rotation_y", f64::from(i) * 14.0 - 77.0), ("rotation_x", f64::from(i))]);
    }
    let is = scene.light();
    for (x, y) in (26..38).flat_map(|x| (10..22).map(move |y| (x, y))) {
        assert!((is.at(x, y)[3] - 1.0).abs() < 0.002, "{x} {y}: {:?}", is.at(x, y));
    }
}

#[test]
fn outlines_and_effects_follow_in_perspective() {
    let mut scene = Scene::new();
    let vector = scene.add(LayerKind::Vector);
    let values = [("size", Value::Pair([24.0, 24.0])), ("position", Value::Pair([32.0, 16.0]))];
    scene.shape(Thing::Layer(vector), "rectangle", &values);
    let shape = |scene: &mut Scene| {
        let is = scene.light();
        // How high it is on the left and on the right.
        [24, 39].map(|x| (0..32).map(|y| is.at(x, y)[3]).sum::<f32>())
    };
    let [left, right] = shape(&mut scene);
    assert!((left - right).abs() < 0.01);
    place(&mut scene, vector, &[("rotation_y", 45.0)]);
    let [left, right] = shape(&mut scene);
    assert!(right > left + 3.0, "{left} {right}");
    scene.effect_with(vector, "invert", &[]);
    let [again_left, again_right] = shape(&mut scene);
    assert!((left - again_left).abs() < 0.3 && (right - again_right).abs() < 0.3, "{again_left} {again_right}");
}

#[test]
fn what_the_camera_is_not_focused_on_is_blurred_evenly() {
    let mut scene = Scene::of([192, 108]);
    let own_size = 192.0 * 50.0 / 36.0;
    let square = sheet(&mut scene, 40.0, [1.0; 4], &[]);
    let camera = camera(&mut scene, &[]);
    let sharp = scene.light();
    scene.set(camera, "dof", Value::Bool(true));
    scene.set(camera, "focus", Value::Number(own_size));
    assert_eq!(scene.light().rgba, sharp.rgba, "in focus");
    scene.set(camera, "focus", Value::Number(own_size * 2.0));
    let soft = scene.light();
    let [middle, out, inside] = [96, 74, 78].map(|x| soft.at(x, 54)[3]);
    assert!(middle > 0.95 && out > 0.1 && inside < 0.97, "{middle} {out} {inside}");
    assert!((sum(&soft) - sum(&sharp)).abs() < sum(&sharp) * 0.02, "as much light as before");
    scene.set(camera, "focus_on", Value::Ref(Some(Thing::Layer(square))));
    assert_eq!(scene.light().rgba, sharp.rgba, "it follows the layer");
    scene.set(camera, "focus_on", Value::Ref(None));
    scene.set(Thing::Layer(square), "three_d", Value::Bool(false));
    assert_eq!(scene.light().rgba, sharp.rgba, "a flat layer has no distance");
}

#[test]
fn what_is_blurred_by_the_camera_goes_on_past_the_edge_of_the_picture() {
    let mut scene = Scene::of([192, 108]);
    // Far larger than the picture: no edge of it is near.
    sheet(&mut scene, 600.0, [1.0; 4], &[]);
    let camera = camera(&mut scene, &[]);
    scene.set(camera, "dof", Value::Bool(true));
    scene.set(camera, "focus", Value::Number(192.0 * 50.0 / 36.0 * 2.0));
    let is = scene.light();
    for (x, y) in [(0, 0), (191, 107), (0, 54), (96, 0)] {
        assert!(is.at(x, y)[3] > 0.98, "{x}, {y}: {:?}", is.at(x, y));
    }
}

#[test]
fn an_adjustment_layer_changes_what_stands_in_space_below_it_and_divides() {
    let mut scene = Scene::new();
    sheet(&mut scene, 16.0, RED, &[("position_z", -20.0)]);
    let above_all = scene.add(LayerKind::Adjustment);
    scene.effect(above_all, "invert");
    sheet(&mut scene, 6.0, RED, &[("position_z", 20.0)]);
    let is = scene.shown(1);
    near(is.at(32, 16), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(25, 16), [0.0, 1.0, 1.0, 1.0]);
}

#[test]
fn a_comp_inside_has_its_own_camera_and_is_flat_outside() {
    let mut scene = Scene::new();
    let outer = scene.comp;
    let inner = scene.edit(|e| Ok(e.add_comp(Name::Word("inner".into()), [64, 32], Fps::FPS_25, Frame(50))));
    scene.comp = inner;
    sheet(&mut scene, 16.0, RED, &[]);
    camera(&mut scene, &[("position_z", -2.0 * OWN_SIZE)]);
    scene.comp = outer;
    let nested = scene.add(LayerKind::Comp { comp: inner });
    assert!((sum(&scene.light()) - 64.0).abs() < 0.2, "{}", sum(&scene.light()));
    // The camera outside does not see the depth inside.
    camera(&mut scene, &[("position_z", -4.0 * OWN_SIZE)]);
    assert!((sum(&scene.light()) - 64.0).abs() < 0.2, "{}", sum(&scene.light()));
    place(&mut scene, nested, &[]);
    assert!((sum(&scene.light()) - 4.0).abs() < 0.2, "{}", sum(&scene.light()));
}

#[test]
fn a_mask_lies_in_the_plane_of_the_layer_it_follows() {
    let mut scene = Scene::new();
    let layer = sheet(&mut scene, 24.0, [1.0; 4], &[("rotation_y", 50.0)]);
    let whole = sum(&scene.light());
    let (mask, user) = scene.mask_on(layer, Some(layer));
    let half = [("size", Value::Pair([12.0, 24.0])), ("position", Value::Pair([18.0, 12.0]))];
    scene.shape(mask, "rectangle", &half);
    let right = scene.light();
    // Its right half is the near one: more than half of what is seen, and it ends in the middle.
    assert!(sum(&right) > whole * 0.52 && sum(&right) < whole * 0.7, "{} of {whole}", sum(&right));
    near(right.at(34, 16), [1.0; 4]);
    near(right.at(29, 16), [0.0; 4]);
    // On a flat layer above it, the same mask still lies in that plane.
    scene.set(user, "mask", Value::Ref(None));
    scene.set(Thing::Layer(layer), "opacity", Value::Number(0.0));
    let cover = scene.solid([1.0; 4]);
    let own = Thing::Item(scene.edit(|e| e.add_item(Thing::Layer(cover), Family::Effect, "mask")));
    scene.set(own, "mask", Value::Ref(Some(mask)));
    let on_flat = scene.light();
    assert!((sum(&on_flat) - sum(&right)).abs() < 3.0, "{} {}", sum(&on_flat), sum(&right));
    near(on_flat.at(34, 16), [1.0; 4]);
    near(on_flat.at(29, 16), [0.0; 4]);
    scene.set(own, "mask_invert", Value::Bool(true));
    near(scene.light().at(5, 5), [1.0; 4]);
    near(scene.light().at(34, 16), [0.0; 4]);
}

#[test]
fn a_mask_that_follows_nothing_stands_still_in_the_picture() {
    let mut scene = Scene::new();
    let layer = sheet(&mut scene, 60.0, [1.0; 4], &[("rotation_y", 50.0)]);
    let (mask, _) = scene.mask_on(layer, None);
    let shape = [("size", Value::Pair([10.0, 10.0])), ("position", Value::Pair([32.0, 16.0]))];
    scene.shape(mask, "rectangle", &shape);
    let is = scene.light();
    assert!((sum(&is) - 100.0).abs() < 3.0, "{}", sum(&is));
    near(is.at(32, 16), [1.0; 4]);
    near(is.at(24, 16), [0.0; 4]);
}

#[test]
fn a_layer_that_lies_almost_along_the_view_and_past_the_camera_does_no_harm() {
    let mut scene = Scene::new();
    // A floor from under the camera to far away.
    let floor = scene.solid(RED);
    scene.set(Thing::Layer(floor), "solid_size", Value::Pair([400.0, 4000.0]));
    scene.set(Thing::Layer(floor), "anchor", Value::Pair([200.0, 2000.0]));
    place(&mut scene, floor, &[("rotation_x", -90.0)]);
    scene.set(Thing::Layer(floor), "position", Value::Pair([32.0, 26.0]));
    let is = scene.light();
    near(is.at(32, 30), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(32, 10), [0.0; 4]);
    scene.effect_with(floor, "checker", &[]);
    assert!(scene.light().rgba.iter().all(|n| n.is_finite()));
}

/// The free view of what the camera would have shown is that picture, without what is flat.
#[test]
fn from_outside_only_space_is_seen_and_as_much_of_it_as_is_asked_for() {
    let mut scene = Scene::new();
    let red = sheet(&mut scene, 16.0, RED, &[("position_z", 20.0), ("rotation_y", 30.0)]);
    let camera = camera(&mut scene, &[("position_z", -40.0), ("dof_amount", 100.0)]);
    let moment = Moment { comp: scene.comp, frame: 0.0 };
    let project = scene.store.project();
    let view = Eval::new(project).view(project.comp(scene.comp).unwrap(), moment);
    let filmed = scene.shown_as(&scene.shot());
    let _flat = scene.square(60.0, GREEN);
    scene.set(camera, "dof", Value::Bool(true));
    let [w, h] = filmed.size.map(f64::from);
    let whole = [0.0, 0.0, w, h];
    let look = |area: [f64; 4]| Some(FreeLook { view, area });
    let free = scene.shown_as(&Shot { free: look(whole), ..scene.shot() });
    let off = free.rgba.iter().zip(&filmed.rgba).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(off == 0.0 && free.size == filmed.size, "sharp, and nothing flat: {off} {:?}", free.size);
    let wide = scene.shown_as(&Shot { free: look([-16.0, -8.0, w + 16.0, h + 4.0]), ..scene.shot() });
    assert_eq!(wide.size, [filmed.size[0] + 32, filmed.size[1] + 12]);
    for (x, y) in [(0, 0), (32, 18), (28, 14), (40, 20)] {
        assert_eq!(wide.at(x + 16, y + 8), filmed.at(x, y), "{x} {y}");
    }
    scene.set(Thing::Layer(red), "three_d", Value::Bool(false));
    let empty = scene.shown_as(&Shot { free: look(whole), ..scene.shot() });
    assert!(empty.rgba.iter().all(|n| *n == 0.0));
}
