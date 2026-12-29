//! Small pictures for clips and lists.

use crate::scene::{RED, Scene};
use app_project::content::BrushStroke;
use app_project::{LayerId, LayerKind, Thing, Value};
use app_render::{Small, SmallPicture};
use app_time::Frame;

fn small(scene: &mut Scene, layer: LayerId) -> Option<SmallPicture> {
    let of = Small::Layer(layer);
    scene.renderer.small(scene.store.project(), of, 64, &scene.sources).unwrap()
}

fn at(picture: &SmallPicture, x: usize, y: usize) -> [u8; 4] {
    let start = (y * picture.size[0] as usize + x) * 4;
    [0, 1, 2, 3].map(|i| picture.rgba[start + i])
}

#[test]
fn shapes_fill_the_square_wherever_they_are_on_the_layer() {
    let mut scene = Scene::new();
    let layer = scene.add(LayerKind::Vector);
    assert_eq!(small(&mut scene, layer), None);
    let look = [("size", Value::Pair([2.0, 2.0])), ("fill_color", Value::Color(RED))];
    let shape = scene.shape(Thing::Layer(layer), "rectangle", &look);
    scene.set(Thing::Item(shape), "position", Value::Pair([500.0, 300.0]));
    // Neither the layer's place nor its opacity counts.
    scene.set(Thing::Layer(layer), "opacity", Value::Number(10.0));
    let picture = small(&mut scene, layer).unwrap();
    assert_eq!(at(&picture, 32, 32), [255, 0, 0, 255]);
    assert_eq!(at(&picture, 5, 32), [255, 0, 0, 255]);
    assert_eq!(at(&picture, 1, 32), [0; 4]);
    assert!(picture.is_see_through);
}

#[test]
fn a_comp_and_paint_fill_the_square_from_the_middle() {
    let mut scene = Scene::new();
    let inner = scene.comp;
    scene.solid(RED);
    let (paint, part) = scene.paint_layer();
    let color = [0.0, 0.0, 1.0, 1.0];
    let points = vec![[32.0, 0.0, 1.0], [32.0, 32.0, 1.0]];
    let stroke = BrushStroke { erase: false, size: 8.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color, points };
    scene.stroke(part, stroke);
    let picture = small(&mut scene, paint).unwrap();
    assert_eq!((at(&picture, 32, 32), at(&picture, 10, 32)), ([0, 0, 255, 255], [0; 4]));
    let outer = scene.edit(|e| {
        Ok(e.add_comp(app_project::Name::Word("test".into()), [64, 32], app_time::Fps::FPS_25, app_time::Frame(50)))
    });
    scene.comp = outer;
    let layer = scene.add(LayerKind::Comp { comp: inner });
    let picture = small(&mut scene, layer).unwrap();
    assert_eq!((at(&picture, 32, 32), at(&picture, 2, 2)), ([0, 0, 255, 255], [255, 0, 0, 255]));
    assert!(!picture.is_see_through);
}

#[test]
fn all_of_a_layer_is_in_the_square_when_its_colours_are_counted() {
    let mut scene = Scene::new();
    let layer = scene.solid(RED);
    let of = Small::Whole(layer, Frame(0));
    let picture = scene.renderer.small(scene.store.project(), of, 64, &scene.sources).unwrap().unwrap();
    assert_eq!([at(&picture, 32, 32), at(&picture, 32, 1)], [[255, 0, 0, 255], [0; 4]]);
}

#[test]
fn a_comp_has_its_own_shape_and_all_that_is_in_it() {
    let mut scene = Scene::new();
    scene.solid(RED);
    let [w, h] = scene.store.project().comp(scene.comp).unwrap().size;
    let of = Small::Comp(scene.comp, Frame(0));
    let picture = scene.renderer.small(scene.store.project(), of, w / 2, &scene.sources).unwrap().unwrap();
    assert_eq!(picture.size, [w / 2, h / 2]);
    assert_eq!(at(&picture, 5, 5), [255, 0, 0, 255]);
    assert!(!picture.is_see_through);
}

#[test]
fn a_mask_is_white_where_it_covers_and_all_white_when_it_is_empty() {
    let mut scene = Scene::new();
    let layer = scene.solid(RED);
    let (mask, _) = scene.mask_on(layer, None);
    let Thing::Mask(id) = mask else { panic!("a mask") };
    let taken = |scene: &mut Scene| {
        let of = Small::Mask(id, Frame(0));
        scene.renderer.small(scene.store.project(), of, 32, &scene.sources).unwrap().unwrap()
    };
    let empty = taken(&mut scene);
    assert_eq!([at(&empty, 1, 1), at(&empty, 16, 16)], [[255; 4]; 2]);
    let shape = scene.shape(mask, "rectangle", &[("size", Value::Pair([20.0, 20.0]))]);
    scene.set(Thing::Item(shape), "position", Value::Pair([32.0, 16.0]));
    let drawn = taken(&mut scene);
    assert_eq!([at(&drawn, 16, 16), at(&drawn, 12, 16), at(&drawn, 8, 16)], [[255; 4], [255; 4], [0; 4]]);
}
