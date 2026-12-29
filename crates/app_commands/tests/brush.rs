//! The brush and the eraser, as the panel uses them: press, move, let go.

#![cfg(test)]

use app_commands::{App, BrushPart, HeldKeys, Pointer, Pressed, Registry, ViewTool};
use app_geom::Mat3;
use app_project::content::Drawing;
use app_project::{Address, Family, ItemId, LayerId, LayerKind, Name, Prop, Thing, Value};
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

/// What was painted in last is picked.
fn painted(app: &App) -> Thing {
    let is_strokes = |id: &&ItemId| app.store.project().item(**id).is_some_and(|i| i.kind.as_str() == "strokes");
    Thing::Item(*app.session.parts.iter().find(is_strokes).expect("no strokes are picked"))
}

fn paint_effects(app: &App, layer: LayerId) -> Vec<ItemId> {
    let effects = app.store.project().layer(layer).unwrap().items.of(Family::Effect);
    effects.iter().filter(|e| e.kind.as_str() == "paint").map(|e| e.id).collect()
}

fn place(app: &App, strokes: Thing) -> Mat3 {
    let now = app.now().unwrap();
    let Some(Thing::Mask(holder)) = app.store.project().holder(if let Thing::Item(i) = strokes { i } else { panic!() })
    else {
        panic!("not in a painting")
    };
    let follows = app.store.project().mask(holder).unwrap().follows.unwrap();
    app.eval().layer_matrix(follows, now).after(&Mat3::moved(app.eval().pair(strokes, "position", now)))
}

#[test]
fn the_first_stroke_gives_the_picked_layer_a_painting_that_follows_it() {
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
    assert_eq!((active(&a), a.comp().unwrap().layers().count()), (below, 1), "on the layer itself");
    let [effect] = paint_effects(&a, below)[..] else { panic!("one effect") };
    let painting = a.painting_of(effect).unwrap();
    assert_eq!(a.store.project().mask(painting).unwrap().follows, Some(below));
    assert!(a.session.parts.contains(&effect));
    // It is painted where the pointer was, as thick as the brush is on the screen.
    let first = Arc::clone(&shown(&a, painted(&a)).strokes[0]);
    let matrix = place(&a, painted(&a));
    let at = matrix.point([first.points[0][0], first.points[0][1]]);
    assert!((at[0] - 100.0).abs() < 1e-6 && (at[1] - 100.0).abs() < 1e-6, "{at:?}");
    assert!((matrix.moves([0.0; 2], [first.size, 0.0])[0] - 24.0).abs() < 1e-6);
    a.store.undo().unwrap();
    assert!(paint_effects(&a, below).is_empty(), "one step");
}

#[test]
fn the_brush_paints_in_the_picked_effect_else_in_the_topmost_that_is_on() {
    let mut a = app(&["layer.new_solid", "paint.new", "paint.new"], ViewTool::Brush);
    let layer = active(&a);
    let [low, high] = paint_effects(&a, layer)[..] else { panic!("two effects") };
    let count = |a: &App, effect| a.shape_items(Thing::Mask(a.painting_of(effect).unwrap())).len();
    a.session.parts.clear();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    assert_eq!([low, high].map(|e| count(&a, e)), [0, 1]);
    a.session.parts = [low].into();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    assert_eq!([low, high].map(|e| count(&a, e)), [1, 1]);
    // Muted: it can not be painted in, and nothing goes there by itself.
    a.session.parts = [high].into();
    run(&mut a, "part.mute");
    assert_eq!(stroke(&mut a, LINE, NONE), Some("effect_off"));
    a.session.parts.clear();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    assert_eq!(shown(&a, painted(&a)).strokes.len(), 2, "in the one that is seen");
    assert_eq!(paint_effects(&a, layer).len(), 2);
}

#[test]
fn an_empty_paint_effect_gets_its_painting_from_the_first_stroke() {
    let mut a = app(&["layer.new_solid", "effect.paint"], ViewTool::Brush);
    let [effect] = paint_effects(&a, active(&a))[..] else { panic!("one effect") };
    assert!(a.painting_of(effect).is_none());
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    assert!(a.painting_of(effect).is_some() && paint_effects(&a, active(&a)) == [effect]);
}

#[test]
fn with_nothing_picked_he_paints_on_a_new_layer() {
    let mut a = app(&["layer.new_solid", "edit.deselect"], ViewTool::Brush);
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    let layer = active(&a);
    assert_eq!(a.store.project().layer(layer).unwrap().kind, LayerKind::Paint);
    assert_eq!(paint_effects(&a, layer).len(), 1);
    assert_eq!(shown(&a, painted(&a)).strokes.len(), 1);
}

#[test]
fn layers_share_a_drawing_and_one_can_get_its_own() {
    let mut a = app(&["layer.new_solid", "layer.new_solid", "layer.new_solid"], ViewTool::Brush);
    let all: Vec<_> = a.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    let first = a.painting_of(paint_effects(&a, all[2])[0]).unwrap();
    a.pick([all[0], all[1]]);
    a.link_drawn(first).unwrap();
    assert_eq!(a.mask_users(first), 3);
    // Painted on one of them, it is on all.
    a.pick([all[0]]);
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    assert_eq!(shown(&a, painted(&a)).strokes.len(), 2);
    let field = Address::new(Thing::Item(paint_effects(&a, all[0])[0]), "painting");
    assert_eq!(a.may_point_at(&field), [Thing::Mask(first)]);
    run(&mut a, "mask.new");
    assert_eq!(a.may_point_at(&field), [Thing::Mask(first)], "a mask is no drawing");
    a.give_own_drawn(&field).unwrap();
    let own = a.painting_of(paint_effects(&a, all[0])[0]).unwrap();
    assert!(own != first && a.mask_users(first) == 2);
    a.give_new_drawn(&field).unwrap();
    assert!(a.shape_items(Thing::Mask(a.painting_of(paint_effects(&a, all[0])[0]).unwrap())).is_empty());
    let before = a.comp().unwrap().masks().count();
    run(&mut a, "paint.purge");
    assert_eq!(a.comp().unwrap().masks().count(), before - 1, "the copy nobody uses");
}

#[test]
fn a_copied_layer_has_a_drawing_of_its_own_and_a_moved_one_takes_its_drawings_along() {
    let mut a = app(&["layer.new_solid"], ViewTool::Brush);
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    let first = active(&a);
    a.go_to(Frame(10));
    run(&mut a, "paint.new_drawing");
    let frames = |a: &App, layer| {
        let painting = a.painting_of(paint_effects(a, layer)[0]).unwrap();
        let part = Thing::Item(a.shape_items(Thing::Mask(painting))[0].id);
        (painting, drawing(a, part).keys.iter().map(|k| k.frame.0).collect::<Vec<_>>())
    };
    run(&mut a, "layer.duplicate");
    let copy = active(&a);
    assert!(copy != first && frames(&a, copy).0 != frames(&a, first).0);
    a.store.edit("t", a.place(), |e| e.move_layer(copy, Frame(7))).unwrap();
    assert_eq!((frames(&a, first).1, frames(&a, copy).1), (vec![0, 10], vec![7, 17]));
}

#[test]
fn the_next_stroke_goes_on_the_same_layer_and_shift_goes_on_from_the_last() {
    let mut a = app(&["comp.new"], ViewTool::Brush);
    stroke(&mut a, LINE, NONE);
    let layer = painted(&a);
    stroke(&mut a, &[[300.0, 300.0]], SHIFT);
    let all = shown(&a, layer);
    assert_eq!(all.strokes.len(), 2);
    let on = place(&a, layer);
    let line: Vec<_> = all.strokes[1].points.iter().map(|p| on.point([p[0], p[1]])).collect();
    assert_eq!(line, [[200.0, 100.0], [300.0, 300.0]]);
    // Dragged with Shift: a line of its own.
    stroke(&mut a, &[[10.0, 10.0], [60.0, 90.0], [50.0, 10.0]], SHIFT);
    assert_eq!(shown(&a, layer).strokes[2].points.len(), 2);
}

#[test]
fn auto_key_starts_a_new_drawing_and_the_eraser_a_copy() {
    let mut a = app(&["comp.new"], ViewTool::Brush);
    stroke(&mut a, LINE, NONE);
    let layer = painted(&a);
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
    let mut a = app(&["layer.new_solid", "mask.new"], ViewTool::Brush);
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
    assert_eq!(drawing(&a, owner).keys.len(), 1, "both strokes are on this frame");
    assert_eq!(a.eval().pair(owner, "position", a.now().unwrap()), [100.0, 100.0]);
    a.session.view_tool = ViewTool::Eraser;
    stroke(&mut a, LINE, NONE);
    let all = shown(&a, owner);
    assert_eq!(all.strokes.iter().map(|s| s.erase).collect::<Vec<_>>(), [false, false, true]);
    assert_eq!(all.strokes[0].color, [1.0; 4]);
    assert_eq!(all.strokes[0].points[0], [0.0, 0.0, 1.0]);
    // Over a part that takes away it has strokes of its own, and takes from all of the mask.
    let at = Address::new(owner, "combine");
    a.store.edit("t", a.place(), |e| e.change_value(&at, Frame(0), &Value::choice("subtract"), false)).unwrap();
    stroke(&mut a, LINE, NONE);
    let [_, eraser] = a.shape_items(mask) else { panic!("a part for the eraser") };
    assert_eq!(eraser.name, Some(Name::Numbered { kind: "eraser".into(), number: 1 }));
    assert!(shown(&a, Thing::Item(eraser.id)).strokes[0].erase);
    assert_eq!(painted(&a), owner, "the brush goes on where it was");
    a.session.view_tool = ViewTool::Brush;
    stroke(&mut a, LINE, NONE);
    assert_eq!((shown(&a, owner).strokes.len(), a.shape_items(mask).len()), (4, 2));
}

#[test]
fn the_eraser_needs_something_to_erase() {
    let mut a = app(&["layer.new_solid"], ViewTool::Eraser);
    assert_eq!(stroke(&mut a, LINE, NONE), Some("nothing_to_erase"));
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
    assert_eq!(active(&a), below);
    let painted_on = place(&a, painted(&a));
    let painted = Arc::clone(&shown(&a, painted(&a)).strokes[0]);
    // On the same place of the plane as the pointer saw, through the perspective.
    for (point, seen) in [(painted.points[0], LINE[0]), (*painted.points.last().unwrap(), LINE[2])] {
        let at = painted_on.point([point[0], point[1]]);
        assert!((at[0] - seen[0]).abs() < 1e-3 && (at[1] - seen[1]).abs() < 1e-3, "{at:?} {seen:?}");
    }
}

#[test]
fn what_is_painted_over_something_erased_is_seen() {
    let mut a = app(&["layer.new_solid", "mask.new"], ViewTool::Brush);
    stroke(&mut a, LINE, NONE);
    let mask = Thing::Mask(a.active_mask().unwrap());
    let brush = painted(&a);
    let above = |e: &mut app_project::Edit<'_>| app_path::add_part(e, mask, "gradient", "gradient");
    a.store.edit("t", a.place(), above).unwrap();
    a.session.view_tool = ViewTool::Eraser;
    stroke(&mut a, LINE, NONE);
    a.session.view_tool = ViewTool::Brush;
    stroke(&mut a, LINE, NONE);
    assert_eq!(a.shape_items(mask).len(), 4, "brush, gradient, eraser and a brush over that");
    assert!(painted(&a) != brush && Thing::Item(a.shape_items(mask)[3].id) == painted(&a));
}

#[test]
fn what_he_draws_goes_into_a_mask_of_the_picked_effect() {
    let mut a = app(&["layer.new_solid", "effect.gaussian_blur"], ViewTool::Brush);
    let layer = active(&a);
    let effects = |a: &App| a.store.project().layer(layer).unwrap().items.of(Family::Effect).len();
    let blur = a.shown_effect().unwrap();
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    assert!(a.mask_of(blur).is_some() && a.is_at_mask(blur) && effects(&a) == 1);
    a.store.undo().unwrap();
    assert!(a.mask_of(blur).is_none() && !a.is_at_mask(blur), "one step");
    a.session.view_tool = ViewTool::Rectangle;
    let Pressed::Drag(mut drag) = a.tool_press(pointer([10.0; 2], NONE), None).unwrap() else { panic!() };
    drag.moved(&mut a, pointer([200.0; 2], NONE)).unwrap();
    drag.end(&mut a).unwrap();
    let mask = a.mask_of(blur).unwrap();
    assert!(a.is_at_mask(blur) && effects(&a) == 1 && a.shape_items(Thing::Mask(mask)).len() == 1);
    // On its values he can still paint in the same mask, and it opens.
    a.pick_effects([blur]);
    a.session.view_tool = ViewTool::Brush;
    stroke(&mut a, LINE, NONE);
    assert!(a.is_at_mask(blur) && a.shape_items(Thing::Mask(mask)).len() == 2);
    // A Paint effect is painted in, until its mask is what he works on.
    run(&mut a, "paint.new");
    let paint = a.shown_effect().filter(|e| *e != blur).unwrap();
    stroke(&mut a, LINE, NONE);
    assert!(a.mask_of(paint).is_none());
    a.give_new_drawn(&Address::new(Thing::Item(paint), "mask")).unwrap();
    a.pick_masks_of([paint]);
    stroke(&mut a, LINE, NONE);
    assert_eq!(a.shape_items(Thing::Mask(a.mask_of(paint).unwrap())).len(), 1);
}

#[test]
fn auto_key_gives_a_mask_a_drawing_for_each_frame() {
    let mut a = app(&["layer.new_solid", "mask.new"], ViewTool::Brush);
    a.session.auto_key = true;
    for frame in [10, 20] {
        a.go_to(Frame(frame));
        (0..2).for_each(|_| assert_eq!(stroke(&mut a, LINE, NONE), None));
    }
    let owner = painted(&a);
    let keys = |a: &App| -> Vec<_> { drawing(a, owner).keys.iter().map(|k| k.frame.0).collect() };
    assert_eq!((keys(&a), shown(&a, owner).strokes.len()), (vec![10, 20], 2));
    // Before the first one that one is seen, and painted on.
    a.session.auto_key = false;
    a.go_to(Frame(5));
    stroke(&mut a, LINE, NONE);
    a.go_to(Frame(10));
    assert_eq!((keys(&a), shown(&a, owner).strokes.len()), (vec![10, 20], 3));
}

#[test]
fn a_mask_is_painted_frame_by_frame_once_it_has_two_drawings() {
    let mut a = app(&["layer.new_solid", "mask.new"], ViewTool::Brush);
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
fn he_never_paints_where_it_is_not_seen() {
    let mut a = app(&["layer.new_solid"], ViewTool::Brush);
    let layer = active(&a);
    let span = app_project::Span { start: Frame(20), end: Frame(60) };
    a.store
        .edit("t", a.place(), |e| {
            e.layer(layer)?.span = span;
            Ok(())
        })
        .unwrap();
    a.go_to(Frame(80));
    assert_eq!(stroke(&mut a, LINE, NONE), Some("playhead_outside"));
    a.go_to(Frame(30));
    assert_eq!(stroke(&mut a, LINE, NONE), None);
    run(&mut a, "km.mute");
    assert!(stroke(&mut a, LINE, NONE).is_some());
}

#[test]
fn a_picked_drawing_is_the_one_that_is_copied() {
    let mut a = app(&["comp.new"], ViewTool::Brush);
    (0..2).for_each(|_| assert_eq!(stroke(&mut a, LINE, NONE), None));
    a.go_to(Frame(10));
    run(&mut a, "paint.new_drawing");
    a.go_to(Frame(20));
    let own = painted(&a);
    let strokes = |app: &App| (shown(app, own).strokes.len(), drawing(app, own).keys.len());
    assert_eq!(strokes(&a), (0, 2));
    let first = drawing(&a, own).keys[0].id;
    a.session.keys.insert(first);
    run(&mut a, "paint.duplicate_drawing");
    assert_eq!(strokes(&a), (2, 3));
}
