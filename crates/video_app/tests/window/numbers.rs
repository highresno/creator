//! Numbers he types: on several layers, from one to the next, and what they look like when they are not kept.

use crate::bench::{Bench, Seen};
use app_project::{Address, LayerId, Value};
use app_time::Frame;
use egui::{Key, Modifiers, PointerButton, pos2};

const BOX: f32 = 1560.0;
const OPACITY: f32 = 205.0;

fn value(bench: &mut Bench, layer: LayerId, param: &str) -> Value {
    bench.window().desk.app.value_now(&Address::layer(layer, param)).unwrap()
}

/// Two solids that are both picked. The first one has these.
fn two(set: &[(&str, Value)]) -> (Bench, [LayerId; 2]) {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let last = app.session.active.unwrap();
    let first = app.comp().unwrap().layers().map(|l| l.id).find(|l| *l != last).unwrap();
    app.pick([]);
    for (param, value) in set {
        app.set_value(&Address::layer(first, param), |_| value.clone()).unwrap();
    }
    app.pick([first, last]);
    app.session.active = Some(last);
    bench.settle();
    (bench, [first, last])
}

/// How many points in the row look like this.
fn count(seen: &Seen, y: f32, is_it: impl Fn([u8; 3]) -> bool) -> usize {
    let (top, bottom) = (y as u32 - 14, y as u32 + 14);
    (top..bottom).flat_map(|y| (1400..1590).map(move |x| (x, y))).filter(|(x, y)| is_it(seen.at(*x, *y))).count()
}

fn yellow([r, g, b]: [u8; 3]) -> bool {
    r > 150 && g > 120 && b < 100
}

fn violet([r, g, b]: [u8; 3]) -> bool {
    b > 150 && r > 80 && b - g.min(b) > 50 && b - r.min(b) > 20
}

#[test]
fn a_number_that_is_not_kept_has_a_mark_until_he_moves_on_or_keeps_it() {
    let mut bench = Bench::with(&["layer.new_solid", "key.opacity"]);
    let app = &mut bench.window().desk.app;
    app.session.auto_key = false;
    app.go_to(Frame(25));
    let before = count(&bench.picture("kept"), OPACITY, yellow);
    bench.press(BOX, OPACITY);
    bench.write("60");
    bench.key(Modifiers::NONE, Key::Enter);
    let marked = count(&bench.picture("not_kept"), OPACITY, yellow);
    assert!(marked > before + 20, "{marked} {before}");
    bench.window().desk.app.go_to(Frame(30));
    assert_eq!(count(&bench.picture("moved_on"), OPACITY, yellow), before);
}

#[test]
fn what_he_adds_is_added_to_the_number_of_each_layer() {
    let (mut bench, [first, last]) = two(&[("opacity", Value::Number(50.0))]);
    let numbers = |bench: &mut Bench| [first, last].map(|l| value(bench, l, "opacity").number().unwrap());
    let mut write = |words: &str| {
        bench.press(BOX, OPACITY);
        bench.write(words);
        bench.key(Modifiers::NONE, Key::Enter);
        numbers(&mut bench)
    };
    assert_eq!(write("/2"), [25.0, 50.0]);
    assert_eq!(write("+10"), [35.0, 60.0]);
    assert_eq!(write("10"), [10.0, 10.0]);
}

#[test]
fn a_number_the_picked_layers_do_not_share_is_drawn_softer() {
    let (mut bench, _) = two(&[("opacity", Value::Number(50.0)), ("blend", Value::choice("screen"))]);
    let bright = |[r, g, b]: [u8; 3]| r > 215 && g > 215 && b > 215;
    let mixed = count(&bench.picture("mixed"), OPACITY, bright);
    bench.press(BOX, OPACITY);
    bench.write("100");
    bench.key(Modifiers::NONE, Key::Enter);
    let same = count(&bench.picture("not_mixed"), OPACITY, bright);
    assert!(same > mixed + 5, "{same} {mixed}");
}

#[test]
fn tab_goes_from_number_to_number_and_back() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    bench.press(BOX, OPACITY);
    bench.write("40");
    bench.key(Modifiers::NONE, Key::Tab);
    bench.write("111");
    bench.key(Modifiers::NONE, Key::Tab);
    bench.write("222");
    bench.key(Modifiers::SHIFT, Key::Tab);
    bench.write("333");
    bench.key(Modifiers::SHIFT, Key::Tab);
    bench.picture("tab_back");
    bench.write("50");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(value(&mut bench, layer, "opacity"), Value::Number(50.0));
    assert_eq!(value(&mut bench, layer, "position").numbers()[..2], [333.0, 222.0]);
}

#[test]
fn arrows_and_enter_choose_in_an_open_list() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    let was = value(&mut bench, layer, "blend");
    let at = bench.find(app_labels::text("enum.blend.normal")).unwrap();
    bench.press(at.x, at.y);
    bench.key(Modifiers::NONE, Key::ArrowDown);
    bench.key(Modifiers::NONE, Key::ArrowDown);
    bench.key(Modifiers::NONE, Key::ArrowUp);
    bench.picture("list_by_keys");
    bench.key(Modifiers::NONE, Key::Enter);
    let now = value(&mut bench, layer, "blend");
    assert_ne!(now, was);
    bench.key(Modifiers::NONE, Key::ArrowDown);
    assert_eq!(value(&mut bench, layer, "blend"), now, "the list is closed");
}

#[test]
fn copied_keys_come_back_at_the_playhead() {
    let mut bench = Bench::with(&["layer.new_solid", "key.opacity"]);
    let layer = bench.window().desk.app.session.active.unwrap();
    let at = Address::layer(layer, "opacity");
    let app = &mut bench.window().desk.app;
    app.session.keys = app.store.project().prop(&at).unwrap().keys.iter().map(|k| k.id).collect();
    bench.point(700.0, 800.0);
    bench.key(Modifiers::CTRL, Key::C);
    bench.window().desk.app.go_to(Frame(40));
    bench.settle();
    bench.key(Modifiers::CTRL, Key::V);
    let keys = bench.window().desk.app.store.project().prop(&at).unwrap().keys.clone();
    assert_eq!(keys.iter().map(|k| k.frame.0).collect::<Vec<_>>(), [0, 40]);
}

#[test]
fn every_pair_has_its_link_button_and_so_has_the_size_of_a_comp() {
    let mut bench = Bench::with(&["comp.new"]);
    let (width, height) = (bench.find("3840").unwrap(), bench.find("2160").unwrap());
    let link = [(width.x + height.x) / 2.0, width.y];
    bench.picture("link_comp_off");
    let size = |bench: &mut Bench| bench.window().desk.app.comp().map(|c| (c.size, c.size_linked)).unwrap();
    bench.press(link[0], link[1]);
    bench.settle();
    assert_eq!(size(&mut bench), ([3840, 2160], true), "the numbers stay");
    bench.press(width.x, width.y);
    bench.settle();
    bench.write("1920");
    bench.key(egui::Modifiers::NONE, egui::Key::Enter);
    bench.settle();
    bench.picture("link_comp_on");
    assert_eq!(size(&mut bench), ([1920, 1080], true));

    let mut bench = Bench::with(&["layer.new_solid", "effect.mirror_tile", "effect.corner_pin", "effect.shape"]);
    bench.settle();
    bench.picture("link_effects");
    let mut bench = Bench::with(&["layer.new_solid", "effect.effect_nodes", "nodes.open_panel"]);
    bench.settle();
    for command in ["nodes.add_mirror_tile", "nodes.arrange", "nodes.frame_all"] {
        bench.window().desk.run(command);
        bench.settle();
    }
    bench.picture("link_nodes");
}

#[test]
fn the_mark_of_a_slider_stays_under_the_pointer() {
    let (mut bench, _) = two(&[("opacity", Value::Number(100.0))]);
    let mark = |bench: &mut Bench, name: &str| {
        let seen = bench.picture(name);
        let is_mark = |x: &u32| (208..212).all(|y| violet(seen.at(*x, y)));
        (1400..1590).rev().find(is_mark).unwrap() as f32
    };
    // Low in the box, so that the arrow does not lie over the mark.
    let low = OPACITY + 9.0;
    let before = mark(&mut bench, "slider_mark");
    bench.button(PointerButton::Primary, pos2(BOX, low), true);
    // Past the end and back again too: the mark waits there until the pointer is over it.
    for (to, moved) in [(-30.0, -30.0), (-60.0, -60.0), (25.0, 0.0), (-10.0, -10.0)] {
        bench.point(BOX + to, low);
        let now = mark(&mut bench, "slider_mark_moved");
        assert!((now - before - moved).abs() < 1.6, "{to} points moved it {}", now - before);
    }
    bench.button(PointerButton::Primary, pos2(BOX - 10.0, low), false);
}
