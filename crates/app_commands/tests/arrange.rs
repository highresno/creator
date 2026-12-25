//! Lining up, spreading, fitting to the comp, clips after each other, and new layers from the playhead.

#![cfg(test)]

use app_commands::places::around;
use app_commands::{App, Registry};
use app_project::{Address, LayerId, Span, Value};
use app_time::Frame;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn why(app: &App, id: &str) -> Option<&'static str> {
    Registry::default().why_not(id, app).map(|r| r.0)
}

/// Solids of a tenth of the comp (384 x 216) with their middles here.
fn small(places: &[[f64; 2]]) -> (App, Vec<LayerId>) {
    let mut app = App::default();
    let mut all = Vec::new();
    for at in places {
        run(&mut app, "layer.new_solid");
        let layer = app.session.active.unwrap();
        set(&mut app, layer, "scale", Value::Pair([10.0; 2]));
        set(&mut app, layer, "position", Value::Pair(*at));
        all.push(layer);
    }
    app.pick(all.clone());
    (app, all)
}

/// On this one only, also when others are picked.
fn set(app: &mut App, layer: LayerId, param: &str, to: Value) {
    let picked = std::mem::replace(&mut app.session.picked, [layer].into());
    app.set_value(&Address::layer(layer, param), |_| to.clone()).unwrap();
    app.session.picked = picked;
}

/// Left, top, right, bottom in the picture.
fn sides(app: &App, layer: LayerId) -> [i64; 4] {
    app.layer_outline(layer).and_then(around).unwrap().map(|n| n.round() as i64)
}

#[test]
fn lined_up_and_spread_they_keep_what_hangs_on_them_right() {
    let (mut app, all) = small(&[[400.0, 300.0], [1000.0, 700.0], [3000.0, 900.0]]);
    // The second hangs on the first: it is moved by it, and still ends up in line.
    app.store.edit("tie", app.place(), |e| e.set_parent(all[1], Some(all[0]), Frame(0))).unwrap();
    let was = all.iter().map(|l| sides(&app, *l)).collect::<Vec<_>>();
    let xs = |app: &App| all.iter().map(|l| sides(app, *l)[0]).collect::<Vec<_>>();
    run(&mut app, "layer.distribute_x");
    assert_eq!(xs(&app), [208, 1508, 2808]);
    assert_eq!(why(&app, "layer.distribute_x"), Some("already_there"));
    run(&mut app, "layer.align_right");
    assert_eq!(xs(&app), [2808; 3]);
    run(&mut app, "layer.align_top");
    assert_eq!(all.iter().map(|l| sides(&app, *l)[1]).collect::<Vec<_>>(), [192; 3]);
    assert_eq!(why(&app, "layer.align_top"), Some("already_there"));
    (0..3).for_each(|_| drop(app.store.undo()));
    assert_eq!(all.iter().map(|l| sides(&app, *l)).collect::<Vec<_>>(), was);
    // One alone goes to the comp.
    app.pick([all[2]]);
    assert_eq!(why(&app, "layer.distribute_y"), Some("select_three"));
    run(&mut app, "layer.align_bottom");
    run(&mut app, "layer.align_middle_x");
    assert_eq!(sides(&app, all[2]), [1728, 1944, 2112, 2160]);
}

#[test]
fn fit_shows_all_of_it_and_fill_covers_the_comp() {
    let (mut app, all) = small(&[[400.0, 300.0], [1000.0, 700.0]]);
    // One stands on its side, one has its anchor in a corner.
    set(&mut app, all[0], "rotation", Value::Number(90.0));
    set(&mut app, all[1], "anchor", Value::Pair([0.0; 2]));
    run(&mut app, "layer.fit_comp");
    assert_eq!(sides(&app, all[0]), [1313, 0, 2528, 2160]);
    assert_eq!(sides(&app, all[1]), [0, 0, 3840, 2160]);
    assert_eq!(why(&app, "layer.fit_comp"), Some("already_there"));
    run(&mut app, "layer.fill_comp");
    assert_eq!(sides(&app, all[0]), [0, -2333, 3840, 4493]);
    assert_eq!(sides(&app, all[1]), [0, 0, 3840, 2160]);
    // On a slant it covers the corners too, and no more than that.
    set(&mut app, all[0], "rotation", Value::Number(30.0));
    run(&mut app, "layer.fill_comp");
    let (back, [x0, y0, x1, y1]) =
        (app.seen_matrix(all[0]).unwrap().inverse().unwrap(), app.layer_box(all[0]).unwrap());
    let corners = [[0.0, 0.0], [3840.0, 0.0], [3840.0, 2160.0], [0.0, 2160.0]].map(|p| back.point(p));
    let least = corners.map(|[x, y]| (x - x0).min(x1 - x).min(y - y0).min(y1 - y)).into_iter().fold(f64::MAX, f64::min);
    assert!(least.abs() < 0.01, "{least}");
}

#[test]
fn clips_go_after_each_other_and_the_comp_gets_as_long() {
    let (mut app, all) = small(&[[400.0, 300.0]; 3]);
    let comp = app.comp().unwrap().id;
    app.store
        .edit("setup", app.place(), |e| {
            for (layer, (start, end)) in all.iter().zip([(0, 100), (0, 60), (30, 250)]) {
                e.layer(*layer)?.span = Span { start: Frame(start), end: Frame(end) };
            }
            Ok(())
        })
        .unwrap();
    app.pick([all[0]]);
    assert_eq!(why(&app, "layer.in_a_row"), Some("select_several"));
    app.pick(all.clone());
    run(&mut app, "layer.in_a_row");
    let spans = |app: &App| {
        let span = |l: &LayerId| app.store.project().layer(*l).unwrap().span;
        all.iter().map(span).map(|s| (s.start.0, s.end.0)).collect::<Vec<_>>()
    };
    // The two that began together: the upper one first.
    assert_eq!(spans(&app), [(60, 160), (0, 60), (160, 380)]);
    assert_eq!(app.store.project().comp(comp).unwrap().range.end, Frame(380));
    assert_eq!(why(&app, "layer.in_a_row"), Some("already_there"));
    app.store.undo();
    assert_eq!(spans(&app), [(0, 100), (0, 60), (30, 250)]);
    assert_eq!(app.store.project().comp(comp).unwrap().range.end, Frame(250));
}

#[test]
fn a_new_layer_starts_at_the_playhead_when_he_wants_that() {
    let mut app = App::default();
    let mut new = |id: &str, at: i64, wanted: bool| {
        app.preferences.new_layers_at_playhead = wanted;
        app.go_to(Frame(at));
        run(&mut app, id);
        let span = app.store.project().layer(app.session.active.unwrap()).unwrap().span;
        (span.start.0, span.end.0)
    };
    assert_eq!(new("layer.new_solid", 40, false), (0, 250));
    assert_eq!(new("layer.new_solid", 40, true), (40, 165));
    assert_eq!(new("layer.new_empty", 200, true), (200, 250), "not past the end");
    assert_eq!(new("layer.new_camera", 40, true), (0, 250), "the picture would jump");
}
