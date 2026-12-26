//! Painting on what is to be cut out of a film, as the panel does it: press, move, let go.

#![cfg(test)]

use app_commands::{App, BrushPart, CUTOUT, HeldKeys, Notice, Pointer, Pressed, Registry, ViewTool};
use app_project::content::{HintWay, Hints};
use app_project::{Address, Family, Item, LayerId, LayerKind, MediaFacts, MediaKind, Name, Span, Thing, Value};
use app_time::{Fps, Frame};

/// A film of 100 x 50 in the middle of the comp, twice as large, from its frame 10 on. It is there from 5 to 25.
fn app() -> (App, LayerId) {
    with_rate(None)
}

/// `None` = the film has the rate of the comp.
fn with_rate(rate: Option<Fps>) -> (App, LayerId) {
    let mut app = App::default();
    Registry::default().run("comp.new", &mut app).unwrap();
    let (comp, track, fps) = app.comp().map(|c| (c.id, c.tracks[0].id, c.fps)).unwrap();
    let facts = MediaFacts {
        kind: MediaKind::Video,
        size: [100, 50],
        fps: Some(rate.unwrap_or(fps)),
        seconds: 9.0,
        has_sound: false,
    };
    let made = app.store.edit("add", app.place(), |e| {
        let media = e.add_media("a", "/nowhere/a.mov", facts);
        let span = Span { start: Frame(-5), end: Frame(25) };
        let layer = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
        e.trim_start(layer, Frame(5))?;
        e.change_value(&Address::layer(layer, "scale"), Frame(0), &Value::Pair([200.0; 2]), false)?;
        Ok(layer)
    });
    let layer = made.unwrap();
    app.pick([layer]);
    app.go_to(Frame(5));
    Registry::default().run("tool.cutout", &mut app).unwrap();
    app.set_brush(BrushPart::Size, 20.0);
    (app, layer)
}

fn why_not(app: &App, command: &str) -> Option<&'static str> {
    Registry::default().why_not(command, app).map(|why| why.0)
}

fn run(app: &mut App, command: &str) {
    Registry::default().run(command, app).unwrap_or_else(|why| panic!("{command}: {why:?}"));
}

/// From the middle of the comp. Gives why he can not.
fn paint(app: &mut App, places: &[[f64; 2]], alt: bool) -> Option<&'static str> {
    let [w, h] = app.comp().unwrap().size.map(|n| f64::from(n) / 2.0);
    let held = HeldKeys { alt, ..HeldKeys::default() };
    let at = |[x, y]: &[f64; 2]| Pointer { at: [w + x, h + y], pixel: 1.0, pressure: 1.0, held };
    let trail: Vec<_> = places.iter().map(at).collect();
    let is_hint = app.session.view_tool == ViewTool::Cutout;
    match app.tool_press(trail[0], None).unwrap() {
        Pressed::Drag(mut drag) => {
            drag.moved_along(app, &trail[1..]).unwrap();
            assert_eq!(drag.view().hint.map(|h| h.out), is_hint.then_some(alt));
            drag.end(app).unwrap();
            None
        }
        Pressed::Refused(why) => Some(why.0),
        _ => panic!("not a stroke"),
    }
}

fn cutouts(app: &App, layer: LayerId) -> Vec<&Item> {
    let effects = app.store.project().items(Thing::Layer(layer)).unwrap().of(Family::Effect);
    let masks = effects.iter().filter_map(|e| app.mask_of(e.id));
    masks.flat_map(|m| app.shape_items(Thing::Mask(m))).filter(|i| i.kind.as_str() == CUTOUT).collect()
}

fn hints(item: &Item) -> &Hints {
    let Value::Hints(hints) = &item.params.get("hints").unwrap().base else { panic!() };
    hints
}

#[test]
fn the_first_stroke_makes_a_mask_with_a_cutout_of_the_film() {
    let (mut a, layer) = app();
    assert_eq!(a.painted_cutout(), None);
    let steps = a.store.revision();
    assert_eq!(paint(&mut a, &[[0.0, 0.0], [1.0, 0.0], [40.0, 20.0]], false), None);
    assert_eq!(a.store.revision(), steps + 1, "one step");
    let all = cutouts(&a, layer);
    let [item] = all.as_slice() else { panic!("{}", all.len()) };
    assert_eq!(item.params.get("layer").unwrap().base, Value::Ref(Some(Thing::Layer(layer))));
    let stroke = &hints(item).strokes[0];
    // In the pixels of the film, and in its own time. What is too near to tell anything new is left out.
    assert_eq!(stroke.points, [[50.0, 25.0], [70.0, 35.0]]);
    assert_eq!((stroke.frame, stroke.size, stroke.out), (10, 10.0, false));
    assert_eq!(a.painted_cutout(), Some(item.id));
    let line = &a.cutout_lines()[0];
    assert_eq!((line.size, line.points.len()), (20.0, 2));

    // On another frame, and with Alt to take away: the same cutout.
    a.go_to(Frame(8));
    assert!(a.cutout_lines().is_empty());
    assert_eq!(paint(&mut a, &[[10.0, 0.0]], true), None);
    let all = cutouts(&a, layer);
    assert_eq!(all.len(), 1);
    assert_eq!((hints(all[0]).strokes[1].frame, hints(all[0]).strokes[1].out), (13, true));
    a.store.undo().unwrap();
    assert_eq!(hints(cutouts(&a, layer)[0]).strokes.len(), 1);
}

#[test]
fn he_goes_on_with_the_one_that_is_there_or_begins_another_in_a_new_mask() {
    let (mut a, layer) = app();
    paint(&mut a, &[[0.0, 0.0]], false);
    // The layer alone is picked again, later.
    a.pick([layer]);
    a.session.parts.clear();
    paint(&mut a, &[[5.0, 0.0]], false);
    assert_eq!(cutouts(&a, layer).len(), 1);
    // A Mask effect without a mask is where he wants a new one.
    Registry::default().run("effect.mask", &mut a).unwrap();
    assert_eq!(a.painted_cutout(), None);
    paint(&mut a, &[[9.0, 0.0]], false);
    let all = cutouts(&a, layer);
    assert_eq!(all.iter().map(|i| hints(i).strokes.len()).collect::<Vec<_>>(), [2, 1]);
}

#[test]
fn it_says_why_there_is_nothing_to_paint_on() {
    let (mut a, layer) = app();
    a.go_to(Frame(2));
    assert_eq!(paint(&mut a, &[[0.0, 0.0]], false), Some("playhead_outside"));
    a.go_to(Frame(5));
    paint(&mut a, &[[0.0, 0.0]], false);
    let at = Address::new(Thing::Item(cutouts(&a, layer)[0].id), "frozen");
    a.store.edit("x", a.place(), |e| e.change_value(&at, Frame(0), &Value::Bool(true), false)).unwrap();
    assert_eq!(paint(&mut a, &[[0.0, 0.0]], false), Some("cutout_frozen"));
    Registry::default().run("layer.new_solid", &mut a).unwrap();
    assert_eq!(paint(&mut a, &[[0.0, 0.0]], false), Some("no_film_picked"));
    a.session.view_tool = ViewTool::Select;
    let why = Registry::default().why_not("tool.cutout", &a).map(|w| w.0);
    assert_eq!(why, Some("no_film_picked"));
}

#[test]
fn a_stroke_he_lets_go_of_with_esc_never_was() {
    let (mut a, _) = app();
    let steps = a.store.revision();
    let at = Pointer { at: [960.0, 540.0], pixel: 1.0, pressure: 1.0, held: HeldKeys::default() };
    let Pressed::Drag(drag) = a.tool_press(at, None).unwrap() else { panic!() };
    drag.cancel(&mut a);
    assert_eq!(a.store.revision(), steps);
}

/// How it was worked out again: from which frame of the film, and the first and last it changes.
fn runs(app: &App, layer: LayerId) -> Vec<(i64, Option<i64>, Option<i64>)> {
    hints(cutouts(app, layer)[0]).runs.iter().map(|r| (r.frame, r.first, r.last)).collect()
}

#[test]
fn it_is_worked_out_again_from_the_playhead_to_the_nearest_stroke() {
    let (mut a, layer) = app();
    assert_eq!(why_not(&a, "cutout.render_back"), Some("no_cutout"));
    // Frame 5 of the comp shows frame 10 of the film.
    paint(&mut a, &[[0.0, 0.0]], false);
    assert_eq!(why_not(&a, "cutout.render_back"), Some("no_room"), "the clip begins here");
    a.go_to(Frame(15));
    paint(&mut a, &[[5.0, 0.0]], false);
    run(&mut a, "cutout.render_back");
    assert_eq!(why_not(&a, "cutout.render_back"), Some("cutout_rendered"));
    a.go_to(Frame(10));
    run(&mut a, "cutout.render_forward");
    assert_eq!(runs(&a, layer), [(20, Some(11), Some(20)), (15, Some(15), Some(19))]);
    let id = cutouts(&a, layer)[0].id;
    let marks: Vec<_> = a.cutout_marks(id).iter().map(|m| (m.at, m.is_painted)).collect();
    assert_eq!(marks, [(5.0, true), (10.0, false), (15.0, true)]);
    run(&mut a, "cutout.next_mark");
    assert_eq!(a.session.frame, Frame(15));
    assert_eq!(why_not(&a, "cutout.next_mark"), Some("no_mark_there"));
    run(&mut a, "cutout.previous_mark");
    assert_eq!(a.session.frame, Frame(10));
    // A stroke from now on stops at the next mark too, and one undo takes both back.
    a.go_to(Frame(12));
    paint(&mut a, &[[5.0, 0.0]], false);
    assert_eq!(runs(&a, layer)[2], (17, Some(17), Some(19)));
    a.store.undo().unwrap();
    assert_eq!((runs(&a, layer).len(), hints(cutouts(&a, layer)[0]).strokes.len()), (2, 2));
}

#[test]
fn the_brush_puts_the_mask_right_in_this_frame_alone_and_rendering_begins_from_that() {
    let (mut a, layer) = app();
    paint(&mut a, &[[0.0, 0.0]], false);
    let effect = *a.session.parts.first().unwrap();
    assert_eq!(a.session.parts.len(), 1, "the effect alone is picked: it is one thing");
    run(&mut a, "cutout.lock");
    a.go_to(Frame(9));
    a.session.view_tool = ViewTool::Brush;
    let mask = a.mask_of(effect);
    assert!(a.painted_mask() == mask && a.painted_cutout().is_none() && a.onion().is_none());
    a.set_brush(BrushPart::Size, 40.0);
    assert_eq!(paint(&mut a, &[[10.0, 0.0], [30.0, 0.0]], false), None, "also when it is locked");
    a.session.view_tool = ViewTool::Eraser;
    paint(&mut a, &[[0.0, 20.0]], false);
    let items = a.shape_items(Thing::Mask(mask.unwrap()));
    let [_, fixes] = items else { panic!("{}", items.len()) };
    let keys = &fixes.params.get("drawing").unwrap().keys;
    let drawn: Vec<_> =
        keys.iter().map(|k| (k.frame.0, matches!(&k.value, Value::Drawing(d) if d.strokes.len() == 2))).collect();
    assert_eq!(drawn, [(9, true), (10, false)]);
    let project = a.store.project();
    assert_eq!(project.cutout_of(project.item(effect).unwrap()).map(|i| i.id), Some(cutouts(&a, layer)[0].id));
    assert_eq!(app_labels::thing(project, Thing::Item(effect)), app_labels::text("shape.cutout"));

    assert_eq!(why_not(&a, "cutout.render_forward"), Some("cutout_frozen"));
    run(&mut a, "cutout.unlock");
    run(&mut a, "cutout.render_forward");
    let fixed = &hints(cutouts(&a, layer)[0]).runs[0].fixed;
    // In the pixels of the film: it is shown twice as large, with its middle in that of the comp.
    let is: Vec<_> = fixed.iter().map(|s| (s.frame, s.out, s.size.round(), s.points[0].map(f64::round))).collect();
    assert_eq!(is, [(14, false, 20.0, [55.0, 25.0]), (14, true, 30.0, [50.0, 35.0])]);
}

#[test]
fn a_locked_one_opens_with_the_button_and_is_locked_on_all_picked_layers() {
    let (mut a, layer) = app();
    paint(&mut a, &[[0.0, 0.0]], false);
    run(&mut a, "layer.duplicate");
    let other = a.session.active.unwrap();
    assert_ne!(layer, other);
    a.pick([layer, other]);
    let of = |a: &App, on| {
        let effects = a.store.project().items(Thing::Layer(on)).unwrap().of(Family::Effect);
        let is = a.store.project().cutout_of(&effects[0]).unwrap();
        (effects[0].id, is.id, a.is_cutout_locked(is.id))
    };
    let (effect, cutout, _) = of(&a, layer);
    a.switch_cutout_lock(effect).unwrap();
    assert!(of(&a, layer).2 && of(&a, other).2);
    assert_eq!(why_not(&a, "cutout.lock"), Some("cutout_frozen"));
    let why = a.tool_press(Pointer { at: [960.0, 540.0], pixel: 1.0, pressure: 1.0, held: HeldKeys::default() }, None);
    let Pressed::Refused(why) = why.unwrap() else { panic!() };
    let notice = Notice::refused(&why);
    assert_eq!((notice.button(), notice.undo), (Some("cutout.unlock"), Some("cutout.unlock")));
    run(&mut a, notice.undo.unwrap());
    assert!(!of(&a, layer).2 && !of(&a, other).2);
    // Its values are those of the effect: they go to the others too, all but the film.
    let same = |param| a.same_value(&Address::new(Thing::Item(cutout), param)).len();
    if of(&a, other).1 != cutout {
        assert_eq!((same("cutout_edge"), same("layer")), (2, 1));
    }
}

#[test]
fn after_a_cut_each_half_has_its_own_roto_brush() {
    let (mut a, layer) = app();
    paint(&mut a, &[[0.0, 0.0]], false);
    a.go_to(Frame(15));
    run(&mut a, "layer.split");
    let project = a.store.project();
    let films: Vec<_> = a.comp().unwrap().layers().map(|l| l.id).collect();
    assert_eq!(films.len(), 2);
    for film in films {
        let effect = &project.items(Thing::Layer(film)).unwrap().of(Family::Effect)[0];
        let own = project.cutout_of(effect).unwrap();
        assert_eq!(own.params.get("layer").unwrap().base, Value::Ref(Some(Thing::Layer(film))));
    }
    assert!(project.layer(layer).is_some());
}

/// The keys of what is put right by hand: where, and whether something is drawn from there on.
fn fixes(app: &App) -> Vec<(i64, bool)> {
    let mask = app.comp().unwrap().masks().next().unwrap();
    mask.fixes().unwrap().params.get("drawing").unwrap().keys.iter().map(|k| (k.frame.0, !k.is_blank())).collect()
}

/// Puts these frames right, each with one stroke.
fn fix(app: &mut App, frames: &[i64]) {
    app.session.view_tool = ViewTool::Brush;
    for frame in frames {
        app.go_to(Frame(*frame));
        assert_eq!(paint(app, &[[0.0, 0.0]], false), None);
    }
}

fn pick_fixes(app: &mut App, layer: LayerId, frames: &[i64]) {
    let mask = app.comp().unwrap().masks().next().unwrap().clone();
    let keys = &mask.fixes().unwrap().params.get("drawing").unwrap().keys;
    app.session.keys.clear();
    keys.iter().filter(|k| frames.contains(&k.frame.0)).for_each(|k| app.pick_key(layer, k.id, true));
}

#[test]
fn what_is_put_right_never_lasts_longer_because_another_one_goes_away() {
    let (mut a, layer) = app();
    paint(&mut a, &[[0.0, 0.0]], false);
    // With nothing picked but the clip he still paints in the mask.
    a.pick([layer]);
    fix(&mut a, &[7, 8, 9]);
    let all = [(7, true), (8, true), (9, true), (10, false)];
    assert_eq!(fixes(&a), all);
    pick_fixes(&mut a, layer, &[8]);
    run(&mut a, "key.delete_selected");
    assert_eq!(fixes(&a), [(7, true), (8, false), (9, true), (10, false)]);
    a.store.undo().unwrap();
    pick_fixes(&mut a, layer, &[10]);
    run(&mut a, "key.delete_selected");
    assert_eq!(fixes(&a), [(7, true), (8, true), (9, false)], "its end goes with it");
    // Moved away from the one it touches.
    pick_fixes(&mut a, layer, &[8, 9]);
    let keys = a.picked_keys();
    a.store.begin_drag("move", a.place()).unwrap();
    a.move_keys(&keys, Frame(5)).unwrap();
    a.store.end_drag().unwrap();
    assert_eq!(fixes(&a), [(7, true), (8, false), (13, true), (14, false)]);
    // Back again it stops where it touches it, as long as it was.
    pick_fixes(&mut a, layer, &[13, 14]);
    let keys = a.picked_keys();
    a.store.begin_drag("move", a.place()).unwrap();
    a.move_keys(&keys, Frame(-9)).unwrap();
    a.store.end_drag().unwrap();
    assert_eq!(fixes(&a), [(7, true), (8, true), (9, false)]);
    // The end never comes before the start, with the keys on the keyboard either.
    pick_fixes(&mut a, layer, &[9]);
    run(&mut a, "layer.nudge_left_10");
    assert_eq!(fixes(&a), [(7, true), (8, true), (9, false)]);
    pick_fixes(&mut a, layer, &[7, 8, 9]);
    run(&mut a, "key.delete_selected");
    assert_eq!(fixes(&a), []);
    let mask = a.comp().unwrap().masks().next().unwrap();
    assert!(
        matches!(&mask.fixes().unwrap().params.get("drawing").unwrap().base, Value::Drawing(d) if d.strokes.is_empty())
    );
}

#[test]
fn a_mark_is_on_the_frame_he_painted_on_whatever_the_rate() {
    for rate in [(24, 1), (24000, 1001), (25, 1), (30, 1), (60, 1)] {
        let rate = Fps::new(rate.0, rate.1).unwrap();
        let (mut a, layer) = with_rate(Some(rate));
        for frame in 5..25 {
            a.go_to(Frame(frame));
            paint(&mut a, &[[0.0, 0.0]], false);
            let id = cutouts(&a, layer)[0].id;
            let film = hints(cutouts(&a, layer)[0]).strokes.last().unwrap().frame;
            let at = a.shown_at(id, film).unwrap() as i64;
            a.go_to(Frame(at));
            assert!(at <= frame && frame - at < 3, "{rate:?}: {frame} {at}");
            assert!(!a.cutout_lines().is_empty(), "{rate:?}: what he painted is seen there");
        }
    }
}

#[test]
fn on_a_clip_that_goes_backwards_forward_is_still_the_way_of_the_comp() {
    let (mut a, layer) = app();
    a.go_to(Frame(10));
    paint(&mut a, &[[0.0, 0.0]], false);
    fix(&mut a, &[10, 12]);
    assert_eq!(fixes(&a), [(10, true), (11, false), (12, true), (13, false)]);
    run(&mut a, "speed.reverse");
    // The clip is there from 5 to 25: what was 5 frames from its start is so far from its end.
    assert_eq!(fixes(&a), [(17, true), (18, false), (19, true), (20, false)]);
    let id = cutouts(&a, layer)[0].id;
    assert_eq!(a.cutout_marks(id)[0].at, 19.0);
    a.go_to(Frame(22));
    let [from, to] = a.cutout_reach(id, HintWay::Forward).unwrap();
    assert!((21.5..=22.5).contains(&from) && to == 25.0, "{from} {to}");
    run(&mut a, "cutout.render_forward");
    let painted = hints(cutouts(&a, layer)[0]).strokes[0].frame;
    let (frame, first, last) = runs(&a, layer)[0];
    assert!(first.is_none() && last == Some(frame) && frame < painted, "{frame} {painted}");
}

#[test]
fn the_padlock_leaves_a_clip_on_a_locked_track_alone_and_finds_the_same_brush_on_the_others() {
    let (mut a, layer) = app();
    paint(&mut a, &[[0.0, 0.0]], false);
    run(&mut a, "layer.duplicate");
    let other = a.session.active.unwrap();
    // The other one has a mask with a drawn shape before it.
    a.pick([other]);
    run(&mut a, "mask.new");
    run(&mut a, "part.move_up");
    a.pick([layer, other]);
    let brush = |a: &App, on| {
        let effects = a.store.project().items(Thing::Layer(on)).unwrap().of(Family::Effect);
        effects.iter().find_map(|e| Some((e.id, a.store.project().cutout_of(e)?.id))).unwrap()
    };
    let (effect, cutout) = brush(&a, layer);
    a.switch_cutout_lock(effect).unwrap();
    assert!(a.is_cutout_locked(cutout) && a.is_cutout_locked(brush(&a, other).1));
    let track = a.store.project().layer(layer).unwrap().track;
    a.store.edit("lock", a.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert!(a.switch_cutout_lock(effect).is_err() && a.is_locked(Thing::Item(cutout)));
}
