//! The row with the time of a clip, with the pointer.

use crate::bench::Bench;
use app_commands::value_rows::ValueRow;
use app_commands::{OnTime, TimelineTool};
use app_project::{LayerId, LayerKind, MediaFacts, MediaKind, Name, Place, Span};
use app_time::{Fps, Frame};
use egui::{Key, Modifiers, PointerButton};

const PER_SECOND: f64 = 25.0;
/// Low enough to be seen whole under the viewer.
const ROW: f32 = 96.0;

/// Two films over each other from 0 to 100 in a comp of 250, and one after the lower. The film is 10 seconds.
fn films() -> (Bench, [LayerId; 3]) {
    let mut bench = Bench::with(&["comp.new", "mode.edit"]);
    let app = &mut bench.window().desk.app;
    let comp = app.comp().unwrap().id;
    let made = app.store.edit("setup", Place::default(), |e| {
        e.comp(comp)?.fps = Fps::FPS_25;
        e.comp(comp)?.range.end = Frame(250);
        let fps = Some(Fps::FPS_25);
        let facts = MediaFacts { kind: MediaKind::Video, size: [64, 36], fps, seconds: 10.0, has_sound: false };
        let media = e.add_media("Sea", "/nowhere/sea.mov", facts);
        let low = e.add_track(comp, None)?;
        let high = e.add_track(comp, None)?;
        let mut clip = |track, start, end| {
            let span = Span { start: Frame(start), end: Frame(end) };
            e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)
        };
        Ok([clip(low, 0, 100)?, clip(high, 0, 100)?, clip(low, 150, 200)?])
    });
    let all = made.unwrap();
    app.pick([all[0]]);
    app.set_row_height(all[0], &ValueRow::Time, Some(ROW));
    app.set_row_height(all[1], &ValueRow::Time, Some(ROW));
    bench.settle();
    (bench, all)
}

fn points(bench: &mut Bench, layer: LayerId) -> Vec<[i64; 2]> {
    let (now, _) = bench.window().desk.app.time_of(layer).unwrap();
    let whole = |seconds: f64| (seconds * PER_SECOND).round() as i64;
    now.points().iter().map(|p| [whole(p.at), whole(p.film)]).collect()
}

fn end(bench: &mut Bench, layer: LayerId) -> i64 {
    bench.window().desk.app.store.project().layer(layer).unwrap().span.end.0
}

/// Where a frame is.
fn x(bench: &mut Bench, frame: f32) -> f32 {
    let end = bench.window().desk.app.comp().unwrap().range.end.0 as f32;
    309.0 + frame * 1262.0 / end
}

/// Where a moment of the film is in the row that is lowest, in seconds.
fn y(bench: &Bench, film: f32) -> f32 {
    let names = bench.find_all_left_of(app_labels::text("command.speed.show"), 280.0);
    let name = names.iter().map(|at| at.y).fold(0.0, f32::max);
    // The name stands in the middle of the first 22.
    let [over, under] = app_ui_kit::tokens::TIME_ROOM;
    let (top, bottom) = (name - 11.0 + over.min(ROW / 4.0), name - 11.0 + ROW - under.min(ROW / 4.0));
    bottom - film / 10.0 * (bottom - top)
}

/// The row is open on the picked clips.
fn opened() -> (Bench, [LayerId; 3]) {
    let (mut bench, all) = films();
    bench.window().desk.run("speed.show");
    bench.settle();
    (bench, all)
}

#[test]
fn the_menu_on_the_clip_opens_the_row() {
    let (mut bench, [low, ..]) = films();
    let clips = bench.find_all_left_of("Sea", 700.0).into_iter().filter(|at| at.x > 300.0);
    let clip = clips.max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    bench.press_right(clip.x, clip.y);
    bench.picture("time_menu");
    bench.choose("command.speed.show");
    assert!(bench.window().desk.app.is_time_open(low));
    bench.picture("time_plain");
}

#[test]
fn the_line_is_pulled_into_a_faster_and_a_slower_part() {
    let (mut bench, [low, high, _]) = opened();
    let from = [x(&mut bench, 25.0), y(&bench, 1.0)];
    let to = [x(&mut bench, 25.0), y(&bench, 3.0)];
    bench.drag(from, to);
    let now = points(&mut bench, low);
    assert!(now.len() == 3 && (now[1][0] - 25).abs() < 3 && (now[1][1] - 75).abs() < 5, "{now:?}");
    assert_eq!(points(&mut bench, high).len(), 2, "it was not picked");
    let (across, up) = (x(&mut bench, 60.0), y(&bench, 5.0));
    bench.point(across, up - 20.0);
    bench.picture("time_pulled");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(points(&mut bench, low), [[0, 0], [100, 100]], "one step");
}

#[test]
fn the_number_in_the_middle_is_pulled_for_all_picked_clips() {
    let (mut bench, [low, high, after]) = opened();
    bench.window().desk.app.pick([low, high]);
    bench.window().desk.app.session.timeline.tool = TimelineTool::Ripple;
    bench.settle();
    let at = [x(&mut bench, 50.0), y(&bench, 2.0)];
    bench.drag(at, [at[0] + 60.0, at[1]]);
    let faster = end(&mut bench, low);
    assert!(faster < 60, "{faster}");
    assert_eq!((end(&mut bench, high), end(&mut bench, after)), (faster, 100 + faster));
    bench.picture("time_faster");
}

#[test]
fn he_types_a_place_and_a_speed() {
    let (mut bench, [low, ..]) = opened();
    let at = [x(&mut bench, 50.0), y(&bench, 2.0)];
    bench.press(at[0], at[1]);
    bench.picture("time_typing");
    bench.key(Modifiers::CTRL, Key::A);
    bench.write("200");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(points(&mut bench, low), [[0, 0], [50, 100]]);
    // The plus after the end.
    let plus = [x(&mut bench, 50.0) + app_ui_kit::tokens::TIME_PLUS, y(&bench, 4.0)];
    bench.press(plus[0], plus[1]);
    bench.write("-2 +1");
    bench.key(Modifiers::NONE, Key::Enter);
    let now = points(&mut bench, low);
    assert_eq!(now.iter().map(|p| p[1]).collect::<Vec<_>>(), [0, 100, 50, 75], "{now:?}");
    let away = y(&bench, 8.0);
    bench.point(at[0], away);
    bench.picture("time_back_and_forth");
}

#[test]
fn what_has_no_room_is_hidden_and_the_clip_says_so() {
    let (mut bench, [low, ..]) = opened();
    bench.window().desk.app.set_speed(low, 0, 0.4, false).unwrap();
    bench.settle();
    assert_eq!((end(&mut bench, low), points(&mut bench, low)), (150, vec![[0, 0], [250, 100]]));
    bench.picture("time_no_room");
}

#[test]
fn delete_and_backspace_and_the_right_button() {
    let (mut bench, [low, ..]) = opened();
    let from = [x(&mut bench, 25.0), y(&bench, 1.0)];
    let to = [x(&mut bench, 25.0), y(&bench, 3.0)];
    bench.carry(from, to);
    bench.button(PointerButton::Secondary, egui::pos2(to[0], to[1]), true);
    bench.button(PointerButton::Secondary, egui::pos2(to[0], to[1]), false);
    bench.let_go(to);
    assert_eq!(points(&mut bench, low), [[0, 0], [100, 100]], "he took it back");
    bench.drag(from, to);
    bench.key(Modifiers::NONE, Key::X);
    assert_eq!(points(&mut bench, low), [[0, 0], [100, 100]]);
    assert!(bench.window().desk.app.store.project().layer(low).is_some(), "only the point is gone");
    bench.window().desk.app.set_speed(low, 0, 2.0, false).unwrap();
    bench.settle();
    let away = [x(&mut bench, 25.0), y(&bench, 8.0)];
    bench.press(away[0], away[1]);
    assert_eq!(bench.window().desk.app.session.frame, Frame(25), "a click beside the line is a look at that time");
    assert!(matches!(bench.window().desk.app.session.pointed.time, Some((l, OnTime::Line { .. })) if l == low));
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(points(&mut bench, low), [[0, 0], [100, 100]]);
}

#[test]
fn a_soft_change_freeze_and_backwards_look_like_it() {
    let (mut bench, [low, high, _]) = opened();
    let app = &mut bench.window().desk.app;
    app.pick([low, high]);
    app.session.timeline.tool = TimelineTool::Ripple;
    app.go_to(Frame(40));
    let id = |a: &app_commands::App, i: usize| a.time_of(low).unwrap().0.points()[i].id;
    app.add_times(low, 1.0, None).unwrap();
    app.set_speed(low, 0, 0.25, false).unwrap();
    let second = id(app, 1);
    app.soften(low, second, 0.8).unwrap();
    app.store.end_drag().unwrap();
    app.type_places(low, OnTime::End, &app_project::clip_time::read_places("-1.5")).unwrap();
    app.go_to(Frame(120));
    bench.window().desk.run("speed.freeze");
    bench.window().desk.app.set_row_height(low, &ValueRow::Time, Some(180.0));
    bench.window().desk.app.pick_time(low, second, false);
    // More room for the timeline.
    bench.drag([700.0, 624.0], [700.0, 330.0]);
    bench.settle();
    bench.picture("time_soft");
}
