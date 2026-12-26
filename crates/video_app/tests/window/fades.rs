//! The handles of fades on clips, and at the cut between two.

use crate::bench::Bench;
use crate::timeline::x;
use app_project::{End, Layer, LayerKind, Name, Place, Span, Value};
use app_time::Frame;
use egui::{Key, Modifiers};
use std::sync::Arc;

/// The upper edge of the only track, and how high a clip on it is.
const TOP: f32 = 771.0;
const HIGH: f32 = 40.0;

/// Two clips on a closed track, 0 to 100 and 100 to 200.
fn two() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let (comp, first) = (app.session.comp.unwrap(), app.session.active.unwrap());
    let done = app.store.edit("test", Place::default(), |e| {
        let track = e.layer(first)?.track;
        e.layer(first)?.span.end = Frame(100);
        e.add_layer(comp, track, Span { start: Frame(100), end: Frame(200) }, LayerKind::Solid, Name::Source)
    });
    done.unwrap();
    app.pick([]);
    bench.close_tracks();
    bench.settle();
    bench
}

fn read(bench: &mut Bench) -> Vec<[i64; 4]> {
    let one = |l: &Arc<Layer>| [l.span.start.0, l.span.end.0, l.fades.start.long.0, l.fades.finish.long.0];
    bench.window().desk.app.comp().unwrap().draw_order().into_iter().map(one).collect()
}

#[test]
fn he_pulls_a_fade_out_of_the_corner_and_bends_its_line() {
    let mut bench = two();
    bench.point(x(50), TOP + 20.0);
    bench.picture("fades_hover");
    let corner = [x(0) + 8.0, TOP + 8.0];
    bench.drag(corner, [corner[0] + x(40) - x(0), TOP + 30.0]);
    assert_eq!(read(&mut bench), [[0, 100, 40, 0], [100, 200, 0, 0]]);
    bench.drag([x(100) - 8.0, TOP + 8.0], [x(80) - 8.0, TOP + 8.0]);
    assert_eq!(read(&mut bench)[0], [0, 100, 40, 20]);
    bench.picture("fades_both");
    // The middle of the line, up.
    bench.drag([x(20), TOP + HIGH / 2.0], [x(20), TOP + 8.0]);
    let layer = Arc::clone(bench.window().desk.app.comp().unwrap().draw_order()[0]);
    assert!(layer.fades.start.bend > 0.4, "{}", layer.fades.start.bend);
    bench.picture("fades_bent");
    // Under the handle it is still the end.
    bench.drag([x(100) - 6.0, TOP + 20.0], [x(90) - 6.0, TOP + 20.0]);
    assert_eq!(read(&mut bench)[0], [0, 90, 40, 20]);
    // Escape lets go, and Backspace over the handle takes the fade away.
    bench.point(x(40), TOP + 8.0);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(read(&mut bench)[0], [0, 90, 0, 20]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(read(&mut bench)[0], [0, 90, 40, 20]);
}

#[test]
fn all_picked_clips_fade_by_the_same_and_the_picture_with_them() {
    let mut bench = two();
    bench.window().desk.run("layer.select_all");
    bench.settle();
    bench.drag([x(100) + 9.0, TOP + 8.0], [x(120) + 9.0, TOP + 8.0]);
    let long: Vec<_> = read(&mut bench).iter().map(|l| l[2]).collect();
    assert_eq!(long, [20, 20]);
    bench.window().desk.app.go_to(Frame(110));
    let seen = bench.picture("fades_picked").at(600, 200);
    assert!((150..215).contains(&seen[0]), "half of white: {seen:?}");
    let layer = bench.window().desk.app.comp().unwrap().draw_order()[0].clone();
    let half = bench.window().desk.app.comp().unwrap().faded(&layer, 10.0).picture();
    assert!((half - 0.5).abs() < 1e-9 && layer.fades.at(End::Finish).long == Frame(0));
}

#[test]
fn two_clips_go_over_into_each_other_at_the_diamond() {
    let mut bench = two();
    let second = bench.window().desk.app.comp().unwrap().draw_order()[1].id;
    let red = app_project::Address::layer(second, "solid_color");
    bench.window().desk.app.set_value(&red, |_| Value::Color([1.0, 0.0, 0.0, 1.0])).unwrap();
    let low = TOP + HIGH - 9.0;
    bench.point(x(100) + 2.0, low);
    bench.picture("fades_cut");
    bench.drag([x(100), low], [x(115), low]);
    assert_eq!(read(&mut bench), [[0, 115, 0, 0], [85, 200, 30, 0]]);
    bench.window().desk.app.go_to(Frame(100));
    bench.point(x(110), TOP + 15.0);
    let seen = bench.picture("fades_cross").at(600, 200);
    assert!(seen[0] > 250 && (150..215).contains(&seen[1]), "between white and red: {seen:?}");
    // Its right handle, and back to a plain cut.
    bench.drag([x(115) - 6.0, low], [x(110) - 6.0, low]);
    assert_eq!(read(&mut bench), [[0, 110, 0, 0], [90, 200, 20, 0]]);
    bench.point(x(110) - 6.0, low);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(read(&mut bench), [[0, 100, 0, 0], [100, 200, 0, 0]]);
    // From the menu on a clip.
    bench.press_right(x(50), TOP + 20.0);
    bench.picture("fades_menu");
    bench.choose("command.fade.cross");
    assert_eq!(read(&mut bench), [[0, 113, 0, 0], [88, 200, 25, 0]]);
}
