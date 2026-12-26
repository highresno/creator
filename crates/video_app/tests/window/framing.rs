//! Cinebar and Vignette in the window: he finds them, drags them in the picture and sees that it changes.

use crate::bench::Bench;
use app_commands::App;
use app_project::schema::{CINE_BARS, VIGNETTE};
use app_project::{Address, Family, ItemId, Thing, Value};
use egui::{Key, Modifiers, Pos2};

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn add(bench: &mut Bench, words: &str, kind: &str) -> ItemId {
    bench.window().desk.run("app.search");
    bench.settle();
    bench.write(words);
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    let layer = app(bench).selected()[0].id;
    let on = app(bench).store.project().layer(layer).unwrap().items.of(Family::Effect);
    on.iter().find(|i| i.kind.as_str() == kind).unwrap_or_else(|| panic!("{words} did not find {kind}")).id
}

fn value(bench: &mut Bench, effect: ItemId, param: &str) -> Value {
    app(bench).value_now(&Address::new(Thing::Item(effect), param)).unwrap()
}

/// From the comp to the screen: the comp fills the open part of the viewer as wide or as high as it goes.
fn on_screen(bench: &mut Bench) -> impl Fn([f64; 2]) -> [f32; 2] + use<> {
    let size = app(bench).comp().unwrap().size;
    // Without the handles, which lie on the edge.
    app(bench).session.view.clean = true;
    let seen = bench.picture("framing_place");
    app(bench).session.view.clean = false;
    let [width, height] = seen.size();
    let is_white = |x: u32, y: u32| seen.at(x, y) == [255; 3];
    // Properties also shows something white.
    let properties = bench.find(app_labels::text("param.position")).unwrap().x as u32 - 300;
    let long = |y: u32| (0..width.min(properties)).filter(|x| is_white(*x, y)).count();
    let row = (0..height - 20).max_by_key(|y| long(*y)).unwrap();
    let left = (0..width - 40).find(|x| is_white(*x, row) && is_white(x + 20, row)).unwrap();
    let top = (0..height - 20).find(|y| is_white(left + 40, *y) && is_white(left + 40, y + 20)).unwrap();
    let zoom = long(row) as f64 / f64::from(size[0]);
    move |[x, y]| [(f64::from(left) + x * zoom) as f32, (f64::from(top) + y * zoom) as f32]
}

fn white() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let solid = app(&mut bench).selected()[0].id;
    app(&mut bench).set_value(&Address::layer(solid, "solid_color"), |_| Value::Color([1.0; 4])).unwrap();
    bench
}

#[test]
fn he_drags_the_edge_of_the_bars() {
    let mut bench = white();
    let place = on_screen(&mut bench);
    let effect = add(&mut bench, "cinema bars", CINE_BARS);
    let edge = app(&mut bench).framing_view().unwrap().lines[0][0][1];
    let wide = f64::from(app(&mut bench).comp().unwrap().size[0]);
    let before = bench.picture("cinebar_new");
    let [x, y] = place([wide / 4.0, edge]);
    assert_eq!(before.at(x as u32, y as u32 - 8), [0; 3]);
    assert_eq!(before.at(x as u32, y as u32 + 20), [255; 3]);
    bench.drag([x, y], [x, y + 40.0]);
    assert_eq!(value(&mut bench, effect, "bars_format"), Value::choice("own"));
    let after = bench.picture("cinebar_dragged");
    assert_eq!(after.at(x as u32, y as u32 + 20), [0; 3]);
    assert!(bench.find(app_labels::text("param.bars_ratio")).is_some_and(|at: Pos2| at.x > 1200.0));
}

#[test]
fn he_drags_the_centre_and_the_line_of_a_vignette() {
    let mut bench = white();
    let place = on_screen(&mut bench);
    let effect = add(&mut bench, "darken edges", VIGNETTE);
    let view = app(&mut bench).framing_view().unwrap();
    bench.picture("vignette_new");
    let [x, y] = place(view.lines[0][0]);
    bench.drag([x, y], [x - 60.0, y]);
    let midpoint = value(&mut bench, effect, "vignette_midpoint").number().unwrap();
    assert!(midpoint > 52.0, "{midpoint}");
    let [x, y] = place(view.centre.unwrap());
    bench.drag([x, y], [x + 100.0, y + 40.0]);
    let [right, down] = value(&mut bench, effect, "center").pair().unwrap();
    assert!(right > 100.0 && down > 40.0, "{right} {down}");
    // The layer itself has not moved.
    let layer = app(&mut bench).selected()[0].id;
    let is_at = app(&mut bench).value_now(&Address::layer(layer, "position")).unwrap();
    let middle = app(&mut bench).comp().unwrap().size.map(|n| f64::from(n) / 2.0);
    assert_eq!(is_at.pair(), Some(middle));
    bench.picture("vignette_dragged");
}
