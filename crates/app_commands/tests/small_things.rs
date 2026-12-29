//! Small things that were a little wrong, one test for each: what undo brings back, what a drag lands on, and what is
//! grey because it would do nothing.

#![cfg(test)]

use app_commands::cuts::{Cut, End, plan};
use app_commands::holding::{Change, Given};
use app_commands::{App, HeldKeys, Pointer, Pressed, Registry, Typed, ViewTool};
use app_project::graph::kind;
use app_project::{
    Address, Expression, Family, FileAbout, LayerId, MediaFacts, MediaKind, Name, NewMedia, Prop, Socket, Thing, Value,
};
use app_time::Frame;
use std::sync::Arc;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn grey(app: &App, id: &str) -> Option<&'static str> {
    Registry::default().why_not(id, app).map(|r| r.0)
}

fn app(commands: &[&str]) -> App {
    let mut app = App::default();
    commands.iter().for_each(|id| run(&mut app, id));
    app
}

fn layers(app: &App) -> Vec<LayerId> {
    app.comp().unwrap().layers().map(|l| l.id).collect()
}

fn picked(app: &App) -> Vec<LayerId> {
    app.session.picked.iter().copied().collect()
}

fn set(app: &mut App, layer: LayerId, param: &str, value: Value) {
    let at = Address::layer(layer, param);
    app.store.edit("set", app.place(), |e| e.prop(&at).map(|p| *p = Prop::fixed(value))).unwrap();
}

fn pair(app: &App, layer: LayerId, param: &str) -> [f64; 2] {
    app.value_now(&Address::layer(layer, param)).unwrap().pair().unwrap()
}

fn change(app: &mut App, change: Change) {
    app.held_layers().unwrap().change(app, "step.move", change).unwrap();
    app.store.end_drag().unwrap();
}

/// Where the anchor of a layer is seen.
fn seen(app: &App, layer: LayerId) -> [f64; 2] {
    let pivot = pair(app, layer, "anchor");
    app.eval().layer_matrix(layer, app.now().unwrap()).point(pivot)
}

fn near(a: [f64; 2], b: [f64; 2]) {
    assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6, "{a:?} is not {b:?}");
}

fn said(app: &App) -> Vec<&'static str> {
    app.notices.iter().map(|n| n.label).collect()
}

fn driven(app: &mut App, layer: LayerId, source: &str) {
    app.run_expressions(Arc::new(app_expr::Scripts));
    let code = Expression { source: source.to_owned(), refs: vec![], enabled: true, seed: None };
    let at = Address::layer(layer, "position");
    app.store.edit("code", app.place(), |e| e.prop(&at).map(|p| p.expression = Some(code))).unwrap();
}

// ---------- what undo brings back ----------

#[test]
fn what_was_picked_and_where_the_playhead_stood_come_back() {
    let mut a = app(&["layer.new_solid", "layer.new_solid", "layer.select_all"]);
    let two = picked(&a);
    a.go_to(Frame(40));
    run(&mut a, "layer.split");
    run(&mut a, "edit.undo");
    assert_eq!(picked(&a), two, "the halves are gone, and the whole ones are picked again");
    run(&mut a, "layer.ripple_start");
    assert_eq!(a.session.frame, Frame(0));
    run(&mut a, "edit.undo");
    assert_eq!(a.session.frame, Frame(40));
    run(&mut a, "edit.redo");
    assert_eq!(a.session.frame, Frame(0));
}

#[test]
fn solo_comes_back_with_the_layer_that_had_it() {
    let mut a = app(&["layer.new_solid", "layer.new_solid"]);
    let one = layers(&a)[0];
    a.pick([one]);
    run(&mut a, "layer.solo");
    let solo = a.session.timeline.solo.layers.clone();
    assert!(solo.contains(&one));
    run(&mut a, "layer.precompose");
    run(&mut a, "edit.undo");
    assert_eq!(a.session.timeline.solo.layers, solo);
}

#[test]
fn undo_says_which_kind_of_cut_it_was() {
    let names: std::collections::BTreeSet<_> =
        [Cut::Trim(End::Start), Cut::Ripple(End::Start), Cut::Roll(End::Start), Cut::Slip, Cut::Slide]
            .into_iter()
            .map(|cut| {
                let mut a = app(&["layer.new_solid"]);
                a.go_to(Frame(30));
                let (clips, project) = (layers(&a), a.store.project().clone());
                let by = plan(&project, a.comp().unwrap(), &clips, (Cut::Trim(End::Start), Frame(5)), &|_| false);
                a.cut_clips(cut, &by).unwrap();
                a.store.next_undo().unwrap().name
            })
            .collect();
    assert_eq!(names.len(), 5, "{names:?}");
}

#[test]
fn what_is_marked_in_a_text_comes_back_with_the_words() {
    let mut a = app(&["text.new"]);
    a.type_in(Typed::Write("Hello there".to_owned())).unwrap();
    a.rest_typing();
    a.mark(6, 11);
    // The window does this for every picture.
    a.look_after_typing().unwrap();
    a.type_in(Typed::Write("you".to_owned())).unwrap();
    assert_eq!(a.typing().unwrap().marked(), 9..9);
    a.store.undo();
    a.look_after_typing().unwrap();
    assert_eq!(a.typing().unwrap().marked(), 6..11);
}

// ---------- where a change lands ----------

#[test]
fn a_number_goes_just_as_far_and_the_hand_lands_on_whole_pixels() {
    let mut a = app(&["layer.new_solid"]);
    let layer = layers(&a)[0];
    let was = pair(&a, layer, "position");
    change(&mut a, Change::Move([12.5, 0.0], Given::Number));
    near(pair(&a, layer, "position"), [was[0] + 12.5, was[1]]);
    a.store.undo();
    change(&mut a, Change::Move([12.6, 0.0], Given::Hand));
    near(pair(&a, layer, "position"), [was[0] + 13.0, was[1]]);
}

#[test]
fn a_layer_in_a_large_parent_follows_the_pointer() {
    let mut a = app(&["layer.new_empty", "layer.new_solid"]);
    let [parent, child] = layers(&a)[..] else { panic!() };
    a.store.edit("tie", a.place(), |e| e.set_parent(child, Some(parent), Frame(0))).unwrap();
    set(&mut a, parent, "scale", Value::Pair([1000.0; 2]));
    a.pick([child]);
    let was = seen(&a, child);
    change(&mut a, Change::Move([34.0, 13.0], Given::Hand));
    near(seen(&a, child), [was[0] + 34.0, was[1] + 13.0]);
}

#[test]
fn a_layer_with_no_size_can_grow_again() {
    let mut a = app(&["layer.new_solid"]);
    let layer = layers(&a)[0];
    set(&mut a, layer, "scale", Value::Pair([0.0, 100.0]));
    change(&mut a, Change::Grow([1.5, 1.0]));
    assert_eq!(pair(&a, layer, "scale"), [50.0, 100.0]);
}

#[test]
fn a_shape_of_no_width_is_not_made() {
    let mut a = app(&["comp.new"]);
    a.session.view_tool = ViewTool::Rectangle;
    let at = |x, y| Pointer { at: [x, y], pixel: 1.0, pressure: 1.0, held: HeldKeys::default() };
    for to in [[100.0, 400.0], [400.0, 100.0], [400.0, 400.0]] {
        let Pressed::Drag(mut drag) = a.tool_press(at(100.0, 100.0), None).unwrap() else { panic!() };
        drag.moved(&mut a, at(to[0], to[1])).unwrap();
        drag.end(&mut a).unwrap();
    }
    assert_eq!(a.comp().unwrap().layers().count(), 1, "only the last one covers anything");
}

#[test]
fn a_line_drawn_with_the_pen_has_its_anchor_in_the_middle() {
    let mut a = app(&["comp.new"]);
    a.session.view_tool = ViewTool::Pen;
    for [x, y] in [[100.0, 100.0], [300.0, 100.0], [300.0, 400.0]] {
        let at = Pointer { at: [x, y], pixel: 1.0, pressure: 1.0, held: HeldKeys::default() };
        let Pressed::Drag(drag) = a.tool_press(at, None).unwrap() else { panic!() };
        drag.end(&mut a).unwrap();
    }
    let layer = layers(&a)[0];
    assert_eq!([pair(&a, layer, "anchor"), pair(&a, layer, "position")], [[200.0, 250.0]; 2]);
    near(seen(&a, layer), [200.0, 250.0]);
}

#[test]
fn a_layer_led_by_code_stays_where_it_is_seen_or_he_is_told() {
    let mut a = app(&["layer.new_empty", "layer.new_solid"]);
    let [parent, child] = layers(&a)[..] else { panic!() };
    // The parent is where its code puts it, and that is what the child must be counted from.
    driven(&mut a, parent, "[300, 200]");
    let was = seen(&a, child);
    a.store.edit("tie", a.place(), |e| e.set_parent(child, Some(parent), Frame(0))).unwrap();
    near(seen(&a, child), was);

    let mut a = app(&["layer.new_empty", "layer.new_solid"]);
    let [parent, child] = layers(&a)[..] else { panic!() };
    driven(&mut a, child, "[300, 200]");
    a.pick([child]);
    a.set_parent(Some(parent)).unwrap();
    assert!(said(&a).contains(&"message.place_is_worked_out"), "{:?}", said(&a));
}

// ---------- copies, cutting and pasting ----------

#[test]
fn copies_of_what_he_has_named_get_a_number_behind_it() {
    let mut a = app(&["layer.new_solid"]);
    let layer = layers(&a)[0];
    a.store.edit("name", a.place(), |e| e.layer(layer).map(|l| l.name = l.name.renamed("Sign"))).unwrap();
    run(&mut a, "layer.duplicate");
    run(&mut a, "layer.duplicate");
    let names = |a: &App| {
        let of =
            |l: &app_project::Layer| if let Name::Renamed { text, .. } = &l.name { text.clone() } else { panic!() };
        let mut names: Vec<_> = a.comp().unwrap().layers().map(|l| of(l)).collect();
        names.sort();
        names
    };
    assert_eq!(names(&a), ["Sign", "Sign 2", "Sign 3"]);
}

#[test]
fn a_clip_that_is_cut_and_pasted_is_still_what_others_hang_on() {
    let mut a = app(&["layer.new_empty", "layer.new_solid"]);
    let [parent, child] = layers(&a)[..] else { panic!() };
    a.store.edit("tie", a.place(), |e| e.set_parent(child, Some(parent), Frame(0))).unwrap();
    a.pick([parent]);
    run(&mut a, "layer.cut");
    assert_eq!(a.store.project().layer(child).unwrap().parent, None);
    run(&mut a, "layer.paste");
    assert_eq!(a.store.project().layer(child).unwrap().parent, Some(parent));
    run(&mut a, "layer.paste");
    assert_eq!(a.comp().unwrap().layers().count(), 3, "the second time it is a copy");
}

#[test]
fn he_is_told_when_a_picture_goes_that_only_a_node_shows() {
    let mut a = app(&["layer.new_solid", "nodes.new_graph", "nodes.add_image"]);
    let facts = MediaFacts { kind: MediaKind::Image, size: [10, 10], fps: None, seconds: 0.0, has_sound: false };
    let file = NewMedia { path: "/a/s.png".into(), facts, about: FileAbout::default(), color_profile: None };
    let media = a.store.edit("import", a.place(), |e| Ok(e.add_files(vec![file], None, 0)[0])).unwrap();
    let node = a.open_graph().unwrap().items.of(Family::Node).iter().find(|n| n.kind.as_str() == "image").unwrap().id;
    let field = a.open_graph().unwrap().node(node).unwrap().params.iter();
    let field =
        field.filter(|(_, p)| matches!(p.base, Value::Ref(_))).map(|(k, _)| k.as_str().to_owned()).next().unwrap();
    let at = Address::new(Thing::Item(node), field.as_str());
    let to = Value::Ref(Some(Thing::Media(media)));
    a.store.edit("show", a.place(), |e| e.change_value(&at, Frame(0), &to, false)).unwrap();
    a.session.media.pick([Thing::Media(media)]);
    run(&mut a, "media.delete");
    assert!(said(&a).contains(&"message.part_is_empty"), "{:?}", said(&a));
}

// ---------- grey when it would do nothing ----------

#[test]
fn locked_guides_are_not_deleted() {
    let mut a = app(&["comp.new", "rguide.add_vertical", "rguide.lock"]);
    assert_eq!(grey(&a, "rguide.clear"), Some("guides_locked"));
    run(&mut a, "rguide.lock");
    assert_eq!(grey(&a, "rguide.clear"), None);
}

#[test]
fn a_picture_effect_does_not_go_on_what_has_no_picture() {
    let mut a = app(&["layer.new_empty"]);
    assert_eq!(grey(&a, "effect.gaussian_blur"), Some("no_picture"));
    run(&mut a, "layer.new_solid");
    run(&mut a, "layer.select_all");
    run(&mut a, "effect.gaussian_blur");
    let count = |layer| a.store.project().items(Thing::Layer(layer)).unwrap().of(Family::Effect).len();
    assert_eq!(layers(&a).into_iter().map(count).collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn a_new_mask_for_an_effect_starts_empty() {
    let a = app(&["layer.new_solid", "mask.new"]);
    let holder = a.holder().unwrap();
    assert!(matches!(holder, Thing::Mask(_)) && a.shape_items(holder).is_empty());
}

#[test]
fn a_wire_back_to_where_it_came_from_would_make_a_loop() {
    let mut a = app(&["layer.new_solid", "nodes.new_graph", "nodes.add_gaussian_blur", "nodes.add_sharpen"]);
    let graph = a.shown_graph().unwrap().graph;
    let node = |a: &App, kind: &str| {
        let nodes = a.open_graph().unwrap().items.of(Family::Node);
        nodes.iter().find(|n| n.kind.as_str() == kind).unwrap().id
    };
    let (blur, sharpen) = (node(&a, "gaussian_blur"), node(&a, "sharpen"));
    let wiring = a.store.project().wiring(graph).unwrap();
    let out = |n| Socket::new(n, wiring.ports_out(n)[0].key.as_str());
    let into = |n| Socket::new(n, wiring.ports_in(n)[0].key.as_str());
    let first = wiring.graph.links.iter().find(|l| l.to.node == sharpen && l.from.node == blur).is_some();
    let (early, late) = if first { (blur, sharpen) } else { (sharpen, blur) };
    assert!(app_commands::nodes::makes_loop(&wiring, &out(late), &into(early)));
    assert!(!app_commands::nodes::makes_loop(&wiring, &out(early), &into(late)));
    // X on the way in or out says why nothing happens.
    let ends = [node(&a, kind::IN), node(&a, kind::OUT)];
    a.pick_nodes(ends);
    assert!(grey(&a, "nodes.delete").is_some());
}

#[test]
fn a_count_has_no_hidden_decimals_and_small_files_are_told_in_kb() {
    let mut a = app(&["layer.new_solid", "mask.new"]);
    let mask = a.holder().unwrap();
    let shape = a.store.edit("t", a.place(), |e| e.add_item(mask, Family::Shape, "outline")).unwrap();
    let at = Address::new(Thing::Item(shape), "points");
    a.set_value(&at, |_| Value::Number(7.4)).unwrap();
    assert_eq!(a.value_now(&at), Some(Value::Number(7.0)));
    assert_eq!([400, 12_400, 2_600_000].map(app_commands::media::bytes), ["1 KB", "12 KB", "3 MB"]);
}

#[test]
fn the_number_beside_a_cut_is_how_far_the_clip_went() {
    let mut a = app(&["layer.new_solid"]);
    let clips = layers(&a);
    a.store
        .edit("set", a.place(), |e| {
            e.layer(clips[0]).map(|l| l.span = app_project::Span { start: Frame(10), end: Frame(20) })
        })
        .unwrap();
    // It can not be made shorter than one frame, however far he pulls.
    for (cut, pulled, wanted) in [
        (Cut::Trim(End::Start), 4, 4),
        (Cut::Trim(End::Start), 50, 9),
        (Cut::Trim(End::Finish), -50, -9),
        (Cut::Ripple(End::Start), 3, 3),
        (Cut::Ripple(End::Finish), -4, -4),
    ] {
        let plan = plan(a.store.project(), a.comp().unwrap(), &clips, (cut, Frame(pulled)), &|_| false);
        assert_eq!(plan[0].far(cut), Frame(wanted), "{cut:?} by {pulled}");
    }
}

#[test]
fn a_line_as_thin_as_a_pixel_can_be_clicked() {
    let mut a = app(&["layer.new_solid"]);
    let line = layers(&a)[0];
    set(&mut a, line, "solid_size", Value::Pair([1.0, 300.0]));
    set(&mut a, line, "anchor", Value::Pair([0.5, 150.0]));
    let [x, y] = seen(&a, line);
    let hit = |a: &App, by: f64| a.layer_at([x + by, y], 4.0);
    assert_eq!([hit(&a, 0.0), hit(&a, 3.0), hit(&a, 20.0)], [Some(line), Some(line), None]);
}

#[test]
fn indent_is_grey_where_the_text_stands_around_a_point() {
    let mut a = app(&["text.new"]);
    let text = layers(&a)[0];
    let indent = app_project::schema::layer_params(&app_project::LayerKind::Text).find(|p| p.key == "indent").unwrap();
    let is_grey = |a: &App| !a.store.project().counts(Thing::Layer(text), indent);
    set(&mut a, text, "align", Value::choice("center"));
    set(&mut a, text, "box", Value::choice("point"));
    assert!(is_grey(&a));
    set(&mut a, text, "align", Value::choice("left"));
    assert!(!is_grey(&a));
}

#[test]
fn no_two_values_of_an_effect_look_alike_when_the_name_is_cut() {
    for item in app_project::schema::items(Family::Effect) {
        let mut names = std::collections::BTreeSet::new();
        for param in item.params {
            let words = app_labels::value(param);
            assert!(names.insert(words.clone()), "{}: {words} twice", item.key);
        }
    }
}

#[test]
fn every_command_has_a_name() {
    let missing: Vec<_> = Registry::default()
        .iter()
        .map(app_commands::Command::label_key)
        .filter(|k| app_labels::get(k).is_none())
        .collect();
    assert!(missing.is_empty(), "add to labels.txt: {missing:?}");
}
