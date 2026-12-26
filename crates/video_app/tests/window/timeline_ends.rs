//! The ends of clips: where he takes hold of them, and what he sees while he drags one.

use crate::bench::Bench;
use crate::timeline::{layers, span, three, x, y};
use app_project::{LayerKind, MediaFacts, MediaKind, Name, Span};
use app_time::Frame;
use egui::{Key, Modifiers};

#[test]
fn the_end_of_a_clip_is_taken_beside_it_and_the_middle_of_a_gap_is_not() {
    let mut bench = three();
    bench.point(x(140) + 6.0, y(1));
    bench.picture("timeline_end_beside");
    bench.drag([x(140) + 6.0, y(1)], [x(120) + 6.0, y(1)]);
    assert_eq!(span(&mut bench, 1), [40, 120]);
    bench.drag([x(40) - 6.0, y(1)], [x(50) - 6.0, y(1)]);
    assert_eq!(span(&mut bench, 1), [50, 120]);
    bench.drag([x(50) + 12.0, y(1)], [x(60) + 12.0, y(1)]);
    assert_eq!(span(&mut bench, 1), [60, 120], "and further in than before");
    // Farther away it is the empty space, and so is the right button right beside the clip.
    bench.press(x(60) - 12.0, y(1));
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 1);
    bench.press(x(230), y(1));
    bench.press_right(x(60) - 5.0, y(1));
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 1);
    bench.key(Modifiers::NONE, Key::Escape);
    // Two clips with 3 frames (15 px) between them: the middle of that is the gap, beside it are the ends.
    let app = &mut bench.window().desk.app;
    let track = app.comp().unwrap().tracks[1].id;
    let (comp, late) = (app.session.comp.unwrap(), Span { start: Frame(123), end: Frame(200) });
    let done = app.store.edit("test", app_project::Place::default(), |e| {
        e.add_layer(comp, track, late, LayerKind::Solid, Name::Source)
    });
    done.unwrap();
    app.pick([]);
    bench.close_tracks();
    let middle = (x(120) + x(123)) / 2.0;
    bench.press(middle, y(1));
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 1);
    bench.drag([x(120) + 3.0, y(1)], [x(110) + 3.0, y(1)]);
    assert_eq!(span(&mut bench, 1), [60, 110]);
    // A small gap before the first clip can be picked too.
    let first = layers(&mut bench)[0].id;
    let app = &mut bench.window().desk.app;
    let done = app.store.edit("test", app_project::Place::default(), |e| {
        e.layer(first)?.span = Span { start: Frame(2), end: Frame(90) };
        Ok(())
    });
    done.unwrap();
    app.pick([]);
    bench.settle();
    bench.press(x(1), y(0));
    assert_eq!(bench.window().desk.app.picked_gaps().len(), 1);
    // A locked clip has no end to take.
    bench
        .window()
        .desk
        .app
        .store
        .edit("test", app_project::Place::default(), |e| {
            e.track(track)?.locked = true;
            Ok(())
        })
        .unwrap();
    bench.drag([x(110) + 4.0, y(1)], [x(90) + 4.0, y(1)]);
    assert_eq!(span(&mut bench, 1), [60, 110]);
}

#[test]
fn picked_clips_show_their_time_and_a_purple_frame_while_an_end_is_dragged() {
    let mut bench = three();
    bench.window().desk.run("layer.select_all");
    let purple = |bench: &mut Bench, name: &str, number: usize, from: i64, to: i64| {
        let seen = bench.picture(name);
        let row = (y(number) as u32 - 24)..(y(number) as u32 + 24);
        let is = |[r, g, b]: [u8; 3]| b > 200 && b > r.saturating_add(40) && r > g;
        row.map(|v| ((x(from) as u32 + 4)..(x(to) as u32 - 4)).filter(|h| is(seen.at(*h, v))).count()).max().unwrap()
    };
    // The numbers of the ruler are there before anything has changed.
    bench.carry([x(100) - 3.0, y(0)], [x(100) - 3.0, y(0) + 8.0]);
    let ruled = bench.picture("timeline_trim_begins");
    let light = |[r, g, b]: [u8; 3]| r > 180 && g > 180 && b > 180;
    let marks = |number: usize, from: i64| {
        let row = y(number) as u32 + 8..y(number) as u32 + 17;
        row.flat_map(|v| (x(from) as u32 + 100..x(from) as u32 + 400).map(move |h| (h, v)))
            .filter(|(h, v)| light(ruled.at(*h, *v)))
            .count()
    };
    assert!([(0, 0), (1, 40), (2, 80)].into_iter().all(|(n, from)| marks(n, from) > 10));
    bench.let_go([x(100) - 3.0, y(0) + 8.0]);
    bench.carry([x(100) - 3.0, y(0)], [x(70) - 3.0, y(0)]);
    for (number, end) in [100, 140, 180].into_iter().enumerate() {
        let dashes = purple(&mut bench, "timeline_trim_in", number, end - 30, end);
        assert!((40..120).contains(&dashes), "clip {number}: {dashes} of about 143 px");
    }
    bench.let_go([x(70) - 3.0, y(0)]);
    assert_eq!([0, 1, 2].map(|n| span(&mut bench, n)[1]), [70, 110, 150]);
    bench.carry([x(80) + 3.0, y(2)], [x(60) + 3.0, y(2)]);
    bench.picture("timeline_trim_start_out");
    bench.let_go([x(80) + 3.0, y(2)]);
}

#[test]
fn a_film_stops_at_its_end_with_an_orange_mark_and_the_solid_beside_it_goes_on() {
    let mut bench = three();
    let film = layers(&mut bench)[0].id;
    let app = &mut bench.window().desk.app;
    let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 4.8, has_sound: true };
    let done = app.store.edit("test", app_project::Place::default(), |e| {
        let media = e.add_media("a.wav", "a.wav", facts);
        e.change_source(film, LayerKind::Audio { media })
    });
    done.unwrap();
    bench.window().desk.run("layer.select_all");
    let orange = |bench: &mut Bench, name: &str| {
        let seen = bench.picture(name);
        let column =
            |h: u32| (y(0) as u32 - 15..y(0) as u32 + 15).filter(|v| seen.at(h, *v) == [0xFF, 0x8F, 0x66]).count();
        (x(120) as u32 - 5..x(120) as u32 + 3).map(column).max().unwrap()
    };
    bench.carry([x(100) - 3.0, y(0)], [x(115) - 3.0, y(0)]);
    assert_eq!(orange(&mut bench, "timeline_film_goes_on"), 0);
    bench.let_go([x(115) - 3.0, y(0)]);
    assert_eq!([0, 1].map(|n| span(&mut bench, n)), [[0, 115], [40, 155]]);
    bench.carry([x(115) - 3.0, y(0)], [x(150) - 3.0, y(0)]);
    assert!(orange(&mut bench, "timeline_film_stops") > 20);
    assert!(
        bench.find(&format!("+5{}", app_labels::text("unit.frames"))).is_some(),
        "how far the film goes, not the others"
    );
    bench.let_go([x(150) - 3.0, y(0)]);
    assert_eq!([0, 1].map(|n| span(&mut bench, n)), [[0, 120], [40, 190]]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!([0, 1].map(|n| span(&mut bench, n)), [[0, 115], [40, 155]], "one step");
}
