//! The rows with values are made higher by the edge of one of them, all together.

use crate::bench::Bench;
use app_project::{Address, LayerId, Place, Value};
use app_time::Frame;
use egui::{Key, Modifiers, PointerButton, pos2};

const LOW: f32 = 22.0;

/// Two solids, each with its place and its opacity open, all with keyframes. The upper one is made last.
fn two() -> (Bench, [LayerId; 2]) {
    let mut bench = Bench::with(&["layer.new_solid", "layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let layers = [0, 1].map(|n| app.comp().unwrap().draw_order()[n].id);
    let done = app.store.edit("test", Place::default(), |e| {
        for layer in layers {
            for (frame, n) in [(10, 20.0), (50, 90.0), (90, 40.0)] {
                e.set_key(&Address::layer(layer, "position"), Frame(frame), &Value::Pair([n * 10.0, 500.0]))?;
                e.set_key(&Address::layer(layer, "opacity"), Frame(frame), &Value::Number(n))?;
            }
        }
        Ok(())
    });
    done.unwrap();
    app.pick([]);
    for layer in layers {
        for value in ["position", "opacity"] {
            app.open_value(layer, &Address::layer(layer, value));
        }
    }
    // More room for the timeline.
    bench.drag([700.0, 624.0], [700.0, 330.0]);
    bench.settle();
    (bench, layers)
}

fn height(bench: &mut Bench) -> Option<f32> {
    bench.window().desk.app.session.timeline.values_height
}

/// The upper edges of the rows with this value, from the top. The name stands in the middle of the first 22.
fn tops(bench: &Bench, param: &str) -> Vec<f32> {
    let code = format!("param.{param}");
    let mut all: Vec<_> =
        bench.find_all_left_of(app_labels::text(&code), 280.0).iter().map(|at| at.y - LOW / 2.0).collect();
    all.sort_by(f32::total_cmp);
    assert_eq!(all.len(), 2, "{param}");
    all
}

#[test]
fn the_edge_of_one_makes_all_of_them_higher_and_stays_under_the_pointer() {
    let (mut bench, _) = two();
    bench.picture("rows_low");
    let top = tops(&bench, "opacity")[0];
    bench.drag([60.0, top + LOW], [60.0, top + LOW + 38.0]);
    assert_eq!(height(&mut bench), Some(60.0));
    bench.picture("rows_high");
    let (places, opacities) = (tops(&bench, "position"), tops(&bench, "opacity"));
    assert!((opacities[0] - top).abs() < 1.5, "the row he drags stays: {top} {opacities:?}");
    for (place, opacity) in places.iter().zip(&opacities) {
        assert!((opacity - place).abs() > 58.0, "every row is as high: {places:?} {opacities:?}");
    }
    // By the lowest one, over the clips: up is lower, and never lower than it was.
    let last = opacities[1].max(places[1]);
    bench.drag([1000.0, last + 60.0], [1000.0, last - 200.0]);
    assert_eq!(height(&mut bench), Some(LOW));
    let last = tops(&bench, "opacity")[1].max(tops(&bench, "position")[1]);
    bench.drag([1000.0, last + LOW], [1000.0, last + 400.0]);
    assert_eq!(height(&mut bench), Some(120.0));
}

#[test]
fn he_can_change_his_mind_and_backspace_on_the_edge_makes_them_low_again() {
    let (mut bench, layers) = two();
    let before = tops(&bench, "opacity");
    let edge = before[0] + LOW;
    for by_key in [true, false] {
        bench.carry([60.0, edge], [60.0, edge + 50.0]);
        assert_eq!(height(&mut bench), Some(72.0));
        if by_key {
            bench.key(Modifiers::NONE, Key::Escape);
        } else {
            bench.button(PointerButton::Secondary, pos2(60.0, edge + 50.0), true);
            bench.button(PointerButton::Secondary, pos2(60.0, edge + 50.0), false);
        }
        bench.let_go([60.0, edge + 50.0]);
        assert_eq!((height(&mut bench), tops(&bench, "opacity")), (None, before.clone()), "by key: {by_key}");
        assert!(bench.find(app_labels::text("timeline.close_row")).is_none(), "a menu opened");
    }
    bench.drag([60.0, edge], [60.0, edge + 50.0]);
    let kept = |b: &mut Bench| {
        let window = b.window();
        window.shell.kept(&window.desk).timeline.values_height
    };
    assert_eq!(kept(&mut bench), Some(72.0), "it is remembered");
    bench.point(60.0, tops(&bench, "opacity")[0] + 72.0);
    bench.key(Modifiers::NONE, Key::Backspace);
    bench.settle();
    assert_eq!(height(&mut bench), None);
    let app = &mut bench.window().desk.app;
    let keys = |l| app.store.project().prop(&Address::layer(l, "opacity")).unwrap().keys.len();
    assert_eq!(layers.map(keys), [3, 3], "the values are as they were");
}

#[test]
fn a_keyframe_at_the_edge_of_a_low_row_is_still_taken() {
    let (mut bench, layers) = two();
    // The first stands low on the curve, right over the edge.
    let row = tops(&bench, "opacity")[0];
    let x = crate::timeline::x(10);
    bench.press(x, row + LOW - 3.0);
    assert_eq!((height(&mut bench), bench.window().desk.app.session.keys.len()), (None, 1));
    let app = &bench.window().desk.app;
    let first = |l| app.store.project().prop(&Address::layer(l, "opacity")).unwrap().keys.first().unwrap().id;
    assert!(layers.map(first).iter().any(|key| app.session.keys.contains(key)));
}

#[test]
fn in_high_rows_a_box_takes_the_keyframes_where_they_stand() {
    let (mut bench, _) = two();
    bench.window().desk.app.session.timeline.values_height = Some(120.0);
    bench.settle();
    let row = tops(&bench, "opacity")[0];
    let picked = |b: &mut Bench| b.window().desk.app.session.keys.len();
    let [left, right] = [30, 70].map(crate::timeline::x);
    // The middle one stands at the top, the two others at the bottom.
    bench.drag([left, row + 14.0], [right, row + 1.0]);
    assert_eq!(picked(&mut bench), 1);
    let [left, right] = [2, 120].map(crate::timeline::x);
    bench.drag([left, row + 50.0], [right, row + 70.0]);
    assert_eq!(picked(&mut bench), 0, "nothing stands there");
}
