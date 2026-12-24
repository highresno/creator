//! Changes that touch more than one value: the shape must not jump.

use crate::scene::{Scene, area, assert_near, at, line};
use app_path::{Form, Modifier, center_path, change_points, convert_to_path, insert, reverse, set_form, set_modifier};
use app_project::content::Path;
use app_project::{ItemId, Value};
use app_time::Frame;

fn areas(scene: &Scene) -> Vec<f64> {
    [0, 3, 5, 8, 10, 20].map(|f| scene.picture(f).shapes.first().map_or(0.0, |s| area(&s.outline))).to_vec()
}

fn same_areas(a: &[f64], b: &[f64]) {
    a.iter().zip(b).for_each(|(a, b)| assert_near(*a, *b, 1e-6));
}

fn keys(scene: &Scene, shape: ItemId, param: &str) -> usize {
    scene.store.project().prop(&at(shape, param)).unwrap().keys.len()
}

#[test]
fn numbers_become_points_with_the_same_animation() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Star, [100.0, 100.0], [100.0, 100.0]);
    scene.key(shape, "size", 0, Value::Pair([100.0, 100.0]));
    scene.key(shape, "size", 10, Value::Pair([300.0, 50.0]));
    let before = areas(&scene);
    scene.edit(|e| convert_to_path(e, shape, None));
    same_areas(&before, &areas(&scene));
    assert_eq!((keys(&scene, shape, "path"), keys(&scene, shape, "size")), (2, 0));

    // Two numbers at once: only a key on every frame gives the same picture.
    let mut both = Scene::new();
    let shape = both.add(Form::Star, [100.0, 100.0], [100.0, 100.0]);
    both.key(shape, "size", 0, Value::Pair([100.0, 100.0]));
    both.key(shape, "size", 10, Value::Pair([300.0, 50.0]));
    both.key(shape, "inner_radius", 0, Value::Number(10.0));
    both.key(shape, "inner_radius", 8, Value::Number(90.0));
    let before = areas(&both);
    both.edit(|e| convert_to_path(e, shape, None));
    same_areas(&before, &areas(&both));
    assert_eq!(keys(&both, shape, "path"), 11);
}

#[test]
fn a_new_point_lands_in_every_key() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Ellipse, [100.0, 100.0], [100.0, 100.0]);
    scene.key(shape, "size", 0, Value::Pair([100.0, 100.0]));
    scene.key(shape, "size", 10, Value::Pair([300.0, 50.0]));
    let before = areas(&scene);
    scene.edit(|e| change_points(e, shape, None, |p| insert(p, app_path::PointAt::default(), 0.25)));
    same_areas(&before, &areas(&scene));
    scene.edit(|e| change_points(e, shape, None, reverse));
    same_areas(&before, &areas(&scene));
    let points = |frame| match scene.value(shape, "path", frame) {
        Value::Path(path) => path.contours[0].points.len(),
        _ => 0,
    };
    assert_eq!([points(0), points(5), points(10)], [5, 5, 5]);
}

#[test]
fn points_become_numbers_in_the_same_place() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Path, [100.0, 100.0], [0.0; 2]);
    let path = line(true, &[[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]]);
    scene.set(shape, "path", Value::Path(path.into()));
    scene.set(shape, "rotation", Value::Number(90.0));
    let before = scene.picture(0).bounds().unwrap();
    scene.edit(|e| set_form(e, shape, Form::Rectangle, Frame(0), None));
    let after = scene.picture(0).bounds().unwrap();
    assert_eq!(scene.value(shape, "size", 0), Value::Pair([40.0, 20.0]));
    assert_near((after.center() - before.center()).hypot(), 0.0, 1e-9);
    assert_near(after.width(), before.width(), 1e-9);
}

#[test]
fn a_path_gets_its_middle_back_without_moving() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Path, [100.0, 100.0], [0.0; 2]);
    let path: Path = line(true, &[[0.0, 0.0], [40.0, 0.0], [40.0, 20.0]]);
    scene.set(shape, "path", Value::Path(path.into()));
    scene.set(shape, "scale", Value::Pair([200.0, 100.0]));
    let before = scene.picture(0).bounds();
    scene.edit(|e| center_path(e, shape));
    assert_eq!(scene.value(shape, "position", 0), Value::Pair([140.0, 110.0]));
    assert_eq!(scene.picture(0).bounds(), before);
    // Not when its place is animated: nothing changes then.
    scene.key(shape, "position", 5, Value::Pair([0.0, 0.0]));
    let path: Path = line(true, &[[0.0, 0.0], [40.0, 0.0], [40.0, 20.0]]);
    scene.set(shape, "path", Value::Path(path.clone().into()));
    scene.edit(|e| center_path(e, shape));
    assert_eq!(scene.value(shape, "path", 0), Value::Path(path.into()));
}

#[test]
fn copies_start_beside_each_other_and_an_animation_goes_with_its_modifier() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Rectangle, [100.0, 100.0], [50.0, 50.0]);
    let modifier = |scene: &mut Scene, on| scene.edit(|e| set_modifier(e, shape, Modifier::Repeat, on, Frame(0)));
    modifier(&mut scene, true);
    assert_eq!(scene.value(shape, "repeat_position", 0), Value::Pair([60.0, 0.0]));
    scene.key(shape, "repeat_copies", 0, Value::Number(7.0));
    scene.key(shape, "repeat_copies", 9, Value::Number(9.0));
    modifier(&mut scene, false);
    assert_eq!((keys(&scene, shape, "repeat_copies"), scene.picture(0).drawn().len()), (0, 1));
    modifier(&mut scene, true);
    assert_eq!(scene.picture(0).drawn().len(), 7, "the numbers are as he left them");
}

#[test]
fn a_form_with_a_changing_number_of_corners_keeps_its_other_movement() {
    let mut scene = Scene::new();
    let shape = scene.add(Form::Star, [100.0, 100.0], [100.0, 100.0]);
    for (frame, size, corners) in [(0, 100.0, 5.0), (4, 180.0, 9.0), (20, 500.0, 9.0)] {
        scene.key(shape, "size", frame, Value::Pair([size, size]));
        scene.key(shape, "points", frame, Value::Number(corners));
    }
    scene.edit(|e| convert_to_path(e, shape, None));
    let width = |frame| scene.picture(frame).bounds().unwrap().width();
    assert_near(width(20), width(0) * 5.0, 1e-6);
    assert_near(width(10), width(0) * 3.0, 1e-6);
}
