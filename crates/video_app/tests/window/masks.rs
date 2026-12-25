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
