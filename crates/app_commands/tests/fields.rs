//! What a field does to everything that is picked, and what new things begin with.

#![cfg(test)]

use app_commands::{App, Part, Registry};
use app_path::{Form, NewShape, add_shape};
use app_project::content::Path;
use app_project::{
    Address, Driver, Family, ItemId, Layer, LayerId, LayerKind, MediaFacts, MediaKind, Name, Span, Thing, Value,
};
use app_time::Frame;

fn app(commands: &[&str]) -> App {
    let (mut app, registry) = (App::default(), Registry::default());
    commands.iter().for_each(|c| registry.run(c, &mut app).unwrap());
    app
}

fn active(app: &App) -> LayerId {
    app.session.active.unwrap()
}

/// A vector layer with so many squares, one after the other from the left. All are picked.
fn squares(count: usize) -> (App, Vec<ItemId>) {
    let mut app = app(&["layer.new_vector"]);
    let holder = Thing::Layer(active(&app));
    let place = app.place();
    let shapes = app.store.edit("set", place, |e| {
        let new = |i: usize| NewShape {
            form: Form::Rectangle,
            position: [100.0 * i as f64, 0.0],
            path: Path::default(),
            size: [50.0, 50.0],
            look: Vec::new(),
        };
        (0..count).map(|i| add_shape(e, holder, new(i))).collect::<Result<Vec<_>, _>>()
    });
    let shapes = shapes.unwrap();
    app.session.parts = shapes.iter().copied().collect();
    (app, shapes)
}

fn at(shape: ItemId, param: &str) -> Address {
    Address::new(Thing::Item(shape), param)
}

fn values(app: &App, shapes: &[ItemId], param: &str) -> Vec<Value> {
    shapes.iter().filter_map(|s| app.value_now(&at(*s, param))).collect()
}

#[test]
fn picked_shapes_change_as_one_and_the_others_do_not() {
    let (mut app, shapes) = squares(3);
    app.session.parts.remove(&shapes[2]);
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    app.set_value(&at(shapes[0], "fill_color"), |_| red.clone()).unwrap();
    let now = values(&app, &shapes, "fill_color");
    assert_eq!(now[..2], [red.clone(), red.clone()]);
    assert_ne!(now[2], red);
    app.store.undo();
    assert!(!values(&app, &shapes, "fill_color").contains(&red), "one step");
}

#[test]
fn a_shape_becomes_a_path_with_its_points_and_a_form_again() {
    let (mut app, shapes) = squares(2);
    let form = at(shapes[0], "form");
    app.set_value(&form, |_| Value::choice("path")).unwrap();
    for path in values(&app, &shapes, "path") {
        let Value::Path(path) = path else { panic!("not a path") };
        assert_eq!(path.contours.iter().map(|c| c.points.len()).sum::<usize>(), 4);
    }
    app.set_value(&form, |_| Value::choice("ellipse")).unwrap();
    assert_eq!(values(&app, &shapes, "size"), [Value::Pair([50.0; 2]), Value::Pair([50.0; 2])]);
}

#[test]
fn a_reset_keeps_the_keys_and_one_number_of_a_pair_goes_alone() {
    let mut app = app(&["layer.new_solid"]);
    let layer = active(&app);
    let (opacity, scale) = (Address::layer(layer, "opacity"), Address::layer(layer, "scale"));
    app.set_value(&opacity, |_| Value::Number(20.0)).unwrap();
    app.toggle_key(&opacity).unwrap();
    app.go_to(Frame(10));
    app.toggle_key(&opacity).unwrap();
    app.set_value(&opacity, |_| Value::Number(60.0)).unwrap();
    app.reset_value(&opacity).unwrap();
    let project = app.store.project();
    assert_eq!(project.prop(&opacity).unwrap().keys.len(), 2);
    assert_eq!(project.value(&opacity, Frame(0)), Some(Value::Number(20.0)));
    assert_eq!(project.value(&opacity, Frame(10)), Some(Value::Number(100.0)));
    app.set_value(&Address::layer(layer, "scale_linked"), |_| Value::Bool(false)).unwrap();
    app.set_value(&scale, |_| Value::Pair([30.0, 40.0])).unwrap();
    app.reset_part(&scale, Some(0)).unwrap();
    assert_eq!(app.value_now(&scale), Some(Value::Pair([100.0, 40.0])));
}

#[test]
fn a_value_that_follows_is_not_reset_and_the_one_it_follows_knows() {
    let mut app = app(&["layer.new_solid"]);
    let layer = active(&app);
    let (opacity, rotation) = (Address::layer(layer, "opacity"), Address::layer(layer, "rotation"));
    assert!(!app.leads(&opacity));
    let driver = Driver { component: None, source: opacity.clone(), source_component: None };
    let place = app.place();
    app.store.edit("set", place, |e| e.add_driver(&rotation, driver)).unwrap();
    assert!(app.leads(&opacity) && !app.leads(&rotation));
    assert!(app.is_as_new(&rotation, None), "nothing to reset");
    app.store.undo();
    assert!(!app.leads(&opacity));
}

#[test]
fn effects_are_sorted_the_same_on_all_picked_layers() {
    let blur = "effect.gaussian_blur";
    let mut app = app(&["layer.new_solid", "layer.new_solid", "layer.select_all", blur, "effect.curves"]);
    let holder = Thing::Layer(active(&app));
    app.sort_parts(holder, Family::Effect, &[1, 0]).unwrap();
    let kinds = |app: &App| -> Vec<Vec<String>> {
        let effects = app.selected().into_iter().map(|l| l.items.of(Family::Effect));
        effects.map(|all| all.iter().map(|i| i.kind.as_str().to_owned()).collect()).collect()
    };
    let sorted = kinds(&app);
    assert_eq!(sorted.len(), 2);
    assert!(sorted.iter().all(|k| k[..] == ["curves", "gaussian_blur"]), "{sorted:?}");
    app.store.undo();
    assert!(kinds(&app).iter().all(|k| k[..] == ["gaussian_blur", "curves"]), "one step");
}

#[test]
fn a_new_solid_has_the_last_colour_he_chose() {
    let mut app = app(&["layer.new_solid"]);
    let green = Value::Color([0.0, 1.0, 0.0, 1.0]);
    let color = Address::layer(active(&app), "solid_color");
    app.set_value(&color, |_| green.clone()).unwrap();
    app.remember(&color);
    Registry::default().run("layer.new_solid", &mut app).unwrap();
    assert_eq!(app.value_now(&Address::layer(active(&app), "solid_color")), Some(green));
}

#[test]
fn the_picture_of_a_layer_shows_the_colour_it_is_made_of() {
    let (mut app, shapes) = squares(3);
    let layer = active(&app);
    app.session.parts.clear();
    let color = |n: f64| Value::Color([n, 0.0, 0.0, 1.0]);
    for (shape, n) in shapes.iter().zip([0.5, 0.2, 0.5]) {
        app.set_value(&at(*shape, "fill_color"), |_| color(n)).unwrap();
    }
    let fill = |n: usize| at(shapes[n], "fill_color");
    assert_eq!(app.inks(layer), [fill(0), fill(2)], "the topmost and those like it");
    app.session.parts = [shapes[1]].into();
    assert_eq!(app.inks(layer), [fill(1)], "the picked one");
    let all = app.inks(layer);
    app.drag_all(&all, &color(0.9)).unwrap();
    app.store.end_drag().unwrap();
    assert_eq!(values(&app, &shapes, "fill_color"), [color(0.5), color(0.9), color(0.5)]);
}

#[test]
fn clips_lose_their_sound_and_get_another_file_all_at_once() {
    let mut app = app(&["comp.new"]);
    let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
    let place = app.place();
    let files = app.store.edit("set", place, |e| {
        let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 9.0, has_sound: true };
        let files = ["a.wav", "b.wav"].map(|name| e.add_media(name, name, facts.clone()));
        for start in [0, 20] {
            let span = Span { start: Frame(start), end: Frame(start + 10) };
            e.add_layer(comp, track, span, LayerKind::Audio { media: files[0] }, Name::Source)?;
        }
        Ok(files)
    });
    let ([_, other], commands) = (files.unwrap(), Registry::default());
    let is_all = |app: &App, like: &dyn Fn(&Layer) -> bool| {
        let all = app.selected();
        all.len() == 2 && all.into_iter().all(|l| like(l))
    };
    commands.run("layer.select_all", &mut app).unwrap();
    commands.run("layer.sound", &mut app).unwrap();
    assert!(is_all(&app, &|l| l.sound_off));
    commands.run("layer.sound", &mut app).unwrap();
    assert!(is_all(&app, &|l| !l.sound_off));
    app.session.media.pick([Thing::Media(other)]);
    commands.run("layer.replace_source", &mut app).unwrap();
    assert!(is_all(&app, &|l| l.kind == LayerKind::Audio { media: other }));
    app.store.undo();
    assert!(is_all(&app, &|l| l.kind != LayerKind::Audio { media: other }), "one step");
}

#[test]
fn only_the_number_that_follows_is_locked() {
    let mut app = app(&["layer.new_solid"]);
    let layer = active(&app);
    let (scale, turn) = (Address::layer(layer, "scale"), Address::layer(layer, "rotation"));
    let driver = Driver { component: Some(0), source: turn, source_component: None };
    app.store.edit("set", app.place(), |e| e.add_driver(&scale, driver)).unwrap();
    assert_eq!([None, Some(0), Some(1)].map(|c| app.follows(&scale, c)), [true, true, false]);
    assert!(app.link_of(&scale).is_some() && app.link_to_change(&scale).is_none(), "the other one stays");
    assert!(app.is_as_new(&scale, Some(1)));
    app.reset_part(&scale, Some(1)).unwrap();
    app.store.undo().unwrap();
    assert!(!app.follows(&scale, None), "putting back what is as new was no step");
    app.store.redo().unwrap();
    app.set_value(&scale, |v| Part::Y.write(v, 40.0, None)).unwrap();
    assert!(!app.is_as_new(&scale, Some(1)));
}

#[test]
fn a_number_pasted_on_one_side_takes_the_linked_one_along() {
    let mut app = app(&["layer.new_solid"]);
    let layer = active(&app);
    app.set_value(&Address::layer(layer, "opacity"), |_| Value::Number(42.0)).unwrap();
    let point = |app: &mut App, param: &str, component| {
        app.session.pointed.value = Some(Address::layer(layer, param));
        app.session.pointed.component = component;
    };
    point(&mut app, "opacity", None);
    Registry::default().run("value.copy_value", &mut app).unwrap();
    point(&mut app, "scale", Some(0));
    Registry::default().run("value.paste_value", &mut app).unwrap();
    assert_eq!(app.value_now(&Address::layer(layer, "scale")), Some(Value::Pair([42.0, 42.0])));
}

#[test]
fn what_one_side_follows_stays_when_the_other_gets_something_to_follow() {
    let mut app = app(&["layer.new_solid"]);
    let layer = active(&app);
    let scale = Address::layer(layer, "scale");
    for (source, side) in [("opacity", 0), ("rotation", 1)] {
        for (param, component, command) in
            [(source, None, "value.copy_value"), ("scale", Some(side), "value.paste_driver")]
        {
            app.session.pointed.value = Some(Address::layer(layer, param));
            app.session.pointed.component = component;
            Registry::default().run(command, &mut app).unwrap();
        }
    }
    let followed: Vec<_> = [0, 1].into_iter().map(|side| app.follows(&scale, Some(side))).collect();
    assert_eq!(followed, [true, true]);
}

#[test]
fn a_size_keeps_its_shape_and_a_place_moves_as_far_when_linked() {
    let (mut app, shapes) = squares(3);
    let size = at(shapes[0], "size");
    app.set_value(&at(shapes[0], "size_linked"), |_| Value::Bool(false)).unwrap();
    app.set_value(&size, |_| Value::Pair([50.0, 100.0])).unwrap();
    app.set_value(&at(shapes[0], "size_linked"), |_| Value::Bool(true)).unwrap();
    let link = app.link_to_change(&size);
    app.set_value(&size, |was| Part::X.write(was, 100.0, link)).unwrap();
    assert_eq!(values(&app, &shapes, "size"), vec![Value::Pair([100.0, 200.0]); 3], "on all that are picked");
    let place = at(shapes[0], "position");
    assert_eq!(app.link_to_change(&place), None, "a place begins with each number alone");
    app.set_value(&at(shapes[0], "position_linked"), |_| Value::Bool(true)).unwrap();
    let link = app.link_to_change(&place);
    app.drag_value(&place, |was| Part::Y.write(was, Part::Y.read(was).unwrap() + 7.0, link)).unwrap();
    app.store.end_drag().unwrap();
    let moved = [0.0, 100.0, 200.0].map(|x| Value::Pair([x + 7.0, 7.0]));
    assert_eq!(values(&app, &shapes, "position"), moved);
    app.store.undo();
    assert_eq!(values(&app, &shapes, "position")[0], Value::Pair([0.0; 2]), "one step");
}

#[test]
fn a_comp_keeps_its_shape_only_when_its_size_is_linked() {
    let mut app = app(&["comp.new"]);
    let comp = app.session.comp.unwrap();
    let size = |app: &App| app.store.project().comp(comp).unwrap().size;
    app.set_comp_size(comp, 0, 1920.0).unwrap();
    app.set_comp_size(comp, 1, 1080.0).unwrap();
    assert_eq!(size(&app), [1920, 1080], "one side alone");
    app.link_comp_size(comp, true).unwrap();
    app.set_comp_size(comp, 0, 1280.0).unwrap();
    assert_eq!(size(&app), [1280, 720]);
    app.drag_comp_size(comp, 1, 100.0).unwrap();
    app.drag_comp_size(comp, 1, 360.0).unwrap();
    app.store.end_drag().unwrap();
    assert_eq!(size(&app), [1920, 1080], "counted from where the drag began");
    app.store.undo();
    app.store.undo();
    app.store.undo();
    assert!(!app.store.project().comp(comp).unwrap().size_linked);
}
