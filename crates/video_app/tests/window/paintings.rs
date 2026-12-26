//! Paint as an effect on a layer: the brush in the viewer, its parts in Properties, its drawings in the timeline.

use crate::bench::Bench;
use app_commands::ViewTool;
use app_project::{Family, Thing};
use app_time::Frame;
use egui::{Key, Modifiers};

#[test]
fn he_paints_on_the_picked_layer_and_its_parts_stand_in_properties_as_those_of_a_mask() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(620.0, 330.0);
    let layer = bench.window().desk.app.session.active.unwrap();
    bench.key(Modifiers::NONE, Key::B);
    bench.window().desk.app.shelf.brushes.color = [1.0, 0.2, 0.0, 1.0];
    let without = bench.picture("paint_on_layer_before");
    bench.drag([450.0, 200.0], [700.0, 380.0]);
    bench.point(620.0, 450.0);
    let with = bench.picture("paint_on_layer");
    let red = |seen: [u8; 3]| i32::from(seen[0]) - i32::from(seen[2]);
    assert!(red(with.at(575, 290)) > red(without.at(575, 290)) + 60, "{:?}", with.at(575, 290));
    let app = &mut bench.window().desk.app;
    assert_eq!((app.session.active, app.comp().unwrap().layers().count()), (Some(layer), 1), "no new layer");
    let effects = app.store.project().layer(layer).unwrap().items.of(Family::Effect);
    let painting = app.painting_of(effects[0].id).unwrap();
    assert_eq!(app.shape_items(Thing::Mask(painting)).len(), 1);
    // Muted, it is gone.
    app.session.parts = [effects[0].id].into();
    app.session.view_tool = ViewTool::Select;
    bench.window().desk.run("part.mute");
    let muted = bench.picture("paint_muted");
    assert!((red(muted.at(575, 290)) - red(without.at(575, 290))).abs() < 6);
}

#[test]
fn the_drawings_of_a_paint_effect_stand_under_it_in_the_timeline() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(620.0, 330.0);
    bench.key(Modifiers::NONE, Key::B);
    bench.window().desk.app.session.auto_key = true;
    for (frame, x) in [(0, 500.0), (60, 600.0), (120, 700.0)] {
        bench.window().desk.app.go_to(Frame(frame));
        bench.settle();
        bench.drag([x, 250.0], [x, 350.0]);
    }
    bench.window().desk.run("km.show_keyed");
    bench.picture("paint_in_timeline");
    let app = &bench.window().desk.app;
    let layer = app.selected()[0].clone();
    let keys = app.rows_of(&layer).len();
    assert!(keys >= 1, "the drawings have a row");
}
