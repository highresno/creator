//! Following what is flat in a film, in the window: the bar, the surface, held still, and the close pictures.

use crate::bench::Bench;
use app_commands::{App, Grip};
use app_labels::text;
use app_media::{FilmColor, FilmKind, FilmSpec, FilmWriter, RgbaImage, Squeeze};
use app_time::{Fps, Frame};
use egui::{Key, Modifiers};
use std::path::PathBuf;

const SIZE: [u32; 2] = [640, 360];
const FRAMES: i64 = 16;
/// It goes so far each frame.
const SPEED: [i64; 2] = [6, 2];

/// Fields of every kind of grey, with a lighter board in the middle, that slide over the picture.
fn picture(frame: i64) -> RgbaImage {
    let mut image = RgbaImage::new(SIZE);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let (x, y) = (i as i64 % 640 - SPEED[0] * frame + 960, i as i64 / 640 - SPEED[1] * frame + 960);
        let field = |size: i64| {
            let n = (x / size * 7919 + y / size * 104_729).wrapping_mul(2_654_435_761) >> 7;
            n.rem_euclid(1000) as f64 / 1000.0
        };
        let is_board = (1120..1420).contains(&x) && (1040..1240).contains(&y);
        let light = 12_000.0 + 14_000.0 * field(9) + 9000.0 * field(31) + if is_board { 18_000.0 } else { 0.0 };
        *pixel = [light as u16, (light * 0.95) as u16, (light * 0.85) as u16, u16::MAX];
    }
    image
}

fn film(folder: &std::path::Path) -> PathBuf {
    let path = folder.join("film.mov");
    let (kind, color) = (FilmKind::Prores422Hq, FilmColor::Rec709);
    let squeeze = Squeeze::default();
    let spec = FilmSpec { size: SIZE, fps: Fps::FPS_25, kind, alpha: false, color, sound: None, squeeze, deep: true };
    let mut film = FilmWriter::create(&path, &spec, true).unwrap();
    (0..FRAMES).for_each(|n| film.push(&picture(n)).unwrap());
    film.finish().unwrap();
    path
}

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn run(bench: &mut Bench, command: &str) {
    assert_eq!(bench.window().desk.why_not(command), None, "{command}");
    bench.window().desk.run(command);
    bench.settle();
}

/// The film in a comp of its own, with a track on it and the pen in his hand.
fn open(folder: &std::path::Path) -> Bench {
    let mut bench = Bench::open();
    bench.window().dropped(vec![film(folder)]);
    bench.until("the film is in", |bench| app(bench).store.project().media().count() == 1);
    let media = app(&mut bench).store.project().media().next().unwrap().id;
    app(&mut bench).session.media.pick([app_project::Thing::Media(media)]);
    run(&mut bench, "media.new_comp");
    run(&mut bench, "layer.select_all");
    run(&mut bench, "trace.new");
    bench
}

/// Where this pixel of the comp is on the screen.
fn on_screen(bench: &mut Bench, at: [f64; 2]) -> [f32; 2] {
    let at = bench.window().shell.seen_at(at).unwrap();
    [at.x, at.y]
}

fn click(bench: &mut Bench, at: [f64; 2]) {
    let [x, y] = on_screen(bench, at);
    bench.press(x, y);
}

fn follow(bench: &mut Bench, command: &str) {
    run(bench, command);
    bench.until("it is followed", |bench| {
        let trace = app(bench).session.active.unwrap();
        !app(bench).traces.is_busy(trace)
    });
    bench.settle();
}

#[test]
fn he_draws_on_the_film_follows_it_and_sees_his_work_from_close_by() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = open(folder.path());
    app(&mut bench).go_to(Frame(6));
    bench.settle();
    bench.picture("trace_new");
    let area = [[200.0, 95.0], [490.0, 95.0], [490.0, 290.0], [200.0, 290.0]];
    for at in area.into_iter().chain([area[0]]) {
        click(&mut bench, at);
    }
    bench.settle();
    bench.picture("trace_drawn");
    follow(&mut bench, "trace.render_forward");
    follow(&mut bench, "trace.render_back");
    app(&mut bench).go_to(Frame(11));
    run(&mut bench, "trace.surface");
    run(&mut bench, "trace.fit_shape");
    bench.picture("trace_surface");
    run(&mut bench, "trace.surface");

    // A corner he puts right, held with the button and then picked.
    let view = app(&mut bench).trace_view().unwrap();
    let corner = view.to_seen().point(view.corners.unwrap()[1]);
    assert!((corner[0] - 520.0).hypot(corner[1] - 105.0) < 1.0, "{corner:?}");
    let from = on_screen(&mut bench, corner);
    bench.carry(from, [from[0] + 6.0, from[1] + 2.0]);
    bench.picture_now("trace_held");
    bench.let_go([from[0] + 6.0, from[1] + 2.0]);
    bench.until("it is followed again", |bench| {
        let trace = app(bench).session.active.unwrap();
        !app(bench).traces.is_busy(trace)
    });
    bench.settle();
    assert_eq!(app(&mut bench).picked_grip(), Some(Grip::Corner(1)));
    bench.until("the close pictures are there", |bench| bench.find(text("reference.last")).is_some());
    bench.settle();
    bench.picture("trace_close");
    let steps = app(&mut bench).store.steps();
    bench.key(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(app(&mut bench).store.steps(), steps + 1);

    // The close pictures lie where he puts them, are as large as he pulls them, and have their own zoom.
    let set = |bench: &mut Bench| app(bench).session.view.trace.reference;
    let name = bench.find(text("reference.last")).unwrap();
    bench.drag([name.x, name.y - 60.0], [name.x + 480.0, name.y + 240.0]);
    let moved = bench.find(text("reference.last")).unwrap();
    assert!((moved.x - name.x - 480.0).abs() < 2.0 && (moved.y - name.y - 300.0).abs() < 2.0, "{name:?} {moved:?}");
    let was = set(&mut bench);
    // The words begin a little inside the edge, however long they are.
    let left = bench.room_of(text("reference.last")).unwrap().left() - 12.0;
    let [left, top] = [left, moved.y - 212.0];
    bench.drag([left + 2.0, top + 2.0], [left + 122.0, top + 42.0]);
    let now = set(&mut bench);
    assert!((was.wide - now.wide - 40.0).abs() < 3.0, "{was:?} {now:?}");
    let name = bench.find(text("reference.now")).unwrap();
    bench.point(name.x, name.y - 60.0);
    bench.wheel(2.0, Modifiers::NONE);
    assert!(set(&mut bench).zoom > now.zoom && app(&mut bench).session.frame == Frame(11));
    run(&mut bench, "trace.vertical");
    let [last, next] = ["last", "next"].map(|name| bench.find(text(&format!("reference.{name}"))).unwrap());
    assert!((last.x - next.x).abs() < 3.0 && next.y > last.y + 300.0, "one under the other: {last:?} {next:?}");
    bench.picture("trace_vertical");
    run(&mut bench, "trace.vertical");

    // Held still, with the picture on it.
    run(&mut bench, "trace.hold");
    run(&mut bench, "trace.picture");
    app(&mut bench).go_to(Frame(2));
    bench.settle();
    bench.picture("trace_still");

    // Its rows in the timeline: how far it is, what is left out, and what is drawn on it, each with an eye.
    run(&mut bench, "trace.hold");
    // The tab of the timeline.
    bench.press(64.0, 641.0);
    bench.settle();
    bench.picture("trace_rows");
}

#[test]
fn points_he_draws_are_seen_from_close_by_and_a_mask_on_the_track_has_its_bar_too() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = open(folder.path());
    let area = [[200.0, 95.0], [490.0, 95.0], [490.0, 290.0]];
    click(&mut bench, area[0]);
    click(&mut bench, area[1]);
    bench.settle();
    // Between the presses it would lie in the way.
    assert_eq!(bench.find(text("reference.now")), None);
    click(&mut bench, area[2]);
    let from = on_screen(&mut bench, area[1]);
    bench.carry(from, [from[0] + 8.0, from[1]]);
    bench.picture_now("trace_point_held");
    assert!(
        bench.find(text("reference.now")).is_some() && bench.find(text("reference.last")).is_none(),
        "nothing is vouched for but this frame"
    );
    bench.let_go([from[0] + 8.0, from[1]]);
    click(&mut bench, area[0]);
    follow(&mut bench, "trace.render_forward");
    let trace = app(&mut bench).session.active.unwrap();

    // One point of it, and it is as with the corners.
    run(&mut bench, "tool.direct");
    let [x, y] = on_screen(&mut bench, area[2]);
    bench.press(x, y);
    bench.settle();
    assert!(bench.find(text("reference.now")).is_some());
    let steps = app(&mut bench).store.steps();
    bench.key(Modifiers::NONE, Key::ArrowDown);
    assert_eq!(app(&mut bench).store.steps(), steps + 1);
    bench.key(Modifiers::NONE, Key::PageDown);
    assert_eq!(app(&mut bench).session.frame, Frame(1));
    // Hidden, there is nothing to take hold of.
    run(&mut bench, "trace.outlines");
    bench.picture("trace_hidden");
    run(&mut bench, "trace.outlines");

    // A mask on the film that follows the track.
    let film = app(&mut bench).store.project().layer(trace).unwrap().parent.unwrap();
    app(&mut bench).pick([film]);
    run(&mut bench, "mask.new");
    assert_eq!(bench.find(text("trace_bar.hold")), None);
    let mask = app(&mut bench).active_mask().unwrap();
    app(&mut bench).set_mask_parent(mask, Some(trace)).unwrap();
    bench.settle();
    assert!(bench.find(text("trace_bar.hold")).is_some() && bench.find(text("trace_bar.surface")).is_none());
    run(&mut bench, "trace.hold");
    app(&mut bench).go_to(Frame(9));
    bench.settle();
    bench.picture("trace_mask");
}
