//! Effects that move, cut, spread or make pictures: where things end up.

use super::graphs::Graph;
use super::scene::{Scene, near};
use app_geom::Mat3;
use app_project::content::{FoundPose, Trace};
use app_project::schema::{PIN_TRACE, TRACED};
use app_project::{LayerId, LayerKind, MediaFacts, MediaKind, Thing, Value};
use app_time::{Fps, Frame};

const WHITE: [f64; 4] = [1.0; 4];

fn n(param: &'static str, number: f64) -> (&'static str, Value) {
    (param, Value::Number(number))
}

fn pair(param: &'static str, x: f64, y: f64) -> (&'static str, Value) {
    (param, Value::Pair([x, y]))
}

fn choice(param: &'static str, code: &str) -> (&'static str, Value) {
    (param, Value::choice(code))
}

/// A white square of 20 in the middle of a comp of 100, with this effect.
fn square(kind: &str, values: &[(&'static str, Value)]) -> (Scene, Thing) {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.square(20.0, WHITE);
    let effect = scene.effect_with(layer, kind, values);
    (scene, effect)
}

/// How much there is at these places.
fn there(scene: &mut Scene, places: &[(u32, u32, f32)]) {
    let is = scene.light();
    for (x, y, wanted) in places {
        let [.., alpha] = is.at(*x, *y);
        assert!((alpha - wanted).abs() < 0.02, "{alpha} at {x},{y} should be {wanted}");
    }
}

#[test]
fn transform_moves_turns_and_scales_from_the_middle_of_the_layer() {
    let (mut scene, effect) = square("transform", &[pair("position", 15.0, -5.0)]);
    there(&mut scene, &[(56, 45, 1.0), (74, 45, 1.0), (54, 45, 0.0), (76, 45, 0.0), (60, 36, 1.0), (60, 56, 0.0)]);
    scene.set(effect, "scale", Value::Pair([50.0, 200.0]));
    there(&mut scene, &[(61, 45, 1.0), (69, 45, 1.0), (59, 45, 0.0), (71, 45, 0.0), (65, 26, 1.0), (65, 63, 1.0)]);
    scene.set(effect, "rotation", Value::Number(90.0));
    there(&mut scene, &[(46, 45, 1.0), (83, 45, 1.0), (65, 41, 1.0), (65, 38, 0.0), (65, 52, 0.0)]);
    scene.set(effect, "opacity", Value::Number(25.0));
    there(&mut scene, &[(65, 45, 0.25)]);
    // Turned around its corner: the anchor stays where it is.
    let corner = [pair("anchor", -10.0, -10.0), n("rotation", 180.0)];
    there(&mut square("transform", &corner).0, &[(38, 38, 1.0), (22, 22, 1.0), (42, 42, 0.0), (18, 30, 0.0)]);
}

#[test]
fn a_layer_moved_far_by_its_effect_is_still_there() {
    let (mut scene, _) = square("transform", &[pair("position", 38.0, 0.0)]);
    there(&mut scene, &[(80, 50, 1.0), (96, 50, 1.0), (76, 50, 0.0)]);
}

/// A track on a film as large as the comp, with a surface from 20 to 60 that is 10 further to the right in frame 1.
fn surface(scene: &mut Scene) -> LayerId {
    let size = scene.store.project().comp(scene.comp).unwrap().size;
    let facts = MediaFacts { kind: MediaKind::Video, size, fps: Some(Fps::FPS_25), seconds: 2.0, has_sound: false };
    let media = scene.edit(|e| Ok(e.add_media("a", "/nowhere/a.mov", facts)));
    let film = scene.add(LayerKind::Video { media });
    let trace = scene.add(LayerKind::Trace);
    scene.edit(|e| e.set_parent(trace, Some(film), Frame(0)));
    let known = Trace {
        base: Some(0),
        found: [(1, FoundPose { at: Mat3::moved([10.0, 0.0]).into(), sure: 1.0 })].into(),
        surface: Some([[20.0, 20.0], [60.0, 20.0], [60.0, 60.0], [20.0, 60.0]]),
        ..Trace::default()
    };
    scene.set(Thing::Layer(trace), TRACED, Value::Trace(known.into()));
    trace
}

#[test]
fn corner_pin_lays_a_layer_on_the_surface_of_a_track_wherever_the_layer_is() {
    let on_surface = [(23, 23, 1.0), (57, 57, 1.0), (17, 40, 0.0), (63, 40, 0.0), (40, 63, 0.0)];
    let later = [(33, 23, 1.0), (67, 57, 1.0), (27, 40, 0.0), (73, 40, 0.0)];
    let look = |scene: &mut Scene| {
        there(scene, &on_surface);
        scene.frame = 1.0;
        there(scene, &later);
        scene.frame = 0.0;
    };
    let (mut scene, effect) = square("corner_pin", &[]);
    let trace = surface(&mut scene);
    scene.set(effect, PIN_TRACE, Value::Ref(Some(Thing::Layer(trace))));
    look(&mut scene);
    let Thing::Item(item) = effect else { panic!() };
    let layer = scene.store.project().holder(item).unwrap();
    scene.set(layer, "position", Value::Pair([80.0, 10.0]));
    scene.set(layer, "rotation", Value::Number(30.0));
    look(&mut scene);
    // What he writes comes on top: in the pixels of the layer.
    scene.set(layer, "rotation", Value::Number(0.0));
    scene.set(effect, "pin_top_left", Value::Pair([-10.0, -10.0]));
    there(&mut scene, &[(13, 13, 1.0), (57, 57, 1.0), (63, 40, 0.0)]);

    // The same as a node.
    let mut scene = Scene::of([100, 100]);
    let layer = scene.square(20.0, WHITE);
    let trace = surface(&mut scene);
    let mut g = Graph::on_layer(scene, layer);
    let node = g.add("corner_pin", &[(PIN_TRACE, Value::Ref(Some(Thing::Layer(trace))))]);
    g.chain(&[node]);
    look(&mut g.scene);
}

#[test]
fn corner_pin_puts_each_corner_where_it_is_dragged() {
    let moves = [
        pair("pin_top_left", -20.0, -20.0),
        pair("pin_top_right", 20.0, -20.0),
        pair("pin_bottom_left", -20.0, 20.0),
        pair("pin_bottom_right", 20.0, 20.0),
    ];
    there(&mut square("corner_pin", &moves).0, &[(21, 21, 1.0), (78, 78, 1.0), (18, 50, 0.0), (82, 50, 0.0)]);
    // One corner: the three others stay.
    let one = [pair("pin_top_left", -20.0, -20.0)];
    there(
        &mut square("corner_pin", &one).0,
        &[(22, 22, 1.0), (59, 41, 1.0), (41, 59, 1.0), (61, 61, 0.0), (24, 40, 0.0)],
    );
}

#[test]
fn crop_cuts_from_the_edges_of_the_layer() {
    let (mut scene, effect) = square("crop", &[n("crop_left", 5.0), n("crop_bottom", 8.0)]);
    there(&mut scene, &[(44, 45, 0.0), (45, 45, 1.0), (59, 41, 1.0), (50, 51, 1.0), (50, 52, 0.0)]);
    scene.set(effect, "crop_feather", Value::Number(6.0));
    // The feather lies as much inside the line as outside it.
    there(&mut scene, &[(53, 47, 1.0)]);
    let is = scene.light();
    let around = is.at(44, 46)[3] + is.at(45, 46)[3];
    assert!((around - 1.0).abs() < 0.02, "{around} on both sides of the line");
}

#[test]
fn blurs_stay_in_the_layer_or_run_past_it() {
    for (kind, values) in [
        ("directional_blur", vec![n("length", 20.0)]),
        ("radial_blur", vec![n("strength", 60.0)]),
        ("lens_blur", vec![n("radius", 6.0)]),
        ("gaussian_blur", vec![n("radius", 6.0)]),
    ] {
        let (mut scene, effect) = square(kind, &values);
        there(&mut scene, &[(41, 50, 1.0), (50, 50, 1.0), (38, 50, 0.0), (62, 50, 0.0)]);
        scene.set(effect, "edges", Value::choice("transparent"));
        let edge = scene.light().at(40, 50)[3];
        assert!(edge > 0.3 && edge < 0.95, "{kind}: a see-through edge should fade: {edge}");
        there(&mut scene, &[(38, 50, 0.0)]);
        scene.set(effect, "clip", Value::Bool(false));
        let past = scene.light().at(38, 50)[3];
        assert!(past > 0.05, "{kind} does not run past the layer: {past}");
    }
}

#[test]
fn blurs_keep_all_the_light() {
    let off = ("clip", Value::Bool(false));
    for (kind, values) in [
        ("directional_blur", vec![n("length", 24.0), n("angle", 30.0), off.clone()]),
        ("lens_blur", vec![n("radius", 8.0), off.clone()]),
        ("lens_blur", vec![n("radius", 8.0), n("blades", 5.0), off]),
    ] {
        let (mut scene, _) = square(kind, &values);
        let sum: f32 = scene.light().rgba.iter().skip(3).step_by(4).sum();
        assert!((sum - 400.0).abs() < 8.0, "{kind}: {sum} should be 400");
    }
}

#[test]
fn a_directional_blur_goes_the_way_it_points() {
    let values = [n("length", 20.0), ("clip", Value::Bool(false))];
    let (mut scene, effect) = square("directional_blur", &values);
    // Half at the edge, nothing after half the length, straight lines between.
    there(&mut scene, &[(34, 50, 0.225), (29, 50, 0.0), (50, 38, 0.0), (50, 41, 0.975)]);
    scene.set(effect, "angle", Value::Number(90.0));
    there(&mut scene, &[(50, 34, 0.225), (38, 50, 0.0)]);
}

#[test]
fn a_matte_grows_and_shrinks_by_as_many_pixels() {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.solid(WHITE);
    scene.effect_with(layer, "shape", &[pair("shape_size", 20.0, 20.0)]);
    let effect = scene.effect_with(layer, "shrink_grow_matte", &[n("matte_size", -4.0)]);
    there(&mut scene, &[(46, 50, 1.0), (53, 50, 1.0), (42, 50, 0.0), (57, 50, 0.0), (50, 46, 1.0), (50, 42, 0.0)]);
    scene.set(effect, "matte_size", Value::Number(8.0));
    there(&mut scene, &[(33, 50, 1.0), (66, 50, 1.0), (29, 50, 0.0), (70, 50, 0.0)]);
    near(scene.light().at(34, 50), [1.0; 4]);
    scene.set(effect, "matte_size", Value::Number(0.0));
    scene.set(effect, "matte_feather", Value::Number(4.0));
    let is = scene.light();
    let around = is.at(39, 50)[3] + is.at(40, 50)[3];
    assert!((around - 1.0).abs() < 0.03, "{around} on both sides of the edge");
}

#[test]
fn shapes_have_the_size_and_the_place_they_say() {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.solid(WHITE);
    let shape = scene.effect_with(layer, "shape", &[pair("shape_size", 40.0, 20.0), pair("center", 10.0, 0.0)]);
    there(&mut scene, &[(41, 50, 1.0), (79, 50, 1.0), (39, 50, 0.0), (81, 50, 0.0), (60, 41, 1.0), (60, 38, 0.0)]);
    scene.set(shape, "shape_round", Value::Number(10.0));
    there(&mut scene, &[(40, 41, 0.0), (45, 50, 1.0)]);
    let area = |scene: &mut Scene| scene.light().rgba.iter().skip(3).step_by(4).sum::<f32>();
    for (kind, wanted) in [("ellipse", 1256.6), ("polygon", 951.1), ("star", 475.5)] {
        scene.set(shape, "shape_type", Value::choice(kind));
        scene.set(shape, "shape_size", Value::Pair([40.0, 40.0]));
        let is = area(&mut scene);
        assert!((is - wanted).abs() < wanted * 0.03, "{kind} covers {is}, should be {wanted}");
    }
}

#[test]
fn gradients_go_from_edge_to_edge() {
    let mut scene = Scene::of([100, 50]);
    let layer = scene.solid(WHITE);
    let ramp = scene.effect_with(layer, "gradient", &[]);
    let is = scene.shown(1);
    near(is.at(0, 25), [0.005, 0.005, 0.005, 1.0]);
    near(is.at(25, 5), [0.255, 0.255, 0.255, 1.0]);
    near(is.at(99, 25), [0.995, 0.995, 0.995, 1.0]);
    scene.set(ramp, "rotation", Value::Number(90.0));
    near(scene.shown(1).at(70, 25), [0.51, 0.51, 0.51, 1.0]);
    near(scene.shown(1).at(70, 49), [0.99, 0.99, 0.99, 1.0]);
    // From the middle and out to the nearest edge.
    scene.set(ramp, "ramp_type", Value::choice("radial"));
    let is = scene.shown(1);
    near(is.at(99, 25), [1.0; 4]);
    assert!(is.at(50, 25)[0] < 0.04 && (is.at(62, 25)[0] - 0.5).abs() < 0.02, "{:?}", is.at(62, 25));
    scene.set(ramp, "ramp_type", Value::choice("angular"));
    let is = scene.shown(1);
    let quarters = [is.at(80, 26)[0], is.at(49, 45)[0], is.at(20, 25)[0], is.at(50, 5)[0]];
    let turned = quarters.windows(2).filter_map(|w| Some((w.last()? - w.first()?).rem_euclid(1.0)));
    assert!(turned.into_iter().all(|n| (n - 0.25).abs() < 0.03), "a quarter each: {quarters:?}");
}

#[test]
fn checks_have_their_size_and_begin_in_the_middle() {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.solid(WHITE);
    scene.effect_with(layer, "checker", &[pair("check_size", 20.0, 10.0)]);
    let is = scene.shown(1);
    let at = |x, y| is.at(x, y)[0].round();
    assert_eq!([at(51, 51), at(69, 59), at(51, 41), at(31, 41)], [1.0, 1.0, 0.0, 1.0], "around the middle");
    assert_eq!([at(71, 51), at(51, 61), at(71, 61)], [0.0, 0.0, 1.0], "the next ones");
}

#[test]
fn tiles_and_blocks_repeat_and_average() {
    let mut scene = Scene::of([80, 80]);
    let layer = scene.solid(WHITE);
    scene.effect_with(layer, "gradient", &[]);
    let block = scene.effect_with(layer, "pixelate", &[n("pixel_size", 20.0)]);
    let is = scene.light();
    near(is.at(41, 41), is.at(59, 59));
    assert!(is.at(61, 41)[0] > is.at(59, 41)[0] + 0.05, "the next block is another colour");
    scene.turn_off(block);
    let tile = scene.effect_with(layer, "mirror_tile", &[pair("tiles", 2.0, 2.0), ("tile_mirror", Value::Bool(false))]);
    let is = scene.shown(1);
    // Two across, each half as wide. The same place in two tiles is the same colour.
    near(is.at(30, 10), is.at(70, 50));
    scene.set(tile, "tile_mirror", Value::Bool(true));
    let is = scene.shown(1);
    near(is.at(19, 10), is.at(20, 10));
}

#[test]
fn a_bent_picture_keeps_its_middle_and_moves_its_corners() {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.solid(WHITE);
    let bend = scene.effect_with(layer, "lens_distortion", &[n("lens_bend", 100.0)]);
    // The corners are pulled in, so there is nothing left in them.
    there(&mut scene, &[(50, 50, 1.0), (2, 2, 0.0), (97, 97, 0.0), (6, 50, 0.0)]);
    scene.set(bend, "lens_fill", Value::Bool(true));
    there(&mut scene, &[(1, 50, 1.0), (50, 98, 1.0)]);
    scene.set(bend, "lens_fill", Value::Bool(false));
    scene.set(bend, "edges", Value::choice("extend"));
    there(&mut scene, &[(2, 2, 1.0)]);
}

#[test]
fn a_film_is_straightened_by_the_bend_of_its_lens() {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.solid(WHITE);
    scene.effect_with(layer, "crop", &[n("crop_right", 10.0)]);
    let straight = scene.effect_with(layer, "lens_straighten", &[]);
    // The film has a side 40 from the middle, where the corner is 70.7 from it.
    for (bend, edge, wanted) in [(50.0, 0.0, 35.6), (-20.0, 0.0, 43.3), (0.0, 50.0, 38.2)] {
        scene.set(straight, "straight_bend", Value::Number(bend));
        scene.set(straight, "straight_edge", Value::Number(edge));
        let is = scene.light();
        let side: f32 = (50..100).map(|x| is.at(x, 50)[3]).sum();
        assert!((side - wanted).abs() < 0.6, "{bend} {edge}: {side}");
    }
}

#[test]
fn a_glow_adds_light_around_what_is_bright() {
    let values = [n("radius", 8.0), n("intensity", 1.0)];
    let (mut scene, glow) = square("glow", &values);
    let is = scene.light();
    assert!(is.at(37, 50)[0] > 0.02 && is.at(50, 50)[0] > 1.2, "{:?} {:?}", is.at(37, 50), is.at(50, 50));
    scene.set(glow, "glow_color", Value::Color([1.0, 0.0, 0.0, 1.0]));
    let around = scene.light().at(37, 50);
    assert!(around[0] > 0.02 && around[1] < 0.001, "the glow should be red: {around:?}");
    // Dark things do not glow.
    let mut scene = Scene::of([100, 100]);
    let layer = scene.square(20.0, [0.4, 0.4, 0.4, 1.0]);
    scene.effect_with(layer, "glow", &values);
    near(scene.light().at(37, 50), [0.0; 4]);
}

#[test]
fn sharpen_makes_edges_steeper_and_leaves_the_rest() {
    let mut scene = Scene::of([100, 40]);
    let layer = scene.solid(WHITE);
    let (dark, bright) = ([0.4, 0.4, 0.4, 1.0], [0.6, 0.6, 0.6, 1.0]);
    let colors = [("color_a", Value::Color(bright)), ("color_b", Value::Color(dark))];
    scene.effect_with(layer, "checker", &[&colors[..], &[pair("check_size", 50.0, 50.0)]].concat());
    let sharp = scene.effect_with(layer, "sharpen", &[n("radius", 3.0)]);
    let is = scene.shown(1);
    near(is.at(75, 30), [0.6, 0.6, 0.6, 1.0]);
    assert!(is.at(50, 30)[0] > 0.65 && is.at(49, 30)[0] < 0.35, "{:?} {:?}", is.at(50, 30), is.at(49, 30));
    scene.set(sharp, "sharpen_threshold", Value::Number(0.9));
    near(scene.shown(1).at(50, 30), [0.6, 0.6, 0.6, 1.0]);
}

#[test]
fn grain_is_new_on_every_frame_only_when_it_should() {
    let mut scene = Scene::of([100, 60]);
    let layer = scene.solid([0.5, 0.5, 0.5, 1.0]);
    let grain = scene.effect_with(layer, "grain", &[n("grain_strength", 40.0)]);
    let first = scene.shown(1);
    assert_eq!(first, scene.shown(1), "the same frame is the same picture");
    let middle: f32 = first.rgba.iter().step_by(4).sum::<f32>() / 6000.0;
    assert!((middle - 0.5).abs() < 0.02, "grain changes how bright it is: {middle}");
    let [r, g, b, _] = first.at(31, 17);
    assert!(r == g && g == b, "without colour");
    scene.frame = 1.0;
    assert_ne!(first, scene.shown(1), "the next frame is another");
    scene.set(grain, "grain_animate", Value::Bool(false));
    let still = scene.shown(1);
    scene.frame = 7.0;
    assert_eq!(still, scene.shown(1), "it stands still");
}

#[test]
fn displace_moves_and_never_further_than_it_says() {
    let (mut scene, _) = square("displace", &[pair("displace_strength", 6.0, 6.0), n("displace_size", 15.0)]);
    let is = scene.light();
    let moved = (30..70).filter(|x| (is.at(*x, 40)[3] - is.at(*x, 59)[3]).abs() > 0.1).count();
    assert!(moved > 2, "the edges are still straight");
    there(&mut scene, &[(50, 50, 1.0), (30, 50, 0.0), (70, 50, 0.0), (50, 30, 0.0)]);
}

#[test]
fn cells_have_a_middle_an_edge_and_a_color() {
    let mut scene = Scene::of([100, 100]);
    let layer = scene.solid(WHITE);
    let straight = [n("cell_scale", 4.0), n("cell_randomness", 0.0)];
    let cells = scene.effect_with(layer, "voronoi", &straight);
    let is = scene.shown(1);
    let row: Vec<f32> = (0..100).map(|x| is.at(x, 50)[0]).collect();
    let turns = row.windows(3).filter(|w| matches!(w, [a, b, c] if b < a && b <= c)).count();
    assert!((3..=6).contains(&turns), "four cells across, not {turns}");
    for output in ["color", "edges"] {
        let before = scene.shown(1);
        scene.set(cells, "cell_output", choice("cell_output", output).1);
        assert_ne!(before, scene.shown(1), "{output}");
    }
}
