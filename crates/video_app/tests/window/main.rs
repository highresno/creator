//! The whole app, from a click to a picture on the screen.
#![cfg(test)]

mod ai;
mod anything;
mod assets;
mod bench;
mod cancel;
mod choosing;
mod clean_matte;
mod code;
mod code_tools;
mod comps;
mod curves;
mod cutouts;
mod danger;
mod denoise;
mod docking;
mod drawing;
mod easing;
mod empty;
mod export;
mod exposed;
mod fades;
mod fields;
mod files;
mod fonts;
mod framing;
mod grade;
mod journey;
mod lens_flare;
mod masks;
mod media;
mod media_drop;
mod menus;
mod modes;
mod node_fields;
mod nodes;
mod numbers;
mod paintings;
mod parts;
mod pictures;
mod properties;
mod render;
mod rest;
mod row_heights;
mod scenes;
mod settings;
mod small_things;
mod space;
mod speeds;
mod surveys;
mod timeline;
mod timeline_ends;
mod timeline_open;
mod timeline_side;
mod traces;
mod typing;
mod unsaved;
mod updates;
mod viewer;
mod volume;
mod whips;
mod window_frame;

#[path = "../../../app_commands/tests/room_film/mod.rs"]
mod room_film;

use app_time::Frame;
use bench::Bench;
use egui::{Key, Modifiers};

#[test]
fn an_empty_app_opens() {
    Bench::open().picture("empty");
}

#[test]
fn a_new_solid_is_seen_in_the_viewer() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let seen = bench.picture("one_solid");
    assert_ne!(seen.at(610, 330), Bench::open().picture("empty").at(610, 330));
}

#[test]
fn a_layer_in_solo_is_alone_in_the_picture() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_vector"]);
    let all = bench.picture("solo_off").at(610, 330);
    let empty = bench.window().desk.app.selected()[0].id;
    bench.window().desk.app.session.timeline.solo.layers = [empty].into();
    let alone = bench.picture("solo_on").at(300, 200);
    assert_eq!(all[..3], [255, 255, 255]);
    assert_ne!(alone[..3], [255, 255, 255]);
}

#[test]
fn a_clip_dragged_in_the_timeline_moves_in_time_and_undo_brings_it_back() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let start = |bench: &mut Bench| bench.window().desk.app.selected()[0].span.start;
    bench.drag([700.0, 791.0], [800.0, 791.0]);
    assert!(start(&mut bench) > Frame(0));
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(start(&mut bench), Frame(0));
}

#[test]
fn a_click_in_the_viewer_picks_the_layer_and_beside_it_lets_go() {
    let mut bench = Bench::with(&["layer.new_solid", "edit.deselect"]);
    bench.press(600.0, 300.0);
    assert_eq!(bench.window().desk.app.selected().len(), 1);
    bench.press(60.0, 300.0);
    assert!(bench.window().desk.app.selected().is_empty());
}

#[test]
fn a_number_dragged_in_properties_changes_the_layer_as_one_step() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let position = |bench: &mut Bench| {
        let app = &bench.window().desk.app;
        let at = app_project::Address::layer(app.session.active.unwrap(), "position");
        app.eval().value(&at, app.now().unwrap()).unwrap().pair().unwrap()
    };
    let before = position(&mut bench);
    bench.drag([1497.0, 333.0], [1537.0, 333.0]);
    assert!(position(&mut bench)[0] > before[0]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(position(&mut bench), before);
}

#[test]
fn search_adds_an_effect_and_properties_shows_it() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(600.0, 300.0);
    bench.key(Modifiers::CTRL, Key::Space);
    bench.write("gaussian");
    bench.picture("search");
    bench.key(Modifiers::NONE, Key::Enter);
    let effects = bench.window().desk.app.selected()[0].items.of(app_project::Family::Effect).len();
    assert_eq!(effects, 1);
    bench.picture("effects");
}

#[test]
fn a_number_after_the_name_in_a_search_is_how_much_there_is_of_it() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    bench.window().desk.run("layer.select_all");
    bench.settle();
    bench.point(600.0, 300.0);
    bench.key(Modifiers::CTRL, Key::Space);
    bench.write("gaussian 80");
    bench.picture("search_number");
    bench.key(Modifiers::NONE, Key::Enter);
    let app = &bench.window().desk.app;
    assert_eq!(app.selected().len(), 2);
    for layer in app.selected() {
        let effect = layer.items.of(app_project::Family::Effect)[0].id;
        let radius = app_project::Address::new(app_project::Thing::Item(effect), "radius");
        assert_eq!(app.eval().value(&radius, app.now().unwrap()).unwrap().number(), Some(80.0));
    }
    assert_eq!(app.typed_number, None);
}

#[test]
fn search_begins_with_what_he_used_last_and_pinned_in_that_panel() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(600.0, 300.0);
    bench.key(Modifiers::CTRL, Key::Space);
    bench.write("gaussian");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.key(Modifiers::CTRL, Key::Space);
    bench.picture("search_first");
    // The first row is the last one he used: the right button pins it, Enter runs it again.
    bench.click(egui::PointerButton::Secondary, egui::pos2(700.0, 340.0));
    let viewer = Some(app_commands::keys::Panel::Viewer);
    assert_eq!(bench.window().desk.app.habits.pinned(viewer)[0], "effect.gaussian_blur");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(bench.window().desk.app.selected()[0].items.of(app_project::Family::Effect).len(), 2);
}

#[test]
fn the_wheel_zooms_the_viewer_and_alt_goes_through_time() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(600.0, 300.0);
    bench.wheel(2.0, Modifiers::NONE);
    bench.wheel(-3.0, Modifiers::ALT);
    assert_eq!(bench.window().desk.app.session.frame, Frame(3));
    bench.picture("zoomed");
}

#[test]
fn a_click_so_quick_that_it_is_over_in_one_picture_still_counts() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let pos = egui::pos2(900.0, 675.0);
    bench.point(pos.x, pos.y);
    for pressed in [true, false] {
        let (button, modifiers) = (egui::PointerButton::Primary, Modifiers::NONE);
        bench.harness.input_mut().events.push(egui::Event::PointerButton { pos, button, pressed, modifiers });
    }
    bench.settle();
    assert!(bench.window().desk.app.session.frame > Frame(0), "the time ruler never saw it");
}

#[test]
fn what_he_writes_right_after_the_key_for_search_goes_into_the_search() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(600.0, 300.0);
    let press = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let events = &mut bench.harness.input_mut().events;
    events.push(press(Key::Space, Modifiers::CTRL));
    // X alone would delete the layer.
    for (key, letter) in [(Key::X, "x"), (Key::T, "t")] {
        events.extend([press(key, Modifiers::NONE), egui::Event::Text(letter.to_owned())]);
    }
    bench.settle();
    assert_eq!(bench.window().desk.app.selected().len(), 1, "the letter ran as a key");
    bench.picture("search_quick");
}

#[test]
fn a_message_is_seen_and_goes_away_with_a_click() {
    let mut bench = Bench::open();
    bench.window().desk.say("message.failed");
    let seen = bench.picture("message");
    let empty = Bench::open().picture("empty");
    assert_ne!(seen.at(800, 68), empty.at(800, 68));
    bench.press(800.0, 68.0);
    assert_eq!(bench.picture("message_gone").at(790, 56), empty.at(790, 56));
}

#[test]
fn space_plays_and_stops() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.point(800.0, 780.0);
    bench.key(Modifiers::NONE, Key::Space);
    assert!(bench.window().desk.app.session.playing);
    std::thread::sleep(std::time::Duration::from_millis(200));
    bench.settle();
    assert!(bench.window().desk.app.session.frame > Frame(2));
    bench.key(Modifiers::NONE, Key::Space);
    assert!(!bench.window().desk.app.session.playing);
}

#[test]
fn space_twice_plays_again_from_where_he_began_in_every_panel() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let twice = |bench: &mut Bench| {
        // Quicker than `key`, which waits until it has settled.
        let mut quick = || {
            bench.harness.key_press(Key::Space);
            bench.harness.step();
            let session = &bench.window().desk.app.session;
            (session.playing, session.frame)
        };
        let ((first, _), (second, frame)) = (quick(), quick());
        bench.settle();
        (first, second, frame)
    };
    // The timeline and the viewer.
    for (x, y) in [(800.0, 780.0), (800.0, 300.0)] {
        bench.point(x, y);
        bench.window().desk.app.go_to(Frame(40));
        assert!(matches!(twice(&mut bench), (true, false, _)), "it stood still: play and stop");
        bench.window().desk.app.go_to(Frame(40));
        bench.key(Modifiers::NONE, Key::Space);
        bench.window().desk.app.go_to(Frame(180));
        bench.settle();
        let (first, second, frame) = twice(&mut bench);
        assert!(!first && second && (40..80).contains(&frame.0), "it played: stop and again, {frame:?}");
        bench.key(Modifiers::NONE, Key::Space);
        assert!(!bench.window().desk.app.session.playing);
    }
}
