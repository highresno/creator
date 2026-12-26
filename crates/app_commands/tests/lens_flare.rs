//! The light of a Lens Flare and its reflections, as the viewer uses them: press, move, let go.

#![cfg(test)]

use app_commands::{App, HeldKeys, Pointer, Pressed, Registry};
use app_project::schema::{LENS_FLARE, REFLECTION};
use app_project::{Address, Family, ItemId, LayerId, Thing, Value};

const NONE: HeldKeys = HeldKeys { shift: false, ctrl: false, alt: false };

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

/// Solids over the whole comp, each with a flare. All of them are picked.
fn flares(many: usize) -> (App, Vec<(LayerId, ItemId)>) {
    let mut app = App::default();
    for _ in 0..many {
        run(&mut app, "layer.new_solid");
    }
    let layers: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
    let place = app.place();
    let add = |e: &mut app_project::Edit<'_>| {
        layers.iter().map(|l| Ok((*l, e.add_item(Thing::Layer(*l), Family::Effect, LENS_FLARE)?))).collect()
    };
    let all: Vec<_> = app.store.edit("test", place, add).unwrap();
    app.pick(layers);
    app.session.parts = all.iter().map(|(_, effect)| *effect).collect();
    (app, all)
}

fn pointer(at: [f64; 2]) -> Pointer {
    Pointer { at, pixel: 1.0, pressure: 1.0, held: NONE }
}

fn light_of(app: &App, effect: ItemId) -> [f64; 2] {
    app.value_now(&Address::new(Thing::Item(effect), "flare_light")).unwrap().pair().unwrap()
}

fn press(app: &mut App, at: [f64; 2]) -> Pressed {
    app.tool_press(pointer(at), None).unwrap()
}

fn own_rows(app: &App, effect: ItemId) -> Vec<String> {
    let rows = app.rows_in_properties(Thing::Item(effect));
    rows.iter().filter(|s| s.key.starts_with(REFLECTION)).map(|s| s.key.to_string()).collect()
}

/// A place in the comp where there is a reflection, across the middle from the light.
fn reflection(app: &mut App) -> [f64; 2] {
    let [x, y] = app.flare_view(None).unwrap().light.unwrap();
    let [mx, my] = app.comp().unwrap().size.map(|n| f64::from(n) / 2.0);
    let spots = (10..40).map(|n| f64::from(n) / 20.0).map(|n| [x + (mx - x) * n, y + (my - y) * n]);
    let found = spots.into_iter().find(|at| {
        press(app, *at);
        app.picked_reflection().is_some()
    });
    found.expect("no reflection was hit")
}

#[test]
fn the_light_is_dragged_also_outside_the_picture_and_on_all_picked_layers() {
    let (mut app, all) = flares(3);
    let was = light_of(&app, all[0].1);
    let at = app.flare_view(None).unwrap().light.unwrap();
    let steps = app.store.steps();
    let Pressed::Drag(mut drag) = press(&mut app, [at[0] + 3.0, at[1]]) else { panic!("nothing to drag") };
    drag.moved(&mut app, pointer([at[0] - 1497.0, at[1] + 40.0])).unwrap();
    drag.end(&mut app).unwrap();
    for (_, effect) in &all {
        assert_eq!(light_of(&app, *effect), [was[0] - 1500.0, was[1] + 40.0]);
    }
    assert_eq!(app.store.steps(), steps + 1);
    let outside = app.flare_view(None).unwrap().light.unwrap();
    assert!(outside[0] < 0.0, "{outside:?}");
}

#[test]
fn a_reflection_is_picked_and_only_that_one_has_rows() {
    let (mut app, all) = flares(1);
    let (_, effect) = all[0];
    assert!(own_rows(&app, effect).is_empty());
    let at = reflection(&mut app);
    let rows = own_rows(&app, effect);
    assert_eq!(rows.len(), 3);
    let view = app.flare_view(None).unwrap();
    assert!(view.reflections.len() == 1 && view.reflections[0].is_picked && view.reflections[0].edge.len() > 5);
    // Nothing is in the project before he changes something.
    let strength = Address::new(Thing::Item(effect), &rows[0]);
    assert!(app.store.project().prop(&strength).is_none());
    assert_eq!(app.value_now(&strength), Some(Value::Number(100.0)));
    app.set_value(&strength, |_| Value::Number(250.0)).unwrap();
    assert_eq!(app.value_now(&strength), Some(Value::Number(250.0)));
    // Once more in the same place = the one below, or the same one when it lies alone.
    press(&mut app, at);
    assert!(app.picked_reflection().is_some());
    // Another lens has other reflections.
    let glass = Address::new(Thing::Item(effect), "flare_glass");
    app.set_value(&glass, |_| Value::choice("heliar")).unwrap();
    assert!(own_rows(&app, effect).is_empty() && app.picked_reflection().is_none());
    app.set_value(&glass, |_| Value::choice("gauss")).unwrap();
    assert_eq!(app.value_now(&strength), Some(Value::Number(250.0)));
    // What it has now goes to the timeline, and is gone when he sets it back.
    let in_timeline = |app: &App| app.store.project().rows(Thing::Item(effect)).iter().any(|s| s.key == rows[0]);
    assert!(in_timeline(&app));
    app.reset_value(&strength).unwrap();
    assert!(!in_timeline(&app));
}

#[test]
fn a_hidden_one_can_be_found_and_shown_again() {
    let (mut app, all) = flares(1);
    let (_, effect) = all[0];
    let at = reflection(&mut app);
    let hidden = Address::new(Thing::Item(effect), &own_rows(&app, effect)[2]);
    app.set_value(&hidden, |_| Value::Bool(true)).unwrap();
    app.session.reflection = None;
    let mut found = false;
    for _ in 0..60 {
        press(&mut app, at);
        found |= app.flare_view(None).unwrap().reflections.iter().any(|r| r.is_hidden && r.is_picked);
    }
    assert!(found, "it is the last of those that lie there");
}

#[test]
fn a_light_that_follows_a_layer_is_not_dragged_and_a_locked_layer_has_none() {
    let (mut app, all) = flares(1);
    let (layer, effect) = all[0];
    let at = app.flare_view(None).unwrap().light.unwrap();
    run(&mut app, "layer.new_empty");
    let empty = app.selected()[0].id;
    app.pick([layer]);
    app.session.parts = [effect].into();
    let follow = Address::new(Thing::Item(effect), "flare_follow");
    app.set_value(&follow, |_| Value::Ref(Some(Thing::Layer(empty)))).unwrap();
    assert_eq!(app.flare_view(None).unwrap().light, None);
    assert!(!matches!(press(&mut app, at), Pressed::Drag(_)) || light_of(&app, effect)[0] < 0.0);
    let track = app.store.project().layer(layer).unwrap().track;
    app.store.edit("lock", app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert_eq!(app.flare_view(None), None);
}

#[test]
fn one_he_has_not_touched_is_changed_on_all_picked_layers_and_can_have_a_key() {
    let (mut app, all) = flares(3);
    reflection(&mut app);
    let rows = own_rows(&app, app.picked_reflection().unwrap().effect);
    let on = |(_, effect): &(LayerId, ItemId)| Address::new(Thing::Item(*effect), &rows[0]);
    assert_eq!(app.has_key_here(&on(&all[0])), Some(false));
    app.toggle_key(&on(&all[0])).unwrap();
    for one in &all {
        assert_eq!(app.has_key_here(&on(one)), Some(true));
    }
    app.store.undo();
    app.set_value(&on(&all[1]), |_| Value::Number(250.0)).unwrap();
    for one in &all {
        assert_eq!(app.value_now(&on(one)), Some(Value::Number(250.0)));
    }
    // A key on what he has just changed.
    assert!(app.key_what_changed().unwrap());
    assert_eq!(app.has_key_here(&on(&all[2])), Some(true));
}

#[test]
fn with_shift_a_press_is_not_for_the_reflections() {
    let (mut app, _) = flares(1);
    let at = reflection(&mut app);
    app.session.reflection = None;
    app.tool_press(Pointer { held: HeldKeys { shift: true, ..NONE }, ..pointer(at) }, None).unwrap();
    assert!(app.picked_reflection().is_none());
}

#[test]
fn letters_have_a_light_too() {
    let mut app = App::default();
    app.run_expressions(std::sync::Arc::new(app_expr::Scripts));
    run(&mut app, "text.new");
    app.type_in(app_commands::Typed::Write("Sun".into())).unwrap();
    app.end_typing().unwrap();
    let layer = app.session.active.unwrap();
    let place = app.place();
    let effect =
        app.store.edit("test", place, |e| e.add_item(Thing::Layer(layer), Family::Effect, LENS_FLARE)).unwrap();
    app.session.parts = [effect].into();
    app.session.view_tool = app_commands::ViewTool::Select;
    let [left, right] = [0, 2].map(|n| app.layer_corners(layer).unwrap()[n][0]);
    let light = app.flare_view(None).unwrap().light.unwrap();
    assert!(left < light[0] && light[0] < right, "{light:?} {left} {right}");
}
