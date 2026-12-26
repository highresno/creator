//! Following what is flat in a film, as the panels do it: draw on it, render, put it right, lay the surface, let a mask
//! hang on it. The film is made here, so where everything is is known.

#![cfg(test)]

use app_commands::{App, Grip, HeldKeys, Pointer, Pressed, Registry, TraceLook, ViewTool};
use app_geom::Mat3;
use app_media::{FilmColor, FilmKind, FilmSpec, FilmWriter, RgbaImage, Squeeze, look_into};
use app_project::content::HintWay;
use app_project::schema::LEAVE_OUT;
use app_project::{Address, LayerId, LayerKind, Name, Span, Thing, Value};
use app_render::MediaPictures;
use app_time::{Fps, Frame};
use app_trace::{LeftOut, TraceLink};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

const SIZE: [u32; 2] = [320, 180];
const FRAMES: i64 = 24;
/// It goes so far each frame.
const SPEED: [f64; 2] = [2.0, 0.5];

fn thrown(x: i64, y: i64) -> f64 {
    let mut n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u64;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177_441);
    ((n ^ (n >> 16)) % 20_001) as f64 / 10_000.0 - 1.0
}

fn cloud([x, y]: [f64; 2], size: f64) -> f64 {
    let (u, v) = (x / size, y / size);
    let (a, b) = (u.floor(), v.floor());
    let soft = |t: f64| t * t * (3.0 - 2.0 * t);
    let (fu, fv) = (soft(u - a), soft(v - b));
    let at = |i: f64, j: f64| thrown((a + i) as i64, (b + j) as i64);
    let (upper, lower) = (at(0.0, 0.0) * (1.0 - fu) + at(1.0, 0.0) * fu, at(0.0, 1.0) * (1.0 - fu) + at(1.0, 1.0) * fu);
    upper * (1.0 - fv) + lower * fv
}

fn picture(frame: i64) -> RgbaImage {
    let mut image = RgbaImage::new(SIZE);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let at = [i as u32 % SIZE[0], i as u32 / SIZE[0]].map(|n| f64::from(n) + 0.5);
        let on = [0, 1].map(|n| at[n] - SPEED[n] * frame as f64);
        let light = 30_000.0 + 7000.0 * [5.0, 12.0, 30.0].map(|s| cloud(on, s)).iter().sum::<f64>();
        *pixel = [light as u16, light as u16, light as u16, u16::MAX];
    }
    image
}

/// Made once for all the tests.
fn film() -> &'static Path {
    static FILM: OnceLock<tempfile::TempDir> = OnceLock::new();
    let folder = FILM.get_or_init(|| {
        let folder = tempfile::tempdir().unwrap();
        let (fps, squeeze) = (Fps::FPS_25, Squeeze::default());
        let (kind, color) = (FilmKind::Prores422Hq, FilmColor::Rec709);
        let spec = FilmSpec { size: SIZE, fps, kind, alpha: false, color, sound: None, squeeze, deep: true };
        let mut film = FilmWriter::create(&folder.path().join("film.mov"), &spec, true).unwrap();
        (0..FRAMES).for_each(|n| film.push(&picture(n)).unwrap());
        film.finish().unwrap();
        folder
    });
    static PATH: OnceLock<std::path::PathBuf> = OnceLock::new();
    PATH.get_or_init(|| folder.path().join("film.mov"))
}

/// The film twice as large in the middle of the comp, from the start of it, and a track on it that is picked.
fn app() -> (App, LayerId) {
    let mut app = App::default();
    run(&mut app, "comp.new");
    let (comp, track, fps) = app.comp().map(|c| (c.id, c.tracks[0].id, c.fps)).unwrap();
    assert_eq!(fps, Fps::FPS_25, "the test counts on it");
    let facts = look_into(film()).unwrap().facts;
    let made = app.store.edit("add", app.place(), |e| {
        let media = e.add_media("film", &film().to_string_lossy(), facts);
        let span = Span { start: Frame(0), end: Frame(FRAMES) };
        let layer = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
        e.change_value(&Address::layer(layer, "scale"), Frame(0), &Value::Pair([200.0; 2]), false)?;
        Ok(layer)
    });
    let film = made.unwrap();
    app.traces.start(Arc::new(TraceLink::start(|| {}).unwrap()));
    app.pick([film]);
    run(&mut app, "trace.new");
    (app, film)
}

fn run(app: &mut App, command: &str) {
    Registry::default().run(command, app).unwrap_or_else(|why| panic!("{command}: {why:?}"));
}

fn why_not(app: &App, command: &str) -> Option<&'static str> {
    Registry::default().why_not(command, app).map(|why| why.0)
}

/// From pixels of the film to the comp.
fn seen(app: &App, [x, y]: [f64; 2]) -> [f64; 2] {
    let [w, h] = app.comp().unwrap().size.map(|n| f64::from(n) / 2.0);
    [w + 2.0 * (x - 160.0), h + 2.0 * (y - 90.0)]
}

fn pointer(app: &App, at: [f64; 2]) -> Pointer {
    Pointer { at: seen(app, at), pixel: 1.0, pressure: 1.0, held: HeldKeys::default() }
}

fn drag(app: &mut App, from: [f64; 2], to: [f64; 2]) {
    let (from, to) = (pointer(app, from), pointer(app, to));
    let Pressed::Drag(mut drag) = app.tool_press(from, None).unwrap() else { panic!("nothing is there") };
    drag.moved(app, to).unwrap();
    drag.end(app).unwrap();
}

/// With the pen, in pixels of the film.
fn draw(app: &mut App, points: &[[f64; 2]]) {
    for at in points.iter().chain(points.first()) {
        let at = pointer(app, *at);
        if let Pressed::Drag(drag) = app.tool_press(at, None).unwrap() {
            drag.end(app).unwrap();
        }
    }
}

const AREA: [[f64; 2]; 5] = [[60.0, 40.0], [160.0, 30.0], [220.0, 60.0], [200.0, 130.0], [70.0, 120.0]];

fn wait(app: &mut App) {
    let began = Instant::now();
    let trace = app.session.active.unwrap();
    loop {
        app.look_after_files();
        if !app.traces.is_busy(trace) && app.traces.wakes_in().is_none() {
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(60), "it never ends");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.notices.is_empty(), "{:?}", app.notices);
}

fn followed() -> (App, LayerId) {
    let (mut a, film) = app();
    a.go_to(Frame(8));
    draw(&mut a, &AREA);
    run(&mut a, "trace.render_forward");
    wait(&mut a);
    run(&mut a, "trace.render_back");
    wait(&mut a);
    (a, film)
}

/// How far from the truth a place of the surface is in this frame, in pixels of the film.
fn off(app: &App, frame: i64) -> f64 {
    let trace = app.store.project().layer(app.session.active.unwrap()).unwrap().trace().unwrap();
    let ([x, y], base) = (trace.pose(frame).point([140.0, 80.0]), trace.base.unwrap());
    let by = SPEED.map(|s| s * (frame - base) as f64);
    (x - 140.0 - by[0]).hypot(y - 80.0 - by[1])
}

#[test]
fn what_he_draws_is_followed_both_ways_from_where_he_is() {
    let (mut a, film) = app();
    assert_eq!((a.session.view_tool, why_not(&a, "trace.render_forward")), (ViewTool::Pen, Some("nothing_to_follow")));
    a.go_to(Frame(8));
    draw(&mut a, &AREA);
    let trace = a.session.active.unwrap();
    assert_eq!(a.session.view_tool, ViewTool::Select, "it is closed, so the pen is put away");
    assert_eq!(a.picked_shapes(Thing::Layer(trace)).len(), 1);
    assert_eq!(a.trace_reach(trace, HintWay::Forward), Some([8.0, 24.0]));
    assert_eq!(why_not(&a, "trace.surface"), Some("not_followed"));
    let steps = a.store.steps();
    run(&mut a, "trace.render_forward");
    wait(&mut a);
    assert_eq!(a.store.steps(), steps + 1, "what is found is no step of its own");
    assert!((8..FRAMES).all(|f| off(&a, f) < 0.15), "{:?}", (8..FRAMES).map(|f| off(&a, f)).collect::<Vec<_>>());
    let parts = a.trace_parts(trace);
    assert_eq!(parts.iter().map(|p| (p.look, p.ends)).collect::<Vec<_>>(), [(TraceLook::Sure, [8.0, 24.0])]);
    run(&mut a, "trace.render_back");
    wait(&mut a);
    assert!((0..FRAMES).all(|f| off(&a, f) < 0.15));

    // What hangs on it goes along, in the film as it is seen in the comp.
    let now = |a: &App, frame| {
        let moment = app_project::Moment { frame, ..a.now().unwrap() };
        a.eval().layer_matrix(trace, moment).point([140.0, 80.0])
    };
    let ([ax, ay], [bx, by]) = (now(&a, 8.0), now(&a, 18.0));
    assert!((bx - ax - 40.0).abs() < 0.5 && (by - ay - 10.0).abs() < 0.5, "{ax} {ay} {bx} {by}");
    // The step taken back takes all of it.
    a.store.undo().unwrap();
    a.store.undo().unwrap();
    assert!(a.store.project().layer(trace).unwrap().trace().unwrap().found.is_empty());
    assert!(a.store.project().layer(film).is_some());
}

#[test]
fn a_corner_he_puts_right_is_followed_again_up_to_the_next() {
    let (mut a, _) = followed();
    let trace = a.session.active.unwrap();
    // Laid wrong first, so that there is something to put right: on this frame it is 6 pixels off.
    a.go_to(Frame(16));
    let view = a.trace_view().unwrap();
    assert!(!view.is_base && a.has_corners(&view));
    let corner = view.pose.point(view.corners.unwrap()[2]);
    drag(&mut a, corner, [corner[0] + 3.0, corner[1]]);
    assert_eq!(a.picked_grip(), Some(Grip::Corner(2)));
    let at = a.store.project().layer(trace).unwrap().trace().unwrap().clone();
    assert!(at.anchors.contains_key(&16));
    wait(&mut a);
    assert!(a.trace_marks(trace).iter().map(|m| (m.at, m.is_painted)).eq([(8.0, true), (16.0, false)]));
    // With the pointer it finds the same place by itself, so all of it is right again.
    assert!((0..FRAMES).all(|f| off(&a, f) < 0.3), "{:?}", (0..FRAMES).map(|f| off(&a, f)).collect::<Vec<_>>());

    // With the keys it is where he says, to the pixel.
    let place = |a: &App| {
        let view = a.trace_view().unwrap();
        view.pose.point(view.corners.unwrap()[2])
    };
    let before = place(&a);
    for key in ["nudge.right", "nudge.right", "nudge.up_10", "nudge.down_fine"] {
        run(&mut a, key);
    }
    let after = place(&a);
    assert!((after[0] - before[0] - 2.0).abs() < 1e-6 && (after[1] - before[1] + 9.9).abs() < 1e-6);
    wait(&mut a);
    let last = place(&a);
    assert!((last[0] - after[0]).abs() < 1e-6 && (last[1] - after[1]).abs() < 1e-6, "it stays as he put it");
}

#[test]
fn the_surface_is_his_to_lay_and_never_changes_the_track() {
    let (mut a, _) = followed();
    let trace = a.session.active.unwrap();
    let pose = |a: &App| a.store.project().layer(trace).unwrap().trace().unwrap().pose(20);
    let was = pose(&a);
    a.go_to(Frame(20));
    run(&mut a, "trace.surface");
    run(&mut a, "trace.fit_picture");
    let view = a.trace_view().unwrap();
    let corners = view.corners.unwrap().map(|c| view.pose.point(c));
    for (is, at) in corners.iter().zip([[0.0, 0.0], [320.0, 0.0], [320.0, 180.0], [0.0, 180.0]]) {
        assert!((is[0] - at[0]).hypot(is[1] - at[1]) < 1e-6, "{corners:?}");
    }
    drag(&mut a, [320.0, 180.0], [300.0, 160.0]);
    drag(&mut a, [100.0, 80.0], [105.0, 80.0]);
    let view = a.trace_view().unwrap();
    let [x, y] = view.pose.point(view.corners.unwrap()[2]);
    assert!((x - 305.0).hypot(y - 160.0) < 1e-6, "{x} {y}");
    assert_eq!(pose(&a), was);
    // On the shape, which has five corners: the box around it on this frame.
    run(&mut a, "trace.fit_shape");
    let view = a.trace_view().unwrap();
    let [x, y] = view.pose.point(view.corners.unwrap()[0]);
    assert!((x - 60.0 - 24.0).abs() < 0.5 && (y - 30.0 - 6.0).abs() < 0.5, "{x} {y}");

    // Held still, the surface is seen where it lay when he said so.
    run(&mut a, "trace.hold");
    assert!(a.held_still().unwrap().point([5.0, 5.0]).iter().all(|n| (n - 5.0).abs() < 1e-6));
    a.go_to(Frame(10));
    let [x, y] = a.held_still().unwrap().point([500.0, 500.0]);
    assert!((x - 540.0).abs() < 0.8 && (y - 510.0).abs() < 0.8, "{x} {y}");
}

#[test]
fn one_place_of_his_own_is_followed_alone() {
    let (mut a, _) = app();
    run(&mut a, "tool.spot");
    let at = pointer(&a, [140.0, 80.0]);
    assert!(matches!(a.tool_press(at, None).unwrap(), Pressed::Done));
    assert!(matches!(a.picked_grip(), Some(Grip::Spot(_))) && a.session.view_tool == ViewTool::Select);
    run(&mut a, "nudge.right");
    run(&mut a, "nudge.left");
    drag(&mut a, [140.0, 80.0], [150.0, 80.0]);
    drag(&mut a, [150.0, 80.0], [140.0, 80.0]);
    run(&mut a, "trace.render_forward");
    wait(&mut a);
    assert!((0..FRAMES).all(|f| off(&a, f) < 0.3), "{:?}", (0..FRAMES).map(|f| off(&a, f)).collect::<Vec<_>>());
}

#[test]
fn points_and_whole_shapes_on_a_track_are_moved_like_all_others() {
    let (mut a, _) = app();
    draw(&mut a, &AREA);
    let trace = a.session.active.unwrap();
    let points = |a: &App| -> Vec<[f64; 2]> {
        let all = a.tool_shapes(Thing::Layer(trace));
        let [w, h] = a.comp().unwrap().size.map(|n| f64::from(n) / 2.0);
        all[0].points().map(|(_, [x, y])| [(x - w) / 2.0 + 160.0, (y - h) / 2.0 + 90.0]).collect()
    };
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.11;
    run(&mut a, "nudge.right_10");
    assert!(points(&a).iter().zip(AREA).all(|(is, [x, y])| near(*is, [x + 10.0, y])), "{:?}", points(&a));
    drag(&mut a, [120.0, 80.0], [110.0, 80.0]);
    assert!(points(&a).iter().zip(AREA).all(|(is, was)| near(*is, was)), "{:?}", points(&a));
    // The pen takes the points that are there, too.
    a.session.view_tool = ViewTool::Pen;
    drag(&mut a, AREA[2], [240.0, 70.0]);
    run(&mut a, "nudge.down");
    assert!(near(points(&a)[2], [240.0, 71.0]) && near(points(&a)[1], AREA[1]), "{:?}", points(&a));
}

struct Nothing;

impl MediaPictures for Nothing {}

#[test]
fn a_mask_on_the_film_says_what_is_left_out() {
    let (mut a, film) = followed();
    let trace = a.session.active.unwrap();
    // The mask hangs on the track, so it goes along.
    a.pick([film]);
    run(&mut a, "mask.new");
    let mask = a.active_mask().unwrap();
    // It covers all of the film to begin with.
    run(&mut a, "shape.delete");
    a.go_to(Frame(8));
    a.session.view_tool = ViewTool::Rectangle;
    drag(&mut a, [100.0, 50.0], [150.0, 100.0]);
    a.set_mask_parent(mask, Some(trace)).unwrap();
    let at = Address::layer(trace, LEAVE_OUT);
    let value = Value::Ref(Some(Thing::Mask(mask)));
    a.store.edit("leave_out", a.place(), |e| e.change_value(&at, Frame(0), &value, false)).unwrap();
    let left_out = LeftOut { project: a.store.project().clone(), code: None, mask, film, covers: Arc::new(Nothing) };
    let covers = |frame, at: [f64; 2]| left_out.at(frame).unwrap().seen(&Mat3::moved(at), [1, 1]).data[0] > 0.5;
    assert!(covers(8, [102.0, 52.0]) && covers(8, [148.0, 98.0]) && !covers(8, [98.0, 52.0]));
    assert!(covers(18, [122.0, 57.0]) && covers(18, [168.0, 103.0]) && !covers(18, [118.0, 57.0]));
    // And it is followed as well as before, without that part.
    a.pick([trace]);
    a.go_to(Frame(8));
    run(&mut a, "trace.render_forward");
    wait(&mut a);
    assert!((8..FRAMES).all(|f| off(&a, f) < 0.2), "{:?}", (8..FRAMES).map(|f| off(&a, f)).collect::<Vec<_>>());
}
