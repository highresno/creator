//! Drawing with the tools of the viewer, as the panel does it: press, move, let go.

#![cfg(test)]

use app_commands::{App, Guide, HeldKeys, Pointer, Pressed, Registry, ToolShape, ViewTool};
use app_project::{Address, Axis, Family, LayerKind, Name, Thing, Value};
use app_time::Frame;

const NONE: HeldKeys = HeldKeys { shift: false, ctrl: false, alt: false };
const SHIFT: HeldKeys = HeldKeys { shift: true, ..NONE };
const CTRL: HeldKeys = HeldKeys { ctrl: true, ..NONE };
const ALT: HeldKeys = HeldKeys { alt: true, ..NONE };

fn pointer([x, y]: [f64; 2], held: HeldKeys) -> Pointer {
    Pointer { at: [x, y], pixel: 1.0, pressure: 1.0, held }
}

fn app(commands: &[&str], tool: ViewTool) -> App {
    let mut app = App::default();
    for id in commands {
        Registry::default().run(id, &mut app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
    }
    app.session.view_tool = tool;
    app
}

fn press(app: &mut App, at: [f64; 2], held: HeldKeys) -> Pressed {
    app.tool_press(pointer(at, held), None).unwrap()
}

fn drag(app: &mut App, from: [f64; 2], to: [f64; 2], held: HeldKeys) {
    if let Pressed::Drag(mut drag) = press(app, from, held) {
        drag.moved(app, pointer([(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0 + 30.0], held)).unwrap();
        drag.moved(app, pointer(to, held)).unwrap();
        drag.end(app).unwrap();
    }
    assert!(!app.store.is_dragging());
}

fn click(app: &mut App, at: [f64; 2]) {
    if let Pressed::Drag(drag) = press(app, at, NONE) {
        drag.end(app).unwrap();
    }
    assert!(!app.store.is_dragging());
}

fn shapes(app: &App) -> Vec<ToolShape> {
    app.holder().map(|h| app.tool_shapes(h)).unwrap_or_default()
}

/// Where the points of the first shape are in the comp, in whole pixels.
fn points(app: &App) -> Vec<[i64; 2]> {
    shapes(app)[0].points().map(|(_, at)| at.map(|n| n.round() as i64)).collect()
}

fn steps(app: &mut App) -> usize {
    let mut count = 0;
    while app.store.undo().is_some() {
        count += 1;
    }
    (0..count).for_each(|_| _ = app.store.redo());
    count
}

#[test]
fn what_is_picked_decides_where_a_shape_lands() {
    let mut a = app(&["comp.new"], ViewTool::Rectangle);
    drag(&mut a, [100.0, 100.0], [300.0, 200.0], NONE);
    assert_eq!(steps(&mut a), 2, "the comp, and the layer with its shape");
    let layer = a.session.active.unwrap();
    assert_eq!(a.holder(), Some(Thing::Layer(layer)));
    assert_eq!(points(&a), [[100, 100], [300, 100], [300, 200], [100, 200]]);
    assert_eq!(a.eval().pair(Thing::Layer(layer), "anchor", a.now().unwrap()), [200.0, 150.0]);
    // The layer is picked now, so the next one goes into it.
    a.session.view_tool = ViewTool::Star;
    drag(&mut a, [500.0, 500.0], [700.0, 700.0], NONE);
    assert_eq!((a.comp().unwrap().layers().count(), shapes(&a).len()), (1, 2));
}

#[test]
fn shift_makes_it_square_alt_starts_in_the_middle_and_ctrl_snaps() {
    let mut a = app(&["comp.new"], ViewTool::Rectangle);
    drag(&mut a, [100.0, 100.0], [300.0, 150.0], SHIFT);
    assert_eq!(points(&a)[2], [300, 300]);
    let mut a = app(&["comp.new"], ViewTool::Rectangle);
    drag(&mut a, [500.0, 500.0], [600.0, 540.0], ALT);
    assert_eq!((points(&a)[0], points(&a)[2]), ([400, 460], [600, 540]));
    let mut a = app(&["comp.new"], ViewTool::Rectangle);
    drag(&mut a, [5.0, 3.0], [1917.0, 1084.0], CTRL);
    assert_eq!((points(&a)[0], points(&a)[2]), ([0, 0], [1920, 1080]));
}

#[test]
fn ctrl_catches_on_the_lines_he_sees_over_the_comp() {
    let to = |guides: &[&str], clean: bool| {
        let mut a = app(&[&["comp.new"], guides].concat(), ViewTool::Rectangle);
        a.session.view.clean = clean;
        drag(&mut a, [600.0, 600.0], [1283.0, 722.0], CTRL);
        points(&a)[2]
    };
    assert_eq!(to(&[], false), [1283, 722]);
    assert_eq!(to(&["guide.thirds"], false), [1280, 720]);
    assert_eq!(to(&["guide.thirds"], true), [1283, 722], "they are not seen");
    let lines = |guide: Guide, axis: Axis| {
        let mut a = app(&["comp.new"], ViewTool::Rectangle);
        a.session.view.guides.insert(guide);
        a.seen_lines(axis, None)[3..].iter().map(|n| n.round() as i64).collect::<Vec<_>>()
    };
    assert_eq!(lines(Guide::Safe, Axis::X), [134, 3706, 192, 3648]);
    assert_eq!(lines(Guide::Frame(app_commands::Shape::Square), Axis::X), [840, 3000]);
    assert!(lines(Guide::Diagonals, Axis::X).is_empty());
}

#[test]
fn a_new_shape_looks_like_the_last_one() {
    let mut a = app(&["comp.new"], ViewTool::Rectangle);
    drag(&mut a, [100.0, 100.0], [300.0, 200.0], NONE);
    let color = |a: &App| {
        let shape = a.picked_shapes(a.holder().unwrap())[0];
        a.eval().value(&Address::new(Thing::Item(shape), "fill_color"), a.now().unwrap()).unwrap()
    };
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    let at = Address::new(Thing::Item(a.picked_shapes(a.holder().unwrap())[0]), "fill_color");
    a.set_value(&at, |_| red.clone()).unwrap();
    a.pick([]);
    drag(&mut a, [500.0, 500.0], [700.0, 700.0], NONE);
    assert_eq!(a.comp().unwrap().layers().count(), 2);
    assert_eq!(color(&a), red);
}

#[test]
fn the_pen_makes_corners_and_curves_and_closes_on_the_first_point() {
    let mut a = app(&["comp.new"], ViewTool::Pen);
    click(&mut a, [100.0, 100.0]);
    drag(&mut a, [300.0, 100.0], [340.0, 100.0], NONE);
    click(&mut a, [300.0, 300.0]);
    assert_eq!(points(&a), [[100, 100], [300, 100], [300, 300]]);
    assert!(a.growing().is_some());
    let path = |a: &App| a.growing().or(shapes(a).pop()).unwrap().values.path.contours[0].clone();
    let ends = [path(&a).points[1].before, path(&a).points[1].after];
    assert_eq!(ends.map(|[x, y]| [x.round(), y.round()]), [[-40.0, 0.0], [40.0, 0.0]]);
    click(&mut a, [102.0, 98.0]);
    assert!(a.growing().is_none() && path(&a).closed);
    assert_eq!(steps(&mut a), 5, "every press is one step");
    assert_eq!(points(&a), [[100, 100], [300, 100], [300, 300]], "centring moves nothing on screen");
    a.store.undo().unwrap();
    assert!(!path(&a).closed);
}

#[test]
fn the_pen_goes_on_from_an_end_and_puts_points_on_a_side() {
    let mut a = app(&["comp.new"], ViewTool::Pen);
    [[100.0, 100.0], [300.0, 100.0]].into_iter().for_each(|p| click(&mut a, p));
    assert!(a.end_pen().unwrap());
    click(&mut a, [100.0, 100.0]);
    click(&mut a, [100.0, 300.0]);
    assert_eq!(points(&a), [[300, 100], [100, 100], [100, 300]]);
    a.end_pen().unwrap();
    click(&mut a, [200.0, 101.0]);
    assert_eq!(points(&a), [[300, 100], [200, 100], [100, 100], [100, 300]]);
}

#[test]
fn one_point_is_no_line() {
    let mut a = app(&["comp.new"], ViewTool::Pen);
    click(&mut a, [100.0, 100.0]);
    a.end_pen().unwrap();
    assert!(shapes(&a).is_empty());
}

#[test]
fn a_cancelled_press_leaves_nothing() {
    for tool in [ViewTool::Pen, ViewTool::Star] {
        let mut a = app(&["comp.new"], tool);
        let (project, session) = (a.store.project().clone(), a.session.clone());
        let Pressed::Drag(mut drag) = press(&mut a, [100.0, 100.0], NONE) else { panic!("no drag") };
        drag.moved(&mut a, pointer([200.0, 200.0], NONE)).unwrap();
        drag.cancel(&mut a);
        assert!(a.store.project().same_content(&project) && a.session == session, "{tool:?}");
    }
}

fn square() -> App {
    let mut a = app(&["comp.new"], ViewTool::Rectangle);
    drag(&mut a, [100.0, 100.0], [300.0, 300.0], NONE);
    a.session.view_tool = ViewTool::Direct;
    a
}

#[test]
fn points_move_alone_together_and_along_one_side() {
    let mut a = square();
    drag(&mut a, [300.0, 300.0], [350.0, 360.0], NONE);
    assert_eq!(points(&a), [[100, 100], [300, 100], [350, 360], [100, 300]]);
    drag(&mut a, [90.0, 90.0], [310.0, 110.0], NONE); // a box around the two at the top
    assert_eq!(a.picked_points(&shapes(&a)[0]).len(), 2);
    drag(&mut a, [100.0, 100.0], [108.0, 60.0], SHIFT);
    assert_eq!(points(&a), [[100, 60], [300, 60], [350, 360], [100, 300]]);
    a.store.undo();
    assert_eq!(points(&a)[0], [100, 100]);
}

#[test]
fn a_side_moves_with_its_ends_and_a_click_beside_lets_go() {
    let mut a = square();
    drag(&mut a, [200.0, 300.0], [200.0, 340.0], NONE);
    assert_eq!(points(&a), [[100, 100], [300, 100], [300, 340], [100, 340]]);
    click(&mut a, [100.0, 100.0]);
    assert_eq!(a.session.points.len(), 1);
    click(&mut a, [900.0, 900.0]);
    assert!(a.session.points.is_empty() && a.session.active.is_some());
    click(&mut a, [900.0, 900.0]);
    assert_eq!(a.session.active, None);
}

#[test]
fn a_corner_becomes_smooth_and_its_handles_follow_each_other() {
    let mut a = square();
    a.direct_twice(&pointer([300.0, 100.0], NONE)).unwrap();
    let corner = |a: &App| shapes(a)[0].values.path.contours[0].points[1];
    assert!(app_path::is_smooth(&corner(&a)));
    click(&mut a, [300.0, 100.0]);
    let (at, after) = (shapes(&a)[0].points().nth(1).unwrap().1, corner(&a).after);
    let handle = [at[0] + after[0], at[1] + after[1]];
    drag(&mut a, handle, [400.0, 100.0], NONE);
    let [x, y] = corner(&a).before;
    assert!(x < -10.0 && y.abs() < 1e-6, "{x} {y}");
    drag(&mut a, [400.0, 100.0], [300.0, 0.0], ALT);
    assert_eq!((corner(&a).before, corner(&a).after[1].round()), ([x, y], -100.0), "Alt: only this one");
}

#[test]
fn selection_moves_whole_shapes() {
    let mut a = square();
    a.session.view_tool = ViewTool::Select;
    drag(&mut a, [200.0, 200.0], [210.0, 230.0], NONE);
    assert_eq!(points(&a)[0], [110, 130]);
    assert_eq!(steps(&mut a), 3);
}

#[test]
fn an_animated_path_gets_a_key_and_new_points_in_all_of_them() {
    let mut a = square();
    drag(&mut a, [300.0, 300.0], [320.0, 320.0], NONE);
    let shape = shapes(&a)[0].id();
    let path = Address::new(Thing::Item(shape), "path");
    a.toggle_key(&path).unwrap();
    a.go_to(Frame(10));
    a.session.auto_key = true;
    drag(&mut a, [320.0, 320.0], [400.0, 400.0], NONE);
    a.direct_twice(&pointer([200.0, 100.0], NONE)).unwrap();
    let prop = a.store.project().prop(&path).unwrap();
    let count = |k: &app_project::Key| match &k.value {
        Value::Path(p) => p.contours[0].points.len(),
        _ => 0,
    };
    let counts: Vec<_> = prop.keys.iter().map(count).collect();
    assert_eq!(counts, [5, 5]);
    a.go_to(Frame(0));
    assert_eq!(points(&a)[3], [320, 320]);
}

#[test]
fn drawing_on_an_ordinary_layer_makes_a_mask_that_follows_it() {
    let mut a = app(&["layer.new_solid"], ViewTool::Ellipse);
    let layer = a.session.active.unwrap();
    let at = Address::layer(layer, "scale");
    a.set_value(&at, |_| Value::Pair([50.0, 50.0])).unwrap();
    drag(&mut a, [1000.0, 1000.0], [1200.0, 1100.0], NONE);
    let mask = a.active_mask().unwrap();
    assert_eq!(a.store.project().mask(mask).unwrap().follows, Some(layer));
    let points = points(&a);
    assert!(points.contains(&[1200, 1050]), "where it was drawn, whatever the layer's scale: {points:?}");
    // Now the mask is open: the next shape goes into it, and no second effect comes.
    drag(&mut a, [1300.0, 1000.0], [1400.0, 1100.0], NONE);
    assert_eq!((a.active_mask(), shapes(&a).len()), (Some(mask), 2));
    let layer = a.store.project().layer(layer).unwrap();
    assert_eq!((layer.items.of(Family::Effect).len(), layer.kind.clone()), (1, LayerKind::Solid));
}

#[test]
fn a_copied_shape_lies_over_its_original_with_a_free_name_and_is_picked() {
    let (registry, mut app) = (Registry::default(), app(&["comp.new"], ViewTool::Rectangle));
    drag(&mut app, [100.0, 100.0], [200.0, 200.0], NONE);
    drag(&mut app, [300.0, 100.0], [400.0, 200.0], NONE);
    let holder = app.holder().unwrap();
    let ids = |app: &App| app.shape_items(holder).iter().map(|i| i.id).collect::<Vec<_>>();
    let [first, second] = ids(&app)[..] else { panic!() };
    app.pick_shapes([first]);
    registry.run("shape.duplicate", &mut app).unwrap();
    let copy = ids(&app)[1];
    assert_eq!(ids(&app), [first, copy, second]);
    assert_eq!(app.picked_shapes(holder), [copy]);
    let name = Name::Numbered { kind: "rectangle".into(), number: 3 };
    assert_eq!(app.store.project().item(copy).unwrap().name, Some(name));
    registry.run("shape.move_down", &mut app).unwrap();
    assert_eq!(ids(&app), [first, second, copy]);
    registry.run("shape.delete", &mut app).unwrap();
    assert_eq!(app.picked_shapes(holder), [second], "the nearest one left");
}

#[test]
fn a_camera_has_no_picture_to_mask_so_a_shape_gets_a_layer_of_its_own() {
    let mut app = App::default();
    let registry = Registry::default();
    ["layer.new_solid", "layer.new_camera"].iter().for_each(|id| registry.run(id, &mut app).unwrap());
    assert_eq!(app.draw_target(), app_commands::Target::NewLayer);
}

#[test]
fn one_click_with_the_pen_that_comes_to_nothing_leaves_nothing() {
    let mut a = app(&["comp.new"], ViewTool::Pen);
    let before = a.store.steps();
    click(&mut a, [100.0, 100.0]);
    a.end_pen().unwrap();
    assert_eq!(a.comp().unwrap().layers().count(), 0);
    assert!(a.store.steps() == before && a.store.redo().is_none());
}

#[test]
fn the_pen_takes_a_point_that_is_there() {
    let mut a = app(&["comp.new"], ViewTool::Pen);
    for at in [[100.0, 100.0], [300.0, 100.0], [300.0, 300.0], [100.0, 100.0]] {
        click(&mut a, at);
    }
    assert!(a.growing().is_none());
    click(&mut a, [301.0, 101.0]);
    assert_eq!(points(&a), [[100, 100], [300, 100], [300, 300]]);
    assert_eq!(a.session.points.values().flatten().map(|at| at.point).collect::<Vec<_>>(), [1]);
}
