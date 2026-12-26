//! The viewer: handles, keys, rulers, guides and menus, with the pointer.
//! A new comp is 3840 x 2160 and lies from 177, 102 to 1040, 588 on the screen, 0.225 points for each of its pixels.

use crate::bench::{Bench, Seen};
use app_commands::Guide;
use app_project::{Address, Axis, ColorView, Thing, Value};
use egui::{Key, Modifiers, PointerButton, pos2};

const MIDDLE: [f32; 2] = [608.0, 345.0];

fn value(bench: &mut Bench, param: &str) -> Value {
    let app = &bench.window().desk.app;
    app.eval().value(&Address::layer(app.session.active.unwrap(), param), app.now().unwrap()).unwrap()
}

fn pair(bench: &mut Bench, param: &str) -> [f64; 2] {
    value(bench, param).pair().unwrap()
}

/// A solid half as large as the comp: its corners are at 392, 224 and 824, 466.
fn small_solid() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "scale");
    app.set_value(&at, |_| Value::Pair([50.0; 2])).unwrap();
    bench.settle();
    bench
}

#[test]
fn a_corner_scales_and_the_right_button_takes_it_back_without_a_menu() {
    let mut bench = small_solid();
    bench.picture("viewer_handles");
    bench.carry([824.0, 466.0], [932.0, 466.0]);
    bench.picture("viewer_scaling");
    let [x, y] = pair(&mut bench, "scale");
    assert!((x - 75.0).abs() < 1.0 && (y - 50.0).abs() < 0.5, "{x} {y}");
    bench.button(PointerButton::Secondary, pos2(932.0, 466.0), true);
    bench.button(PointerButton::Secondary, pos2(932.0, 466.0), false);
    bench.let_go([932.0, 466.0]);
    bench.picture("viewer_scaling_cancelled");
    assert_eq!(pair(&mut bench, "scale"), [50.0; 2]);
    assert_eq!(bench.window().desk.app.selected().len(), 1);
}

#[test]
fn outside_a_corner_turns_and_alt_on_the_anchor_moves_it() {
    let mut bench = small_solid();
    bench.carry([834.0, 476.0], [708.0, 545.0]);
    bench.picture("viewer_turning");
    bench.let_go([708.0, 545.0]);
    let turn = value(&mut bench, "rotation").number().unwrap();
    assert!(turn > 20.0 && turn < 60.0, "{turn}");
    bench.key(Modifiers::CTRL, Key::Z);
    bench.held(Modifiers::ALT);
    bench.carry(MIDDLE, [500.0, 300.0]);
    bench.picture("viewer_anchor");
    bench.let_go([500.0, 300.0]);
    bench.held(Modifiers::NONE);
    let [x, y] = pair(&mut bench, "position");
    assert!((x - 1440.0).abs() < 6.0 && (y - 880.0).abs() < 6.0, "{x} {y}");
}

#[test]
fn g_moves_all_that_is_picked_until_a_click_and_that_click_picks_nothing() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_empty", "layer.select_all"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    bench.point(708.0, 345.0);
    bench.picture("viewer_moving");
    bench.press(708.0, 345.0);
    let app = &bench.window().desk.app;
    assert!(!app.store.is_dragging());
    assert_eq!(app.selected().len(), 2);
    let all = app.target_values("position");
    let places: Vec<_> = all.iter().map(|a| app.eval().value(a, app.now().unwrap()).unwrap().pair().unwrap()).collect();
    assert!(places.iter().all(|[x, y]| (x - 1920.0 - 444.0).abs() < 4.0 && *y == 1080.0), "{places:?}");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(pair(&mut bench, "position"), [1920.0, 1080.0]);
}

#[test]
fn a_number_is_typed_while_it_moves_along_an_axis() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    bench.key(Modifiers::NONE, Key::X);
    bench.write("120");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(pair(&mut bench, "position"), [2040.0, 1080.0]);
    assert!(!bench.window().desk.app.store.is_dragging());
}

#[test]
fn a_click_somewhere_else_ends_g_and_does_nothing_there() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    bench.press(400.0, 740.0);
    let app = &bench.window().desk.app;
    assert!(!app.store.is_dragging());
    assert_eq!((app.selected().len(), app.session.frame.0), (1, 0));
}

#[test]
fn a_guide_is_pulled_out_of_the_ruler_moved_typed_and_dropped() {
    let mut bench = Bench::with(&["layer.new_solid", "view.rulers"]);
    let guides = |bench: &mut Bench| -> Vec<(Axis, i32)> {
        bench.window().desk.app.comp().unwrap().ruler_guides.iter().map(|g| (g.axis, g.at)).collect()
    };
    bench.drag([600.0, 78.0], [600.0, 300.0]);
    let there = guides(&mut bench);
    assert_eq!((there.len(), there[0].0), (1, Axis::Y));
    bench.picture("viewer_ruler_guide");
    bench.press_twice(300.0, 300.0);
    bench.picture("viewer_ruler_guide_typing");
    bench.write("50%");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(guides(&mut bench), [(Axis::Y, 1080)]);
    bench.click(PointerButton::Secondary, pos2(300.0, 355.0));
    bench.picture("viewer_ruler_guide_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.drag([300.0, 355.0], [300.0, 78.0]);
    assert!(guides(&mut bench).is_empty());
}

#[test]
fn guides_menus_and_the_round_menu_look_right() {
    let mut bench = Bench::with(&["layer.new_solid", "guide.thirds", "guide.r239", "guide.spiral", "guide.safe"]);
    bench.press(1194.0, 55.0);
    bench.picture("viewer_guides_menu");
    bench.press(1100.0, 157.0);
    assert_eq!(bench.window().desk.app.session.view.guides.len(), 1);
    assert!(!bench.window().desk.app.session.view.guides.contains(&Guide::Frame(app_commands::Shape::Scope)));
    bench.click(PointerButton::Secondary, pos2(600.0, 300.0));
    bench.picture("viewer_layer_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.click(PointerButton::Secondary, pos2(60.0, 300.0));
    bench.picture("viewer_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press(600.0, 300.0);
    bench.key(Modifiers::NONE, Key::I);
    bench.picture("viewer_key_menu");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.key(Modifiers::NONE, Key::P);
    bench.harness.key_down(Key::Q);
    bench.settle();
    bench.point(600.0, 210.0);
    bench.picture("viewer_tools");
    bench.point(500.0, 300.0);
    bench.harness.key_up(Key::Q);
    bench.settle();
    assert_ne!(bench.window().desk.app.session.view_tool, app_commands::ViewTool::Pen);
}

#[test]
fn the_tool_is_one_picture_with_the_arrow_and_gone_while_he_draws() {
    let mut bench = small_solid();
    let size = |bench: &Bench| {
        let output = bench.harness.output();
        output.platform_output.cursor_image.as_ref().map(|c| c.size[0]).unwrap()
    };
    bench.point(600.0, 300.0);
    let alone = size(&bench);
    bench.window().desk.run("tool.pen");
    bench.settle();
    let with_box = size(&bench);
    assert!(with_box > alone * 2, "{with_box} beside {alone}");
    bench.window().desk.run("tool.rect");
    bench.settle();
    bench.button(PointerButton::Primary, pos2(600.0, 300.0), true);
    bench.settle();
    assert_eq!(size(&bench), alone);
}

#[test]
fn clean_view_hides_what_lies_over_the_picture_and_it_can_not_be_grabbed() {
    let mut bench = small_solid();
    bench.window().desk.run("view.rulers");
    bench.window().desk.run("view.clean");
    bench.settle();
    bench.picture("viewer_clean");
    bench.drag([824.0, 466.0], [932.0, 466.0]);
    assert_eq!(pair(&mut bench, "scale"), [50.0; 2]);
}

#[test]
fn far_in_the_pixels_have_edges_and_far_out_a_layer_has_no_handles() {
    let mut bench = small_solid();
    bench.point(392.0, 224.0);
    bench.key(Modifiers::NONE, Key::Num8);
    bench.wheel(8.0, Modifiers::NONE);
    bench.picture("viewer_pixels");
    bench.key(Modifiers::NONE, Key::F);
    bench.wheel(-40.0, Modifiers::NONE);
    bench.picture("viewer_far_out");
}

#[test]
fn how_colours_are_shown_is_chosen_by_the_right_button_and_stands_in_the_head() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.press_right(60.0, 300.0);
    bench.picture("viewer_color_views");
    // The second row: AgX.
    bench.press(80.0, 344.0);
    let view = |bench: &mut Bench| bench.window().desk.app.comp().unwrap().color_view;
    assert_eq!(view(&mut bench), ColorView::Agx);
    bench.picture("viewer_color_view_in_head");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(view(&mut bench), ColorView::Standard);
}

#[test]
fn guides_have_an_opacity_and_a_colour_and_backspace_puts_them_back() {
    let mut bench = Bench::with(&["comp.new", "guide.thirds"]);
    bench.press(1194.0, 55.0);
    bench.picture("viewer_guides_look");
    let look = |bench: &mut Bench| {
        let view = &bench.window().desk.app.session.view;
        (view.guide_opacity, view.guide_color)
    };
    bench.drag([1150.0, 445.0], [1100.0, 445.0]);
    let (seen, _) = look(&mut bench);
    assert!(seen > 0.5 && seen < 0.95, "{seen}");
    bench.press(1178.0, 480.0);
    bench.picture("viewer_guide_color");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.point(1130.0, 450.0);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(look(&mut bench), (1.0, None));
}

#[test]
fn a_click_picks_the_topmost_and_ctrl_adds_and_nothing_lets_go() {
    let mut bench = small_solid();
    bench.window().desk.run("layer.new_solid");
    bench.settle();
    let picked = |bench: &mut Bench| bench.window().desk.app.selected().len();
    bench.press(300.0, 700.0);
    assert_eq!(picked(&mut bench), 0);
    bench.press(300.0, 300.0);
    let top = bench.window().desk.app.session.active;
    assert_eq!(picked(&mut bench), 1);
    bench.press(MIDDLE[0], MIDDLE[1] + 60.0);
    assert_eq!(bench.window().desk.app.session.active, top);
    let app = &mut bench.window().desk.app;
    let under = app.comp().unwrap().draw_order()[0].id;
    let at = Address::layer(top.unwrap(), "scale");
    app.set_value(&at, |_| Value::Pair([20.0; 2])).unwrap();
    bench.settle();
    bench.held(Modifiers::SHIFT);
    bench.press(430.0, 260.0);
    bench.held(Modifiers::NONE);
    assert_eq!(picked(&mut bench), 2, "the one beneath is added");
    bench.press(430.0, 260.0);
    let app = &bench.window().desk.app;
    assert_eq!((app.selected().len(), app.session.active), (1, Some(under)));
}

#[test]
fn the_keys_for_zoom_and_f_show_as_much_as_they_say() {
    let mut bench = small_solid();
    let zoom = |bench: &mut Bench| f64::from(bench.window().shell.viewer_zoom());
    let whole = zoom(&mut bench);
    bench.point(MIDDLE[0], MIDDLE[1]);
    let keys = [(Key::Num1, 1.0), (Key::Num2, 2.0), (Key::Num4, 4.0), (Key::Num8, 8.0)];
    let small = [(Key::Num2, 0.5), (Key::Num4, 0.25), (Key::Num8, 0.125)];
    let all = keys.map(|k| (Modifiers::NONE, k)).into_iter().chain(small.map(|k| (Modifiers::CTRL, k)));
    for (held, (key, wanted)) in all {
        bench.key(held, key);
        assert!((zoom(&mut bench) - wanted).abs() < 1e-3, "{key:?}: {}", zoom(&mut bench));
    }
    bench.key(Modifiers::NONE, Key::F);
    bench.picture("viewer_framed");
    assert!((zoom(&mut bench) / whole - 2.0).abs() < 0.05, "half as large, so twice as near: {}", zoom(&mut bench));
    for _ in 0..2 {
        bench.harness.key_press(Key::F);
    }
    bench.settle();
    assert!((zoom(&mut bench) - whole).abs() < 1e-3, "twice: the comp");
    let app = &mut bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "position");
    app.set_value(&at, |_| Value::Pair([5760.0, 1080.0])).unwrap();
    bench.window().desk.run("view.frame_all");
    bench.settle();
    bench.picture("viewer_frame_all");
    assert!(zoom(&mut bench) < whole * 0.75);
}

#[test]
fn what_lies_under_and_over_the_picture_is_turned_on_and_off() {
    let mut bench = Bench::with(&["comp.new", "view.pixel_grid"]);
    // Pixels far in, then the dots on the board.
    let look = |bench: &mut Bench, id: &str, name: &str| {
        let before = bench.picture(name);
        bench.window().desk.run(id);
        bench.settle();
        let after = bench.picture(name);
        assert!(before != after, "{id} changes nothing that is seen");
    };
    look(&mut bench, "view.dots", "viewer_dots");
    look(&mut bench, "view.rulers", "viewer_rulers");
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::Num8);
    bench.wheel(8.0, Modifiers::NONE);
    look(&mut bench, "view.pixel_grid", "viewer_pixel_grid");
    look(&mut bench, "view.clean", "viewer_clean_comp");
}

#[test]
fn the_dots_go_with_the_comp_in_the_same_picture() {
    let mut bench = Bench::with(&["comp.new"]);
    // Under the comp, without what lies in the corners of the viewer.
    let part = |seen: &Seen, by: [u32; 2]| -> Vec<[u8; 3]> {
        (592..614).flat_map(|y| (400..900).map(move |x| [x, y])).map(|[x, y]| seen.at(x + by[0], y + by[1])).collect()
    };
    let before = bench.picture("viewer_dots_before");
    let ground = before.at(400, 600);
    assert!(part(&before, [0, 0]).iter().any(|c| *c != ground), "there are dots");
    bench.button(PointerButton::Middle, pos2(600.0, 345.0), true);
    bench.point(607.0, 350.0);
    let after = bench.picture_now("viewer_dots_moved");
    assert!(before != after, "it is moved");
    assert!(part(&before, [0, 0]) == part(&after, [7, 5]), "the dots are where the comp is");
    bench.button(PointerButton::Middle, pos2(607.0, 350.0), false);
}

#[test]
fn every_guide_is_seen() {
    for guide in Guide::ALL {
        let mut bench = Bench::with(&["comp.new"]);
        let before = bench.picture("viewer_guide_none");
        bench.window().desk.run(&format!("guide.{}", guide.code()));
        bench.settle();
        let after = bench.picture(&format!("viewer_guide_{}", guide.code()));
        assert!(before != after, "{guide:?}");
        bench.window().desk.run("guide.off");
        bench.settle();
        assert!(bench.window().desk.app.session.view.guides.is_empty());
    }
}

#[test]
fn guides_are_added_locked_hidden_and_cleared() {
    let mut bench = Bench::with(&["comp.new", "rguide.add_horizontal", "rguide.add_vertical"]);
    let there = |bench: &mut Bench| bench.window().desk.app.comp().unwrap().ruler_guides.clone();
    let both = there(&mut bench);
    assert_eq!(both.iter().map(|g| (g.axis, g.at)).collect::<Vec<_>>(), [(Axis::Y, 1080), (Axis::X, 1920)]);
    bench.window().desk.run("rguide.lock");
    bench.settle();
    bench.drag([300.0, 345.0], [300.0, 500.0]);
    assert_eq!(there(&mut bench), both, "locked");
    let seen = bench.picture("viewer_guides_locked");
    bench.window().desk.run("rguide.show");
    bench.settle();
    assert!(seen != bench.picture("viewer_guides_hidden"));
    assert!(bench.window().desk.why_not("rguide.clear").is_some(), "locked guides stay");
    bench.window().desk.run("rguide.lock");
    bench.window().desk.run("rguide.clear");
    assert!(there(&mut bench).is_empty());
}

#[test]
fn ctrl_catches_on_the_middle_of_the_comp_and_lets_go_without_it() {
    let mut bench = small_solid();
    let app = &mut bench.window().desk.app;
    let at = Address::layer(app.session.active.unwrap(), "position");
    app.set_value(&at, |_| Value::Pair([1800.0, 1080.0])).unwrap();
    bench.settle();
    bench.point(500.0, 300.0);
    bench.key(Modifiers::NONE, Key::G);
    bench.held(Modifiers::CTRL);
    bench.point(524.0, 300.0);
    bench.picture("viewer_caught");
    assert_eq!(pair(&mut bench, "position"), [1920.0, 1080.0]);
    bench.held(Modifiers::NONE);
    bench.point(523.0, 300.0);
    assert_ne!(pair(&mut bench, "position"), [1920.0, 1080.0]);
    bench.key(Modifiers::NONE, Key::Escape);
    assert_eq!(pair(&mut bench, "position"), [1800.0, 1080.0]);
}

#[test]
fn alt_with_g_s_and_r_puts_back_and_i_gives_a_keyframe() {
    let mut bench = small_solid();
    let app = &mut bench.window().desk.app;
    let layer = app.session.active.unwrap();
    app.set_value(&Address::layer(layer, "position"), |_| Value::Pair([900.0, 700.0])).unwrap();
    app.set_value(&Address::layer(layer, "rotation"), |_| Value::Number(30.0)).unwrap();
    bench.point(MIDDLE[0], MIDDLE[1]);
    for key in [Key::G, Key::S, Key::R] {
        bench.key(Modifiers::ALT, key);
    }
    assert_eq!((pair(&mut bench, "position"), pair(&mut bench, "scale")), ([1920.0, 1080.0], [100.0; 2]));
    assert_eq!(value(&mut bench, "rotation"), Value::Number(0.0));
    bench.key(Modifiers::NONE, Key::I);
    bench.press(MIDDLE[0] + 30.0, MIDDLE[1] + 44.0);
    let app = &bench.window().desk.app;
    let keyed = |param| app.store.project().prop(&Address::layer(layer, param)).unwrap().is_animated();
    assert_eq!((keyed("position"), keyed("scale")), (false, true), "the second row");
}

#[test]
fn nothing_is_held_when_the_viewer_is_not_seen_and_each_comp_has_its_own_look() {
    let mut bench = small_solid();
    let run = |bench: &mut Bench, id: &str| {
        bench.window().desk.run(id);
        bench.settle();
    };
    bench.point(MIDDLE[0], 760.0);
    run(&mut bench, "area.maximize");
    run(&mut bench, "layer.move");
    assert!(!bench.window().desk.app.store.is_dragging());
    run(&mut bench, "area.maximize");
    run(&mut bench, "view.zoom_400");
    let first = bench.window().desk.app.session.comp.unwrap();
    run(&mut bench, "comp.new");
    assert!(bench.window().shell.viewer_zoom() < 1.0, "a new one is seen whole");
    bench.window().desk.app.open_comp(first);
    bench.settle();
    assert!((bench.window().shell.viewer_zoom() - 4.0).abs() < 1e-3);
}

#[test]
fn a_locked_guide_is_unlocked_by_its_own_menu_and_one_moved_away_can_come_back() {
    let mut bench = Bench::with(&["comp.new", "view.rulers", "rguide.add_horizontal", "rguide.lock"]);
    let place = bench.window().desk.app.comp().unwrap().ruler_guides[0].at;
    // With the rulers on, the middle of the comp is 10 lower.
    bench.press_right(300.0, 355.0);
    bench.picture("viewer_locked_guide_menu");
    bench.press(330.0, 440.0);
    assert!(!bench.window().desk.app.session.view.ruler_guides_locked);
    bench.drag([300.0, 355.0], [300.0, 75.0]);
    let guides = |bench: &mut Bench| -> Vec<i32> {
        bench.window().desk.app.comp().unwrap().ruler_guides.iter().map(|g| g.at).collect()
    };
    assert!(guides(&mut bench).is_empty());
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(guides(&mut bench), [place], "one step");
}

#[test]
fn the_click_that_ends_a_move_does_not_press_a_button_under_it() {
    let mut bench = small_solid();
    bench.point(MIDDLE[0], MIDDLE[1]);
    bench.key(Modifiers::NONE, Key::G);
    // On 1:1.
    bench.press(77.0, 588.0);
    assert!(!bench.window().desk.app.store.is_dragging());
    assert!(bench.window().shell.viewer_zoom() < 1.0);
}

#[test]
fn an_empty_layer_is_seen_also_when_it_is_not_picked() {
    let mut bench = Bench::with(&["layer.new_empty"]);
    bench.window().desk.run("edit.deselect");
    let seen = bench.picture("empty_layer");
    let middle = (560..620).flat_map(|x| (300..400).map(move |y| (x, y)));
    let violet = middle.filter(|(x, y)| seen.at(*x, *y)[2] > 200).count();
    assert!((14..=40).contains(&violet), "a small cross: {violet}");
}

#[test]
fn the_picture_is_smooth_up_to_400_percent_and_nearer_each_pixel_has_its_edges() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("noise.mov");
    crate::denoise::film(&path);
    let mut bench = Bench::open();
    bench.window().dropped(vec![path]);
    bench.until("the film is in", |bench| bench.window().desk.app.store.project().media().count() == 1);
    let media = bench.window().desk.app.store.project().media().next().unwrap().id;
    bench.window().desk.app.session.media.pick([Thing::Media(media)]);
    bench.window().desk.run("media.new_comp");
    // The lines between the pixels are something else.
    bench.window().desk.app.session.view.pixel_grid = false;
    bench.settle();
    bench.point(MIDDLE[0], MIDDLE[1]);
    // How many of the pixels on the screen are the same as the one beside them.
    let mut same = |key, name| {
        bench.key(Modifiers::NONE, key);
        bench.settle();
        let seen = bench.picture(name);
        let places = (300..340).flat_map(|y| (600..700).map(move |x| (x, y)));
        places.filter(|(x, y)| seen.at(*x, *y) == seen.at(x + 1, *y)).count()
    };
    let (twice, four, eight) = (
        same(Key::Num2, "viewer_200_percent"),
        same(Key::Num4, "viewer_400_percent"),
        same(Key::Num8, "viewer_800_percent"),
    );
    assert!(twice < 800 && four < 1600, "{twice} and {four} of 4000 are alike");
    assert!(eight > 3300, "only {eight} of 4000 are alike");
}
