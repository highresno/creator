//! The brush and the eraser, as the panel uses them: press, move, let go.

#![cfg(test)]

use app_commands::{App, BrushPart, HeldKeys, Pointer, Pressed, Registry, ViewTool};
use app_project::content::Drawing;
use app_project::{Address, LayerId, LayerKind, Prop, Thing, Value};
use app_time::Frame;
use std::sync::Arc;

const NONE: HeldKeys = HeldKeys { shift: false, ctrl: false, alt: false };
const SHIFT: HeldKeys = HeldKeys { shift: true, ..NONE };

fn app(commands: &[&str], tool: ViewTool) -> App {
    let mut app = App::default();
    commands.iter().for_each(|id| run(&mut app, id));
    app.session.view_tool = tool;
    app.set_brush(BrushPart::Smoothing, 0.0);
    app
}

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn pointer(at: [f64; 2], held: HeldKeys) -> Pointer {
    Pointer { at, pixel: 1.0, pressure: 1.0, held }
}

/// Gives why it can not be painted here.
fn stroke(app: &mut App, places: &[[f64; 2]], held: HeldKeys) -> Option<&'static str> {
    let trail: Vec<_> = places.iter().map(|at| pointer(*at, held)).collect();
    match app.tool_press(trail[0], None).unwrap() {
        Pressed::Drag(mut drag) => {
            drag.moved_along(app, &trail[1..]).unwrap();
            drag.end(app).unwrap();
            None
        }
        Pressed::Refused(why) => Some(why.0),
        Pressed::Done | Pressed::Nothing => panic!("not a stroke"),
    }
}

const LINE: &[[f64; 2]] = &[[100.0, 100.0], [150.0, 120.0], [200.0, 100.0]];

fn drawing(app: &App, owner: Thing) -> &Prop {
    app.store.project().prop(&Address::new(owner, "drawing")).unwrap()
}

fn shown(app: &App, owner: Thing) -> Arc<Drawing> {
    app_paint::drawing_at(drawing(app, owner), app.session.frame).unwrap()
}

fn active(app: &App) -> LayerId {
    app.session.active.unwrap()
}

#[test]
fn the_first_stroke_makes_a_layer_above_the_picked_one_that_follows_it() {
    let mut a = app(&["layer.new_solid"], ViewTool::Brush);
    let below = active(&a);
    let at = Address::layer(below, "position");
    a.store.edit("t", a.place(), |e| e.change_value(&at, Frame(0), &Value::Pair([500.0, 400.0]), false)).unwrap();
    a.store
        .edit("t", a.place(), |e| {
            e.change_value(&Address::layer(below, "scale"), Frame(0), &Value::Pair([50.0; 2]), false)
        })
        .unwrap();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    let layer = a.store.project().layer(active(&a)).unwrap().clone();
    assert_eq!((&layer.kind, layer.parent), (&LayerKind::Paint, Some(below)));
    let order: Vec<_> = a.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    assert_eq!(order, [below, layer.id]);
    // It is painted where the pointer was, as thick as the brush is on the screen.
    let painted = Arc::clone(&shown(&a, Thing::Layer(layer.id)).strokes[0]);
    let matrix = a.eval().layer_matrix(layer.id, a.now().unwrap());
    let first = matrix.point([painted.points[0][0], painted.points[0][1]]);
    assert!((first[0] - 100.0).abs() < 1e-6 && (first[1] - 100.0).abs() < 1e-6, "{first:?}");
    assert!((matrix.moves([0.0; 2], [painted.size, 0.0])[0] - 24.0).abs() < 1e-6);
    a.store.undo().unwrap();
    assert!(a.store.project().layer(layer.id).is_none(), "one step");
}

#[test]
fn the_next_stroke_goes_on_the_same_layer_and_shift_goes_on_from_the_last() {
    let mut a = app(&["comp.new"], ViewTool::Brush);
    stroke(&mut a, LINE, NONE);
    let layer = Thing::Layer(active(&a));
    stroke(&mut a, &[[300.0, 300.0]], SHIFT);
    let all = shown(&a, layer);
    assert_eq!(all.strokes.len(), 2);
    let line: Vec<_> = all.strokes[1].points.iter().map(|p| [p[0], p[1]]).collect();
    assert_eq!(line, [[200.0, 100.0], [300.0, 300.0]]);
    // Dragged with Shift: a line of its own.
    stroke(&mut a, &[[10.0, 10.0], [60.0, 90.0], [50.0, 10.0]], SHIFT);
    assert_eq!(shown(&a, layer).strokes[2].points.len(), 2);
}

#[test]
fn auto_key_starts_a_new_drawing_and_the_eraser_a_copy() {
    let mut a = app(&["comp.new"], ViewTool::Brush);
    stroke(&mut a, LINE, NONE);
    let layer = Thing::Layer(active(&a));
    a.session.auto_key = true;
    a.go_to(Frame(10));
    stroke(&mut a, LINE, NONE);
    assert_eq!((drawing(&a, layer).keys.len(), shown(&a, layer).strokes.len()), (2, 1));
    a.go_to(Frame(20));
    a.session.view_tool = ViewTool::Eraser;
    stroke(&mut a, LINE, NONE);
    let now = shown(&a, layer);
    assert_eq!((drawing(&a, layer).keys.len(), now.strokes.len()), (3, 2));
    assert!(now.strokes[1].erase && now.strokes[1].size > now.strokes[0].size, "the eraser has a size of its own");
}

#[test]
fn a_mask_that_is_open_is_painted_in_white_and_the_eraser_takes_away() {
    let mut a = app(&["layer.new_solid", "mask.brush"], ViewTool::Brush);
    a.session.auto_key = true;
    a.go_to(Frame(10));
    a.shelf.brushes.color = [1.0, 0.0, 0.0, 1.0];
    let mask = Thing::Mask(a.active_mask().unwrap());
    a.session.view_tool = ViewTool::Eraser;
    assert_eq!(stroke(&mut a, LINE, NONE), Some("nothing_to_erase"));
    a.session.view_tool = ViewTool::Brush;
    stroke(&mut a, LINE, NONE);
    stroke(&mut a, LINE, NONE);
    let [strokes] = a.shape_items(mask) else { panic!("one part takes them all") };
    let owner = Thing::Item(strokes.id);
    assert!(drawing(&a, owner).keys.is_empty(), "a mask has one drawing");
    assert_eq!(a.eval().pair(owner, "position", a.now().unwrap()), [100.0, 100.0]);
    a.session.view_tool = ViewTool::Eraser;
    stroke(&mut a, LINE, NONE);
    let all = shown(&a, owner);
    assert_eq!(all.strokes.iter().map(|s| s.erase).collect::<Vec<_>>(), [false, false, true]);
    assert_eq!(all.strokes[0].color, [1.0; 4]);
    assert_eq!(all.strokes[0].points[0], [0.0, 0.0, 1.0]);
    // In a part that takes away from the mask, the eraser takes away from what it takes.
    let at = Address::new(owner, "combine");
    a.store.edit("t", a.place(), |e| e.change_value(&at, Frame(0), &Value::choice("subtract"), false)).unwrap();
    stroke(&mut a, LINE, NONE);
    assert!(!shown(&a, owner).strokes[3].erase);
}

#[test]
fn the_eraser_needs_something_to_erase() {
    let mut a = app(&["layer.new_solid"], ViewTool::Eraser);
    assert_eq!(stroke(&mut a, LINE, NONE), Some("no_paint_layer"));
    a.session.view_tool = ViewTool::Brush;
    stroke(&mut a, LINE, NONE);
    let track = a.store.project().layer(active(&a)).unwrap().track;
    a.store
        .edit("t", a.place(), |e| {
            e.track(track)?.locked = true;
            Ok(())
        })
        .unwrap();
    assert_eq!(stroke(&mut a, LINE, NONE), Some("locked"));
}

#[test]
fn a_cancelled_stroke_leaves_nothing() {
    let mut a = app(&["layer.new_solid"], ViewTool::Brush);
    let (before, session) = (Arc::clone(a.store.project()), a.session.clone());
    let Pressed::Drag(mut drag) = a.tool_press(pointer(LINE[0], NONE), None).unwrap() else { panic!() };
    drag.moved_along(&mut a, &[pointer(LINE[1], NONE)]).unwrap();
    assert!(a.session.at_work.is_some());
    drag.cancel(&mut a);
    assert!(a.store.project().same_content(&before));
    assert_eq!(a.session, session);
}

#[test]
fn over_a_layer_in_space_the_paint_lies_in_its_plane() {
    let mut a = app(&["layer.new_solid", "layer.three_d"], ViewTool::Brush);
    let below = active(&a);
    let turned = Address::layer(below, "rotation_y");
    a.store.edit("t", a.place(), |e| e.change_value(&turned, Frame(0), &Value::Number(40.0), false)).unwrap();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    let layer = a.store.project().layer(active(&a)).unwrap().clone();
    assert!(layer.is_in_space() && layer.parent == Some(below));
    let painted = Arc::clone(&shown(&a, Thing::Layer(layer.id)).strokes[0]);
    // On the same place of the plane as the pointer saw, through the perspective.
    for (point, seen) in [(painted.points[0], LINE[0]), (*painted.points.last().unwrap(), LINE[2])] {
        let matrix = a.eval().layer_matrix(below, a.now().unwrap());
        let at = matrix.point([point[0], point[1]]);
        assert!((at[0] - seen[0]).abs() < 1e-3 && (at[1] - seen[1]).abs() < 1e-3, "{at:?} {seen:?}");
    }
}

#[test]
fn a_mask_is_painted_frame_by_frame_once_it_has_two_drawings() {
    let mut a = app(&["layer.new_solid", "mask.brush"], ViewTool::Brush);
    stroke(&mut a, LINE, NONE);
    let mask = Thing::Mask(a.active_mask().unwrap());
    let owner = Thing::Item(a.shape_items(mask)[0].id);
    a.go_to(Frame(10));
    run(&mut a, "paint.new_drawing");
    assert!(shown(&a, owner).strokes.is_empty());
    a.session.auto_key = true;
    a.go_to(Frame(20));
    stroke(&mut a, LINE, NONE);
    let frames: Vec<_> = drawing(&a, owner).keys.iter().map(|k| k.frame.0).collect();
    assert_eq!(frames, [0, 10, 20]);
    a.session.keys = drawing(&a, owner).keys.iter().map(|k| k.id).collect();
    let why = Registry::default().why_not("ease.copy", &a).map(|r| r.0);
    assert_eq!(why, Some("nothing_to_ease"), "one drawing jumps to the next");
    run(&mut a, "paint.onion");
    assert_eq!(a.onion(), Some(owner));
    a.go_to(Frame(30));
    run(&mut a, "paint.duplicate_drawing");
    assert_eq!(shown(&a, owner).strokes.len(), 1);
}

#[test]
fn a_first_stroke_is_there_as_long_as_the_picked_clips_and_never_where_it_is_not_seen() {
    let painted = |at: i64| {
        let mut a = app(&["layer.new_solid", "layer.new_solid"], ViewTool::Brush);
        let all: Vec<_> = a.comp().unwrap().layers().map(|l| l.id).collect();
        a.store
            .edit("t", a.place(), |e| {
                for (layer, (start, end)) in all.iter().zip([(20, 60), (100, 150)]) {
                    e.layer(*layer)?.span = app_project::Span { start: Frame(start), end: Frame(end) };
                }
                Ok(())
            })
            .unwrap();
        a.pick(all);
        a.go_to(Frame(at));
        assert_eq!(stroke(&mut a, LINE, NONE), None);
        let layer = a.store.project().layer(active(&a)).unwrap().clone();
        assert_eq!(shown(&a, Thing::Layer(layer.id)).strokes.len(), 1);
        (layer.kind == LayerKind::Paint).then_some((layer.span.start.0, layer.span.end.0))
    };
    assert_eq!(painted(110), Some((20, 150)), "over the active one");
    assert_eq!(painted(80), Some((20, 150)), "in the hole between them");
    assert_eq!(painted(200), Some((0, 250)));
}

#[test]
fn a_picked_drawing_is_the_one_that_is_copied() {
    let mut a = app(&["comp.new"], ViewTool::Brush);
    (0..2).for_each(|_| assert_eq!(stroke(&mut a, LINE, NONE), None));
    a.go_to(Frame(10));
    run(&mut a, "paint.new_drawing");
    a.go_to(Frame(20));
    let own = Thing::Layer(active(&a));
    let strokes = |app: &App| (shown(app, own).strokes.len(), drawing(app, own).keys.len());
    assert_eq!(strokes(&a), (0, 2));
    let first = drawing(&a, own).keys[0].id;
    a.session.keys.insert(first);
    run(&mut a, "paint.duplicate_drawing");
    assert_eq!(strokes(&a), (2, 3));
}
