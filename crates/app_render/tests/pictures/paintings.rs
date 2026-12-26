//! Paint as an effect: over a film, in its own mode and mask, in several parts, and shared by several layers.

use crate::scene::{RED, Scene, near};
use app_project::content::BrushStroke;
use app_project::{Family, ItemId, LayerId, LayerKind, Thing, Value};
use app_render::Look;
use app_render::Shot;
use std::collections::BTreeSet;

fn line(color: [f64; 4], points: [[f64; 2]; 2]) -> BrushStroke {
    let points = points.map(|[x, y]| [x, y, 1.0]).to_vec();
    BrushStroke { erase: false, size: 6.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color, points }
}

fn across(y: f64) -> BrushStroke {
    line(RED, [[-20.0, y], [90.0, y]])
}

/// A white layer with a red line painted across it at y 16: the layer, what is painted in, the effect.
fn painted() -> (Scene, LayerId, [Thing; 2]) {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let (part, user) = scene.paint_on(layer, Some(layer));
    scene.stroke(part, across(16.0));
    (scene, layer, [part, user])
}

fn id_of(part: Thing) -> ItemId {
    if let Thing::Item(id) = part { id } else { panic!("not a part") }
}

const WHITE: [f32; 4] = [1.0; 4];
const RED_SEEN: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

#[test]
fn it_lies_over_the_layer_and_goes_with_the_eye() {
    let (mut scene, _, [_, user]) = painted();
    near(scene.light().at(30, 16), RED_SEEN);
    near(scene.light().at(30, 8), WHITE);
    let id = id_of(user);
    scene.edit(|e| {
        e.item(id)?.enabled = false;
        Ok(())
    });
    near(scene.light().at(30, 16), WHITE);
}

#[test]
fn it_has_a_mode_an_amount_and_a_mask_as_every_effect() {
    let (mut scene, layer, [_, user]) = painted();
    scene.set(Thing::Layer(layer), "solid_color", Value::Color([0.0, 0.0, 1.0, 1.0]));
    scene.set(user, "blend", Value::choice("add"));
    near(scene.light().at(30, 16), [1.0, 0.0, 1.0, 1.0]);
    scene.set(user, "blend", Value::choice("normal"));
    scene.set(user, "amount", Value::Number(50.0));
    near(scene.light().at(30, 16), [0.5, 0.0, 0.5, 1.0]);
    scene.set(user, "amount", Value::Number(100.0));
    let comp = scene.comp;
    let mask = Thing::Mask(scene.edit(|e| e.add_mask(comp, app_project::Name::Word("test".into()), None)));
    let size = [("size", Value::Pair([20.0, 40.0])), ("position", Value::Pair([10.0, 16.0]))];
    scene.shape(mask, "rectangle", &size);
    scene.set(user, "mask", Value::Ref(Some(mask)));
    near(scene.light().at(10, 16), RED_SEEN);
    near(scene.light().at(30, 16), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn the_eraser_takes_from_the_paint_and_never_from_the_layer() {
    let (mut scene, _, [part, _]) = painted();
    scene.stroke(part, BrushStroke { erase: true, ..line(RED, [[30.0, -9.0], [30.0, 40.0]]) });
    near(scene.light().at(30, 16), WHITE);
    near(scene.light().at(30, 4), WHITE);
    near(scene.light().at(10, 16), RED_SEEN);
}

#[test]
fn what_comes_after_it_works_on_the_paint_too() {
    let (mut scene, layer, _) = painted();
    scene.effect(layer, "invert");
    near(scene.light().at(30, 16), [0.0, 1.0, 1.0, 1.0]);
}

#[test]
fn paint_beside_a_small_layer_is_seen() {
    let (mut scene, layer, _) = painted();
    scene.set(Thing::Layer(layer), "solid_size", Value::Pair([20.0, 32.0]));
    scene.set(Thing::Layer(layer), "anchor", Value::Pair([10.0, 16.0]));
    let is = scene.light();
    near(is.at(3, 16), RED_SEEN);
    near(is.at(60, 16), RED_SEEN);
    near(is.at(3, 4), [0.0; 4]);
    near(is.at(32, 4), WHITE);
}

#[test]
fn two_layers_show_the_same_drawing_in_the_same_place() {
    let (mut scene, layer, [_, user]) = painted();
    scene.set(Thing::Layer(layer), "opacity", Value::Number(0.0));
    let id = id_of(user);
    let painting = scene.store.project().item(id).unwrap().params.get("painting").unwrap().base.clone();
    let other = scene.solid([0.0, 1.0, 0.0, 1.0]);
    scene.effect_with(other, "paint", &[("painting", painting)]);
    scene.set(Thing::Layer(other), "position", Value::Pair([52.0, 16.0]));
    near(scene.light().at(5, 16), RED_SEEN);
    // It hangs on the first one, wherever that one goes.
    scene.set(Thing::Layer(layer), "position", Value::Pair([32.0, 26.0]));
    near(scene.light().at(50, 26), RED_SEEN);
    near(scene.light().at(50, 16), [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn parts_are_put_together_as_those_of_a_mask() {
    let blue = [0.0, 0.0, 1.0, 1.0];
    for (combine, both, only_new, only_old) in [
        ("add", [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0], RED_SEEN),
        ("subtract", WHITE, WHITE, RED_SEEN),
        ("intersect", RED_SEEN, WHITE, WHITE),
        ("exclude", WHITE, [0.0, 0.0, 1.0, 1.0], RED_SEEN),
    ] {
        let (mut scene, _, [part, _]) = painted();
        let id = id_of(part);
        let painting = scene.store.project().holder(id).unwrap();
        let new = Thing::Item(scene.edit(|e| e.add_item(painting, Family::Shape, "strokes")));
        scene.stroke(new, line(blue, [[0.0, -9.0], [0.0, 40.0]]));
        scene.set(new, "position", Value::Pair([30.0, 0.0]));
        scene.set(new, "combine", Value::choice(combine));
        let is = scene.light();
        near(is.at(30, 16), both);
        near(is.at(30, 5), only_new);
        near(is.at(10, 16), only_old);
        scene.set(new, "combine", Value::choice("add"));
        scene.set(new, "opacity", Value::Number(50.0));
        near(scene.light().at(30, 16), [0.5, 0.0, 0.5, 1.0]);
    }
}

#[test]
fn on_an_adjustment_layer_it_lies_over_all_below() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    let layer = scene.add(LayerKind::Adjustment);
    let (part, _) = scene.paint_on(layer, Some(layer));
    scene.stroke(part, across(16.0));
    near(scene.light().at(30, 16), RED_SEEN);
    near(scene.light().at(30, 5), WHITE);
}

/// However it is laid on, a paint layer looks the same: right where it is seen, or by way of a picture.
#[test]
fn a_paint_layer_can_have_several_and_all_that_effects_have() {
    let mut scene = Scene::new();
    let (layer, part) = scene.paint_layer();
    near(scene.light().at(30, 16), [0.0; 4]);
    scene.stroke(part, across(16.0));
    near(scene.light().at(30, 16), RED_SEEN);
    let (over, user) = scene.paint_on(layer, Some(layer));
    scene.stroke(over, line([0.0, 0.0, 1.0, 1.0], [[30.0, -9.0], [30.0, 40.0]]));
    near(scene.light().at(30, 16), [0.0, 0.0, 1.0, 1.0]);
    near(scene.light().at(10, 16), RED_SEEN);
    // Now neither of them is the picture itself.
    let id = id_of(part);
    let project = scene.store.project();
    let painting = project.holder(id);
    let effects = project.layer(layer).unwrap().items.of(Family::Effect);
    let lowest = effects.iter().find(|i| project.painting_of(i).map(|p| Thing::Mask(p.id)) == painting).unwrap().id;
    scene.set(Thing::Item(lowest), "amount", Value::Number(50.0));
    near(scene.light().at(10, 16), [0.5, 0.0, 0.0, 0.5]);
    near(scene.light().at(30, 5), [0.0, 0.0, 1.0, 1.0]);
    scene.set(user, "amount", Value::Number(0.0));
    near(scene.light().at(30, 5), [0.0; 4]);
}

#[test]
fn another_effect_alone_on_a_paint_layer_keeps_the_paint() {
    let mut scene = Scene::new();
    let (layer, part) = scene.paint_layer();
    scene.stroke(part, across(16.0));
    let invert = scene.effect(layer, "invert");
    let look = Look { solo: BTreeSet::from([invert]), ..Look::default() };
    let shot = Shot { look, ..scene.shot() };
    near(scene.light_as(&shot).at(30, 16), [0.0, 1.0, 1.0, 1.0]);
}

#[test]
fn it_follows_its_layer_into_space() {
    let (mut scene, layer, _) = painted();
    scene.set(Thing::Layer(layer), "three_d", Value::Bool(true));
    near(scene.light().at(30, 16), RED_SEEN);
    scene.set(Thing::Layer(layer), "rotation_y", Value::Number(50.0));
    let is = scene.light();
    near(is.at(32, 16), RED_SEEN);
    near(is.at(32, 5), WHITE);
}
