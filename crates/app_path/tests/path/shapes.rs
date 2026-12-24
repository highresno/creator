//! What a vector layer looks like, from its values.

use crate::scene::{Scene, area, assert_near, line};
use app_geom::draw::{Ink, Mark, Side};
use app_path::{Form, NewShape};
use app_project::Value;

const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];

#[test]
fn a_shape_is_filled_and_stroked_from_its_values() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Rectangle, [500.0, 300.0], [200.0, 100.0]);
    scene.set(shape, "fill_color", Value::Color(RED));
    scene.set(shape, "fill_opacity", Value::Number(50.0));
    scene.set(shape, "opacity", Value::Number(50.0));
    scene.set(shape, "stroke", Value::choice("linear"));
    scene.set(shape, "stroke_side", Value::choice("outside"));
    let drawn = scene.picture(0).drawn();
    let [fill, stroke] = drawn.as_slice() else { panic!("{}", drawn.len()) };
    assert_eq!((fill.mark, &fill.ink, fill.opacity), (Mark::Fill, &Ink::Color(RED), 0.25));
    assert!(matches!(stroke.mark, Mark::Stroke(pen) if pen.side == Side::Outside && pen.width == 10.0));
    let Ink::Linear { from, to, .. } = &stroke.ink else { panic!() };
    assert_eq!((*from, *to), ([400.0, 300.0], [600.0, 300.0]), "from edge to edge");
    let bounds = scene.picture(0).bounds().unwrap();
    assert_eq!((bounds.x0, bounds.y1), (400.0, 350.0));
    assert!(scene.picture(0).ink_bounds().unwrap().x0 <= 390.0);
}

#[test]
fn a_shape_works_on_the_nearest_own_shape_below() {
    let mut scene = Scene::new();
    scene.add(Form::Rectangle, [100.0, 100.0], [100.0, 100.0]);
    scene.add(Form::Rectangle, [500.0, 100.0], [100.0, 100.0]);
    let cut = scene.add(Form::Rectangle, [500.0, 100.0], [50.0, 50.0]);
    scene.set(cut, "combine", Value::choice("subtract"));
    let areas = |scene: &Scene| scene.picture(0).shapes.iter().map(|s| area(&s.outline).round()).collect::<Vec<_>>();
    assert_eq!(areas(&scene), [10_000.0, 7500.0]);
    assert_eq!(scene.picture(0).lines.len(), 3, "the tools still see all three");
    // Its own offset and copies come first.
    scene.set(cut, "offset_on", Value::Bool(true));
    scene.set(cut, "offset_join", Value::choice("miter"));
    scene.set(cut, "offset_distance", Value::Number(5.0));
    assert_eq!(areas(&scene), [10_000.0, 6400.0]);
    // Without anything to work on it is a picture of its own.
    let mut alone = Scene::new();
    let shape = alone.add(Form::Rectangle, [0.0, 0.0], [10.0, 10.0]);
    alone.set(shape, "combine", Value::choice("subtract"));
    assert_eq!(areas(&alone), [100.0]);
}

#[test]
fn copies_step_away_and_fade() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Rectangle, [100.0, 100.0], [100.0, 100.0]);
    scene.set(shape, "repeat_on", Value::Bool(true));
    scene.set(shape, "repeat_position", Value::Pair([100.0, 0.0]));
    scene.set(shape, "repeat_scale", Value::Number(50.0));
    scene.set(shape, "repeat_opacity", Value::Number(0.0));
    let picture = scene.picture(0);
    let copies = &picture.shapes[0].copies;
    assert_eq!(copies.iter().map(|c| c.opacity).collect::<Vec<_>>(), [1.0, 0.5, 0.0]);
    let middle = |i: usize| copies[i].place * kurbo::Point::new(100.0, 100.0);
    assert_eq!((middle(1).x, middle(2).x), (200.0, 250.0), "every step is seen from the copy before");
    scene.set(shape, "repeat_copies", Value::Number(0.0));
    assert!(scene.picture(0).drawn().is_empty());
}

#[test]
fn trim_draws_a_line_and_keeps_the_box() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Rectangle, [100.0, 100.0], [100.0, 100.0]);
    scene.set(shape, "trim_on", Value::Bool(true));
    scene.key(shape, "trim_end", 0, Value::Number(0.0));
    scene.key(shape, "trim_end", 10, Value::Number(100.0));
    let length = |frame| {
        let picture = scene.picture(frame);
        picture.shapes[0].outline.segments().map(|s| kurbo::ParamCurveArclen::arclen(&s, 1e-6)).sum::<f64>()
    };
    assert_near(length(0), 0.0, 1e-9);
    assert_near(length(5), 200.0, 1e-3);
    assert_near(length(10), 400.0, 1e-9);
    assert_eq!(scene.picture(5).bounds(), scene.picture(10).bounds());
}

#[test]
fn a_stretched_shape_keeps_round_corners_and_its_stroke() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Rectangle, [0.0, 0.0], [100.0, 100.0]);
    scene.set(shape, "scale", Value::Pair([400.0, 100.0]));
    scene.set(shape, "corner_radius", Value::Number(50.0));
    let round = scene.picture(0);
    let round = &round.shapes[0].outline;
    assert_near(area(round), 300.0 * 100.0 + std::f64::consts::PI * 2500.0, 40.0);
}

#[test]
fn the_pointer_hits_lines_first_then_ink_from_the_top() {
    let mut scene = Scene::new();
    let below = scene.add(Form::Rectangle, [500.0, 500.0], [200.0, 200.0]);
    let above = scene.add(Form::Ellipse, [500.0, 500.0], [400.0, 400.0]);
    let picture = scene.picture(0);
    assert_eq!(picture.shape_at([500.0, 500.0], 5.0), Some(above));
    assert_eq!(picture.shape_at([402.0, 500.0], 5.0), Some(below), "its line shines through");
    assert_eq!(picture.shape_at([900.0, 500.0], 5.0), None);
    // An empty shape can only be reached at its line.
    scene.set(above, "fill", Value::choice("none"));
    let picture = scene.picture(0);
    assert_eq!(picture.shape_at([350.0, 500.0], 5.0), None);
    assert_eq!(picture.shape_at([302.0, 500.0], 5.0), Some(above));
    assert_eq!(picture.ink_at([302.0, 500.0], 5.0), None);
}

#[test]
fn a_line_without_a_fill_gets_a_stroke() {
    let mut scene = Scene::new();
    let path = line(false, &[[-50.0, 0.0], [50.0, 0.0]]);
    let look = vec![("fill_color", Value::Color(RED))];
    let new = NewShape { form: Form::Path, position: [100.0, 100.0], path, size: [0.0; 2], look };
    let shape = scene.add_new(new);
    assert_eq!(scene.value(shape, "stroke_color", 0), Value::Color(RED));
    let drawn = scene.picture(0).drawn();
    assert_eq!(drawn.len(), 1);
    assert!(matches!(drawn[0].mark, Mark::Stroke(pen) if pen.side == Side::Center));
}

#[test]
fn shapes_scaled_to_nothing_or_without_an_end_do_no_harm() {
    for (scale, size) in [([0.0, 0.0], [100.0; 2]), ([0.0, 100.0], [100.0; 2]), ([100.0; 2], [0.0, 100.0])] {
        let mut scene = Scene::new();
        scene.add(Form::Rectangle, [0.0; 2], [50.0; 2]);
        let shape = scene.add(Form::Rectangle, [0.0; 2], size);
        for (param, value) in [
            ("scale", Value::Pair(scale)),
            ("corner_radius", Value::Number(10.0)),
            ("offset_on", Value::Bool(true)),
            ("combine", Value::Choice("add".into())),
        ] {
            scene.set(shape, param, value);
        }
        let bounds = scene.picture(0).bounds().unwrap();
        assert!(bounds.is_finite() && bounds.width() >= 50.0, "{bounds:?}");
    }
}

#[test]
fn copies_that_grow_end_before_they_are_endless() {
    for combine in ["own", "add"] {
        let mut scene = Scene::new();
        scene.add(Form::Rectangle, [0.0; 2], [50.0; 2]);
        let shape = scene.add(Form::Ellipse, [0.0; 2], [100.0; 2]);
        for (param, value) in [
            ("repeat_on", Value::Bool(true)),
            ("repeat_copies", Value::Number(400.0)),
            ("repeat_scale", Value::Number(200.0)),
            ("combine", Value::Choice(combine.into())),
        ] {
            scene.set(shape, param, value);
        }
        let bounds = scene.picture(0).bounds().unwrap();
        assert!(bounds.width() > 1e5 && bounds.width() < 1e7, "{bounds:?}");
    }
}
