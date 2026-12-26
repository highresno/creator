//! Lens Flare in the window: he finds it, drags its light, picks one of its reflections and changes that alone.

use crate::bench::{Bench, Seen};
use app_commands::App;
use app_project::schema::{LENS_FLARE, REFLECTION};
use app_project::{Address, Family, ItemId, Thing, Value};
use egui::{Key, Modifiers};

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

/// Where the white picture begins, and how large a pixel of the comp is on the screen.
fn place_of(seen: &Seen, comp: [u32; 2]) -> impl Fn([f64; 2]) -> [f32; 2] + use<> {
    let [width, height] = seen.size();
    let is_white = |x: u32, y: u32| seen.at(x, y) == [255; 3];
    let long = |y: u32| (0..width).filter(|x| is_white(*x, y)).count();
    let row = (0..height - 20).max_by_key(|y| long(*y)).unwrap();
    let left = (0..width - 40).find(|x| is_white(*x, row) && is_white(x + 20, row)).unwrap();
    let top = (0..height - 20).find(|y| is_white(left + 40, *y) && is_white(left + 40, y + 20)).unwrap();
    let zoom = long(row) as f64 / f64::from(comp[0]);
    move |[x, y]| [(f64::from(left) + x * zoom) as f32, (f64::from(top) + y * zoom) as f32]
}

fn light(bench: &mut Bench, effect: ItemId) -> [f64; 2] {
    app(bench).value_now(&Address::new(Thing::Item(effect), "flare_light")).unwrap().pair().unwrap()
}

#[test]
fn he_drags_the_light_and_changes_one_reflection() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let (solid, size) = {
        let app = app(&mut bench);
        (app.selected()[0].id, app.comp().unwrap().size)
    };
    let color = Address::layer(solid, "solid_color");
    app(&mut bench).set_value(&color, |_| Value::Color([1.0; 4])).unwrap();
    let on_screen = place_of(&bench.picture("lens_flare_place"), size);
    app(&mut bench).set_value(&color, |_| Value::Color([0.0, 0.0, 0.0, 1.0])).unwrap();

    bench.window().desk.run("app.search");
    bench.settle();
    bench.write("optical flares");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    let effect = {
        let on = app(&mut bench).store.project().layer(solid).unwrap().items.of(Family::Effect);
        assert_eq!(on.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(), [LENS_FLARE]);
        on[0].id
    };
    bench.picture("lens_flare_new");

    let middle = size.map(|n| f64::from(n) / 2.0);
    let [x, y] = light(&mut bench, effect);
    let is_at = on_screen([middle[0] + x, middle[1] + y]);
    bench.drag(is_at, [is_at[0] + 60.0, is_at[1] + 20.0]);
    let now = light(&mut bench, effect);
    assert!(now[0] > x + 60.0 && now[1] > y + 20.0, "{now:?} after {x} {y}");

    // Across the middle from the light there is always one.
    let spots = (1..40).map(|n| f64::from(n) / 20.0).map(|n| [middle[0] - now[0] * n, middle[1] - now[1] * n]);
    let found = spots.map(&on_screen).find(|[x, y]| {
        bench.press(*x, *y);
        app(&mut bench).picked_reflection().is_some()
    });
    let [x, y] = found.expect("no reflection was hit");
    let picked = bench.picture("lens_flare_reflection");
    let rows = app(&mut bench).rows_in_properties(Thing::Item(effect));
    let own: Vec<_> = rows.iter().filter(|s| s.key.starts_with(REFLECTION)).map(|s| s.key.to_string()).collect();
    assert_eq!(own.len(), 3);
    let hidden = Address::new(Thing::Item(effect), &own[2]);
    app(&mut bench).set_value(&hidden, |_| Value::Bool(true)).unwrap();
    let without = bench.picture("lens_flare_hidden");
    let is_changed = (0..picked.size()[0]).any(|n| picked.at(n, y as u32) != without.at(n, y as u32));
    assert!(is_changed);
    bench.press(x, y);
    bench.window().desk.run("edit.undo");
    assert_eq!(app(&mut bench).value_now(&hidden), Some(Value::Bool(false)));
}
