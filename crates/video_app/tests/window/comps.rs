//! Comps in comps, the way in to them over the picture, and the tabs.

use crate::bench::Bench;
use app_project::{CompId, Thing};
use egui::{Key, Modifiers};

/// A solid of 600 pixels in a comp that lies in another. He is in the outer one.
fn nested() -> Bench {
    let mut bench =
        Bench::with(&["comp.new", "layer.new_solid", "layer.new_solid", "layer.precompose", "view.frame_comp"]);
    bench.window().desk.app.go_to(app_time::Frame(12));
    bench.settle();
    bench
}

fn comp(bench: &mut Bench) -> CompId {
    bench.window().desk.app.session.comp.unwrap()
}

/// The middle of the viewer, away from handles.
const PICTURE: [f32; 2] = [520.0, 300.0];

#[test]
fn the_name_over_the_viewer_is_changed_there() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.picture("viewer_name");
    bench.press_twice(95.0, 55.0);
    bench.picture("viewer_name_open");
    bench.write("Opening");
    bench.key(Modifiers::NONE, Key::Enter);
    let app = &bench.window().desk.app;
    assert_eq!(app_labels::name(&app.comp().unwrap().name, None), "Opening");
}

#[test]
fn a_double_click_goes_in_and_the_path_goes_back() {
    let mut bench = nested();
    let main = comp(&mut bench);
    bench.picture("path_main");
    let panels = bench.window().shell.panels();
    let viewer = panels.iter().find(|(p, _)| p.code() == "viewer").unwrap().1;
    bench.press_twice(PICTURE[0], PICTURE[1]);
    let inner = comp(&mut bench);
    assert_ne!(inner, main, "a double-click on a comp layer opens its comp");
    assert_eq!(bench.window().desk.app.session.frame, app_time::Frame(12));
    bench.point(1200.0, 860.0);
    bench.picture("path_inner");
    // The first pill, right under the head of the panel.
    let row = viewer.top() + 28.0 + 17.0;
    bench.press(viewer.left() + 30.0, row);
    assert_eq!(comp(&mut bench), main);
    bench.picture("path_back");
    let way = bench.window().desk.app.route();
    assert_eq!(way.len(), 2, "the path stands still: {way:?}");
}

#[test]
fn a_tab_is_dragged_to_another_place_and_renamed_where_it_stands() {
    let mut bench = Bench::with(&["comp.new", "comp.new", "comp.new"]);
    let before = bench.window().desk.app.open_comps();
    let modes = bench.after_modes();
    bench.carry([90.0 + modes, 20.0], [330.0 + modes, 20.0]);
    bench.picture("comp_tab_dragged");
    bench.let_go([330.0 + modes, 20.0]);
    let after = bench.window().desk.app.open_comps();
    assert_ne!(after, before);
    assert_eq!(after.iter().copied().collect::<std::collections::BTreeSet<_>>().len(), 3);
    assert_ne!(after[0], before[0]);
    bench.press_twice(94.0 + modes, 20.0);
    bench.write("Titles");
    bench.key(Modifiers::NONE, Key::Enter);
    let project = bench.window().desk.app.store.project().clone();
    assert_eq!(app_labels::thing(&project, Thing::Comp(after[0])), "Titles");
}

#[test]
fn a_layout_is_dragged_to_another_place() {
    let mut bench = Bench::with(&["comp.new"]);
    let names = |bench: &mut Bench| bench.window().shell.layouts();
    let before = names(&mut bench);
    let painter = bench.harness.ctx.debug_painter();
    let wide = |name: &String| app_ui_kit::paint::width(&painter, name, app_ui_kit::tokens::Type::Menu) + 26.0;
    let end = 1600.0 - 3.0 * app_ui_kit::tokens::WINDOW_BUTTON;
    let first = end - 6.0 - before.iter().map(wide).sum::<f32>() + 20.0;
    bench.drag([first, 20.0], [end - 30.0, 20.0]);
    let after = names(&mut bench);
    let mut last = before.clone();
    last.rotate_left(1);
    assert_eq!(after, last);
    bench.picture("layouts_sorted");
}
