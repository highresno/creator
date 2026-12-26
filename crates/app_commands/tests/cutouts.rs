//! Painting on what is to be cut out of a film, as the panel does it: press, move, let go.

#![cfg(test)]

use app_commands::{App, BrushPart, CUTOUT, HeldKeys, Pointer, Pressed, Registry, ViewTool};
use app_project::content::Hints;
use app_project::{Address, Family, Item, LayerId, LayerKind, MediaFacts, MediaKind, Name, Span, Thing, Value};
use app_time::Frame;

/// A film of 100 x 50 in the middle of the comp, twice as large, from its frame 10 on. It is there from 5 to 25.
fn app() -> (App, LayerId) {
    let mut app = App::default();
    Registry::default().run("comp.new", &mut app).unwrap();
    let (comp, track, fps) = app.comp().map(|c| (c.id, c.tracks[0].id, c.fps)).unwrap();
    let facts = MediaFacts { kind: MediaKind::Video, size: [100, 50], fps: Some(fps), seconds: 9.0, has_sound: false };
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

/// From the middle of the comp. Gives why he can not.
fn paint(app: &mut App, places: &[[f64; 2]], alt: bool) -> Option<&'static str> {
    let [w, h] = app.comp().unwrap().size.map(|n| f64::from(n) / 2.0);
    let held = HeldKeys { alt, ..HeldKeys::default() };
    let at = |[x, y]: &[f64; 2]| Pointer { at: [w + x, h + y], pixel: 1.0, pressure: 1.0, held };
    let trail: Vec<_> = places.iter().map(at).collect();
    match app.tool_press(trail[0], None).unwrap() {
        Pressed::Drag(mut drag) => {
            drag.moved_along(app, &trail[1..]).unwrap();
            assert_eq!(drag.view().hint.map(|h| h.out), Some(alt));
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
