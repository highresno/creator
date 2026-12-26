//! The edges of Cinebar and the line and centre of Vignette, as the viewer uses them: press, move, let go.

#![cfg(test)]

use app_commands::{App, HeldKeys, Pointer, Pressed, Registry};
use app_project::schema::{CINE_BARS, VIGNETTE};
use app_project::{Address, Family, ItemId, LayerId, Thing, Value};

const NONE: HeldKeys = HeldKeys { shift: false, ctrl: false, alt: false };

/// Solids over the whole comp, each with this effect. All of them are picked.
fn with(kind: &str, many: usize) -> (App, Vec<(LayerId, ItemId)>) {
    let mut app = App::default();
    for _ in 0..many {
        Registry::default().run("layer.new_solid", &mut app).unwrap();
    }
    let layers: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
    let place = app.place();
    let add = |e: &mut app_project::Edit<'_>| {
        layers.iter().map(|l| Ok((*l, e.add_item(Thing::Layer(*l), Family::Effect, kind)?))).collect()
    };
    let all: Vec<_> = app.store.edit("test", place, add).unwrap();
    app.pick(layers);
    app.session.parts = all.iter().map(|(_, effect)| *effect).collect();
    (app, all)
}

fn pointer(at: [f64; 2]) -> Pointer {
    Pointer { at, pixel: 1.0, pressure: 1.0, held: NONE }
}

fn value(app: &App, effect: ItemId, param: &str) -> Value {
    app.value_now(&Address::new(Thing::Item(effect), param)).unwrap()
}

fn drag(app: &mut App, from: [f64; 2], to: [f64; 2]) {
    let Pressed::Drag(mut drag) = app.tool_press(pointer(from), None).unwrap() else { panic!("nothing to drag") };
    drag.moved(app, pointer([from[0], from[1] + 50.0])).unwrap();
    drag.moved(app, pointer(to)).unwrap();
    drag.end(app).unwrap();
}

#[test]
fn an_edge_of_the_bars_is_dragged_and_the_format_is_then_his_own_on_all_picked_layers() {
    let (mut app, all) = with(CINE_BARS, 3);
    let [w, h] = app.comp().unwrap().size.map(f64::from);
    let view = app.framing_view().unwrap();
    let edge = view.lines[1][0][1];
    assert!((h - 2.0 * (h - edge) - w / 2.39).abs() <= 1.0, "{edge}");
    let steps = app.store.steps();
    // The lower one, 40 pixels up: the upper one comes 40 pixels down.
    drag(&mut app, [w / 3.0, edge], [w / 3.0 + 9.0, edge - 40.0]);
    assert_eq!(app.store.steps(), steps + 1);
    for (_, effect) in &all {
        assert_eq!(value(&app, *effect, "bars_format"), Value::choice("own"));
        assert_eq!(value(&app, *effect, "bars_ratio"), value(&app, all[0].1, "bars_ratio"));
    }
    let lines = app.framing_view().unwrap().lines;
    assert!((lines[0][0][1] - (h - edge) - 40.0).abs() < 5.0, "{lines:?}");
    assert!((lines[1][0][1] - (edge - 40.0)).abs() < 5.0, "{lines:?}");
    app.store.undo();
    assert_eq!(value(&app, all[0].1, "bars_format"), Value::choice("2_39"));
}

#[test]
fn bars_beside_the_picture_are_dragged_sideways_and_none_are_there_to_drag_when_they_are_out() {
    let (mut app, all) = with(CINE_BARS, 1);
    let of = |param: &str| Address::new(Thing::Item(all[0].1), param);
    app.set_value(&of("bars_format"), |_| Value::choice("1_1")).unwrap();
    let edge = app.framing_view().unwrap().lines[0][0][0];
    drag(&mut app, [edge, 300.0], [edge + 60.0, 300.0]);
    let now = app.framing_view().unwrap().lines[0][0][0];
    assert!((now - edge - 60.0).abs() < 8.0, "{edge} {now}");
    app.set_value(&of("bars_amount"), |_| Value::Number(0.0)).unwrap();
    assert!(app.framing_view().is_none());
}

#[test]
fn the_centre_and_the_line_of_a_vignette_are_dragged_on_all_picked_layers() {
    let (mut app, all) = with(VIGNETTE, 3);
    let view = app.framing_view().unwrap();
    let (centre @ [x, y], [side, _]) = (view.centre.unwrap(), view.lines[0][0]);
    drag(&mut app, [side, y], [side - 120.0, y]);
    let now = app.framing_view().unwrap().lines[0][0][0];
    assert!((side - now - 120.0).abs() < 12.0, "{side} {now}");
    drag(&mut app, centre, [x + 200.0, y - 30.0]);
    for (_, effect) in &all {
        assert_eq!(value(&app, *effect, "center"), Value::Pair([200.0, -30.0]));
        assert!(value(&app, *effect, "vignette_midpoint").number().unwrap() > 50.0);
    }
    // Something else picked, or a clean picture: nothing is shown.
    app.session.parts.clear();
    assert!(app.framing_view().is_none() && !app.is_on_effect(&pointer([x + 200.0, y - 30.0])));
}
