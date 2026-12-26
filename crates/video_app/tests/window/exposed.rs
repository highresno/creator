//! Values of a comp that are set by who shows it, in the menus and in Properties.

use crate::bench::Bench;
use app_project::Address;
use egui::{Key, Modifiers, Pos2};

/// Left of this stands everything but Properties.
const PROPERTIES: f32 = 1200.0;

fn in_properties(bench: &Bench, words: &str) -> Pos2 {
    bench.find_all_left_of(words, f32::MAX).into_iter().find(|p| p.x > PROPERTIES).unwrap()
}

/// What the first solid is called.
fn first_solid() -> String {
    format!("{} 1", app_labels::text("name.solid"))
}

/// The colour and the opacity of a solid are exposed from the menu of a value, and he stands in its comp.
fn inside() -> Bench {
    let mut bench = Bench::with(&["comp.new", "layer.new_solid", "layer.precompose", "layer.open_comp"]);
    let solid = bench.window().desk.app.comp().unwrap().layers().next().unwrap().id;
    for param in ["solid_color", "opacity"] {
        let at = Address::layer(solid, param);
        let app = &mut bench.window().desk.app;
        app.store.edit("value.expose", app_project::Place::default(), |e| e.expose(&at).map(|_| ())).unwrap();
    }
    bench.settle();
    bench
}

#[test]
fn a_comp_says_what_is_exposed_and_can_name_it() {
    let mut bench = inside();
    bench.window().desk.run("layer.select_none");
    bench.settle();
    bench.picture("exposed_inside");
    let at = in_properties(&bench, app_labels::text("param.opacity"));
    bench.press_twice(at.x, at.y);
    bench.write("Strength");
    bench.key(Modifiers::NONE, Key::Enter);
    let comp = bench.window().desk.app.comp().unwrap().clone();
    assert_eq!(app_labels::name(&comp.inputs[1].name, None), "Strength");
    let [first, last] = [in_properties(&bench, "Strength"), in_properties(&bench, &first_solid())];
    bench.drag(first.into(), [last.x, last.y - 12.0]);
    let sorted = bench.window().desk.app.comp().unwrap().clone();
    assert_eq!(sorted.inputs[0], comp.inputs[1]);
    bench.picture("exposed_sorted");
}

#[test]
fn a_value_is_exposed_from_its_menu() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let at = in_properties(&bench, app_labels::text("param.opacity"));
    bench.press_right(at.x, at.y);
    bench.picture("expose_menu");
    bench.choose("command.value.expose");
    assert_eq!(bench.window().desk.app.comp().unwrap().inputs.len(), 1);
    bench.picture("exposed_dot");
    let at = in_properties(&bench, app_labels::text("param.opacity"));
    bench.press_right(at.x, at.y);
    bench.choose("command.value.unexpose");
    assert!(bench.window().desk.app.comp().unwrap().inputs.is_empty());
}

#[test]
fn a_layer_that_shows_the_comp_sets_it_for_itself() {
    let mut bench = inside();
    let inner = bench.window().desk.app.session.comp.unwrap();
    let project = bench.window().desk.app.store.project().clone();
    let outer = project.comps().find(|c| c.id != inner && c.layers().count() > 0).unwrap();
    let layer = outer.layers().next().unwrap().id;
    bench.window().desk.app.open_comp(outer.id);
    bench.window().desk.run("layer.select_all");
    assert_eq!(bench.window().desk.app.targets(), [layer]);
    bench.settle();
    bench.picture("exposed_outside");
    let _ = in_properties(&bench, &first_solid());
}
