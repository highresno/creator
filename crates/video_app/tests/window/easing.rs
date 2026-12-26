//! The easing panel, and the easing on the rows of the timeline.

use crate::bench::Bench;
use app_commands::App;
use app_commands::keys::Panel;
use app_project::{Address, Ease, KeyId, Swing, SwingKind, Thing, Value};
use app_time::Frame;
use egui::{Key, Modifiers};

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn address(bench: &mut Bench) -> Address {
    let layer = app(bench).session.active.unwrap();
    Address::new(Thing::Layer(layer), "position")
}

fn keys(bench: &mut Bench) -> Vec<KeyId> {
    let at = address(bench);
    app(bench).store.project().prop(&at).unwrap().keys.iter().map(|k| k.id).collect()
}

fn ease(bench: &mut Bench, key: usize) -> Ease {
    let (at, keys) = (address(bench), keys(bench));
    app(bench).store.project().prop(&at).unwrap().ease(keys[key], 0).unwrap()
}

/// A solid that goes to the right and back again, with its row open, the panel shown and the first way picked.
fn scene() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid", "ease.open_panel"]);
    let at = address(&mut bench);
    let app = app(&mut bench);
    app.store
        .edit("setup", app.place(), |e| {
            for (frame, x) in [(10, 300.0), (50, 1500.0), (90, 700.0)] {
                e.set_key(&at, Frame(frame), &Value::Pair([x, 500.0]))?;
            }
            Ok(())
        })
        .unwrap();
    let Thing::Layer(layer) = at.owner else { panic!("not a layer") };
    app.open_value(layer, &at);
    app.go_to(Frame(25));
    let first = keys(&mut bench)[..2].to_vec();
    self::app(&mut bench).session.keys = first.into_iter().collect();
    bench.settle();
    bench
}

/// The curve on the screen: frame 10 at the left, frame 50 at the right.
const FRAMES: [f32; 2] = [1271.0, 1540.0];
/// Overshoot, the second in the second row of what he keeps.
const TILE: [f32; 2] = [1360.0, 585.0];
/// The row of the value, on the way out and on the way back.
const WAYS: [[f32; 2]; 2] = [[460.0, 826.0], [660.0, 826.0]];
const OVERSHOOT: Ease = Ease::Curve([0.5, 0.0, 0.2, 1.45]);

#[test]
fn the_panel_opens_from_the_search_and_shows_the_picked_way() {
    let mut bench = scene();
    let is_seen = |bench: &mut Bench, panel| bench.window().shell.panels().iter().any(|(p, _)| *p == panel);
    assert!(is_seen(&mut bench, Panel::Easing) && is_seen(&mut bench, Panel::Timeline), "the keys stand beside it");
    bench.picture("easing");
    app(&mut bench).session.keys.clear();
    bench.settle();
    bench.picture("easing_nothing");
    let middle = keys(&mut bench)[1];
    app(&mut bench).session.keys = [middle].into();
    app(&mut bench).give_ease(&[Ease::Swing(Swing::new(SwingKind::Bounce))], false).unwrap();
    bench.settle();
    bench.picture("easing_one_key");
    let speed = bench.find(app_labels::text("easing.speed")).unwrap();
    app(&mut bench).session.keys = keys(&mut bench)[1..].iter().copied().collect();
    bench.press(speed.x, speed.y);
    app(&mut bench).give_ease(&[OVERSHOOT], false).unwrap();
    bench.settle();
    bench.picture("easing_speed");
}

#[test]
fn he_pulls_a_handle_also_from_beside_it_and_takes_it_back() {
    let mut bench = scene();
    app(&mut bench).give_ease(&[Ease::Curve([0.5, 0.0, 0.5, 1.0])], false).unwrap();
    bench.settle();
    // Under the middle, a good way from the first handle, which stands at the height of the first key.
    let middle = (FRAMES[0] + FRAMES[1]) / 2.0;
    let quarter = (FRAMES[1] - FRAMES[0]) / 4.0;
    bench.carry([middle, 300.0], [middle + quarter, 300.0]);
    bench.picture("easing_pulled");
    bench.let_go([middle + quarter, 300.0]);
    let Ease::Curve([x1, y1, x2, y2]) = ease(&mut bench, 0) else { panic!("not a curve") };
    assert!((x1 - 0.75).abs() < 0.02 && y1.abs() < 0.02 && [x2, y2] == [0.5, 1.0], "{x1} {y1} {x2} {y2}");
    bench.carry([middle, 300.0], [middle - quarter, 250.0]);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([middle - quarter, 250.0]);
    assert_eq!(ease(&mut bench, 0), Ease::Curve([x1, y1, x2, y2]), "Esc puts it back");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(ease(&mut bench, 0), Ease::Curve([0.5, 0.0, 0.5, 1.0]), "one step for all of it");
}

#[test]
fn a_kept_easing_changes_nothing_until_he_clicks_it() {
    let mut bench = scene();
    bench.point(TILE[0], TILE[1]);
    bench.settle();
    assert_eq!(ease(&mut bench, 0), Ease::LINEAR, "only the pointer is there");
    bench.press(TILE[0], TILE[1]);
    assert!(ease(&mut bench, 0).is_like(&OVERSHOOT));
    assert_eq!(ease(&mut bench, 1), Ease::LINEAR, "only the picked way");
    let before = app(&mut bench).shelf.eases.all().len();
    bench.press_right(TILE[0], TILE[1]);
    bench.picture("easing_tile_menu");
    bench.choose("easing.duplicate");
    let kept = app(&mut bench).shelf.eases.all().to_vec();
    assert_eq!((kept.len(), &kept[6].eases), (before + 1, &kept[5].eases), "the new one stands beside it");
}

#[test]
fn in_the_timeline_he_picks_a_way_and_takes_the_easing_of_another() {
    let mut bench = scene();
    app(&mut bench).give_ease(&[OVERSHOOT], false).unwrap();
    bench.press(WAYS[1][0], WAYS[1][1]);
    let last_two: Vec<_> = keys(&mut bench)[1..].to_vec();
    assert_eq!(app(&mut bench).session.keys.iter().copied().collect::<Vec<_>>(), last_two);
    bench.window().desk.run("ease.pick");
    bench.point(WAYS[0][0], WAYS[0][1]);
    bench.settle();
    bench.picture("easing_picking");
    assert_eq!(ease(&mut bench, 1), Ease::LINEAR, "only the pointer is there");
    bench.press(WAYS[0][0], WAYS[0][1]);
    assert!(ease(&mut bench, 1).is_like(&OVERSHOOT));
    assert!(!app(&mut bench).session.eased.picking);
    assert_eq!(app(&mut bench).session.keys.iter().copied().collect::<Vec<_>>(), last_two, "the same are picked");
    bench.press_right(WAYS[0][0], WAYS[0][1]);
    bench.picture("easing_row_menu");
    bench.choose("command.ease.reverse");
    assert!(!ease(&mut bench, 0).is_like(&OVERSHOOT), "the menu is about the way he pointed at");
    bench.window().desk.run("ease.pick");
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(!app(&mut bench).session.eased.picking);
    // A drag from between two keys still draws a box.
    bench.drag([700.0, 826.0], [500.0, 826.0]);
    assert_eq!(app(&mut bench).session.keys.len(), 1);
}
