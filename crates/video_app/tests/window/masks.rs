//! A mask in the viewer and in Properties.

use crate::bench::Bench;
use app_commands::ViewTool;
use app_project::{Address, Thing, Value};
use egui::{Key, Modifiers};

#[test]
fn a_shape_drawn_on_a_layer_is_a_mask_with_its_parts_in_properties() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(620.0, 330.0);
    bench.window().desk.app.session.view_tool = ViewTool::Ellipse;
    bench.drag([400.0, 180.0], [700.0, 400.0]);
    bench.window().desk.app.session.view_tool = ViewTool::Star;
    bench.drag([500.0, 230.0], [600.0, 330.0]);
    let app = &mut bench.window().desk.app;
    let mask = app.active_mask().unwrap();
    let star = app.shape_items(Thing::Mask(mask))[1].id;
    let at = Address::new(Thing::Item(star), "combine");
    app.set_value(&at, |_| Value::choice("subtract")).unwrap();
    bench.key(Modifiers::NONE, Key::A);
    bench.press(550.0, 230.0);
    let app = &mut bench.window().desk.app;
    assert_eq!(app.point_feather(), Some(0.0));
    app.set_point_feather(60.0).unwrap();
    assert_eq!(app.point_feather(), Some(60.0));
    bench.picture("mask");
    // The last row of the list in the Mask field makes a new one for this effect.
    bench.press(1565.0, 174.0);
    bench.picture("mask_field");
    bench.press(1480.0, 299.0);
    let app = &mut bench.window().desk.app;
    let new = app.active_mask().unwrap();
    assert!(new != mask && app.shape_items(Thing::Mask(new)).len() == 1, "a box around the layer");
}

#[test]
fn a_press_on_the_name_of_a_part_picks_it_and_only_its_mode_opens_the_list() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(620.0, 330.0);
    for (tool, from, to) in
        [(ViewTool::Ellipse, [400.0, 180.0], [700.0, 400.0]), (ViewTool::Star, [500.0, 230.0], [600.0, 330.0])]
    {
        bench.window().desk.app.session.view_tool = tool;
        bench.drag(from, to);
    }
    bench.window().desk.app.session.view_tool = ViewTool::Select;
    let app = &mut bench.window().desk.app;
    let holder = Thing::Mask(app.active_mask().unwrap());
    let parts: Vec<_> = app.shape_items(holder).iter().map(|i| i.id).collect();
    let names = ["Aa", "Bb"];
    for (id, name) in parts.iter().zip(names) {
        app.store.edit("name", app.place(), |e| e.rename(Thing::Item(*id), name)).unwrap();
    }
    app.session.parts.retain(|p| !parts.contains(p));
    bench.settle();
    let exclude = app_labels::text("enum.combine.exclude");
    let places: Vec<_> = names.iter().map(|name| bench.find(name).unwrap()).collect();
    for (n, place) in places.iter().enumerate() {
        bench.press(place.x, place.y);
        assert_eq!(bench.window().desk.app.picked_shapes(holder), [parts[n]], "the name picks it");
        assert_eq!(bench.find(exclude), None, "and opens nothing");
    }
    // The name is also what it is dragged by.
    bench.drag([places[0].x, places[0].y], [places[1].x, places[1].y + 8.0]);
    let order =
        |bench: &mut Bench| -> Vec<_> { bench.window().desk.app.shape_items(holder).iter().map(|i| i.id).collect() };
    assert_eq!(order(&mut bench), [parts[1], parts[0]]);
    let mode = bench.find(app_labels::text("enum.combine.add")).unwrap();
    bench.press(mode.x, mode.y);
    assert!(bench.find(exclude).is_some(), "its mode opens the list");
    bench.picture("mask_mode");
}
