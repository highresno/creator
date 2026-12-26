//! The line of the volume over the waveform, with the pointer.

use crate::bench::Bench;
use app_project::{Address, LayerId, Place, Span, Thing, Value};
use app_time::Frame;
use egui::{Key, Modifiers, PointerButton};
use std::path::PathBuf;

/// A comp made from a file.
fn with_file(name: &str) -> (Bench, Option<Thing>) {
    let films = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files"));
    let mut bench = Bench::open();
    bench.window().dropped(vec![films.join(name)]);
    let media = |b: &mut Bench| b.window().desk.app.store.project().media().next().map(|m| Thing::Media(m.id));
    bench.until("the file is in", |b| media(b).is_some());
    let file = media(&mut bench);
    bench.window().desk.app.session.media.pick(file);
    bench.window().desk.run("media.new_comp");
    bench.settle();
    // From Media back to the clips.
    bench.press(65.0, 641.0);
    (bench, file)
}

/// A film with sound, twice, one over the other, each with its volume open. Both last the whole comp.
fn two() -> (Bench, [LayerId; 2]) {
    let (mut bench, _) = with_file("h264_groups.mov");
    let app = &mut bench.window().desk.app;
    let comp = app.comp().unwrap().clone();
    let low = comp.draw_order()[0].clone();
    let done = app.store.edit("test", Place::default(), |e| {
        let track = e.add_track(comp.id, None)?;
        e.layer(low.id)?.span = Span { start: Frame(0), end: comp.range.end };
        e.add_layer(comp.id, track, Span { start: Frame(0), end: comp.range.end }, low.kind.clone(), low.name.clone())
    });
    let [low, high] = [low.id, done.unwrap()];
    app.pick([]);
    for layer in [low, high] {
        app.open_value(layer, &volume(layer));
    }
    bench.settle();
    (bench, [low, high])
}

fn volume(layer: LayerId) -> Address {
    Address::layer(layer, "volume")
}

fn points(bench: &mut Bench, layer: LayerId) -> Vec<(i64, f64)> {
    let prop = bench.window().desk.app.store.project().prop(&volume(layer)).unwrap();
    prop.keys.iter().map(|k| (k.frame.0, k.value.number().unwrap())).collect()
}

fn base(bench: &mut Bench, layer: LayerId) -> f64 {
    bench.window().desk.app.store.project().prop(&volume(layer)).unwrap().base.number().unwrap()
}

fn give(bench: &mut Bench, layer: LayerId, points: &[(i64, f64)]) {
    let done = bench.window().desk.app.store.edit("test", Place::default(), |e| {
        points.iter().try_for_each(|(f, v)| e.set_key(&volume(layer), Frame(*f), &Value::Number(*v)))
    });
    done.unwrap();
    bench.settle();
}

/// The lower edge of the row of the lowest one, which is the one farthest down.
fn row(bench: &Bench) -> [f32; 2] {
    let all = bench.find_all_left_of(app_labels::text("section.sound"), 280.0);
    let y = all.iter().map(|at| at.y).fold(0.0, f32::max);
    // The name stands in the middle of the first 22.
    [y - 11.0, y - 11.0 + 96.0]
}

/// Where a volume stands in a row of 96.
fn y(bench: &Bench, decibel: f64) -> f32 {
    let [top, bottom] = [row(bench)[0] + 7.0, row(bench)[1] - 8.0];
    let of = |d: f64| 10f64.powf(d / 40.0);
    bottom - ((of(decibel) - of(-60.0)) / (of(12.0) - of(-60.0))) as f32 * (bottom - top)
}

/// Where a frame is.
fn x(bench: &mut Bench, frame: i64) -> f32 {
    let end = bench.window().desk.app.comp().unwrap().range.end.0 as f32;
    309.0 + frame as f32 * 1262.0 / end
}

fn last(bench: &mut Bench) -> i64 {
    bench.window().desk.app.comp().unwrap().range.end.0
}

#[test]
fn what_it_looks_like() {
    let (mut bench, [low, high]) = two();
    let end = last(&mut bench);
    bench.picture("volume_plain");
    give(&mut bench, low, &[(end / 5, 0.0), (end / 4, -16.0), (end * 3 / 4, -16.0), (end * 4 / 5, 4.0)]);
    give(&mut bench, high, &[(end / 3, -60.0)]);
    let at = [x(&mut bench, end / 2), y(&bench, -16.0)];
    bench.point(at[0], at[1]);
    let seen = bench.picture("volume_line");
    let line = (0..5).any(|d| seen.at(at[0] as u32 - 60, at[1] as u32 - 2 + d)[2] < 120);
    assert!(line, "a yellow line");
}

#[test]
fn a_click_makes_a_point_and_a_drag_moves_it_in_time_and_volume() {
    let (mut bench, [low, _]) = two();
    let at = [x(&mut bench, 20), y(&bench, 0.0)];
    bench.press(at[0], at[1]);
    assert_eq!(points(&mut bench, low), [(20, 0.0)]);
    let to = [x(&mut bench, 40), y(&bench, -12.0)];
    bench.drag(at, to);
    let moved = points(&mut bench, low);
    assert!(moved.len() == 1 && moved[0].0 == 40 && (moved[0].1 + 12.0).abs() < 1.0, "{moved:?}");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(points(&mut bench, low), [(20, 0.0)], "one step");
    // Shift keeps it on its frame when he goes mostly down.
    let (steep, slow) = ([at[0] + 9.0, y(&bench, -12.0)], [x(&mut bench, 40), at[1] + 9.0]);
    bench.held(Modifiers::SHIFT);
    bench.drag(at, steep);
    let down = points(&mut bench, low);
    assert!(down[0].0 == 20 && down[0].1 < -11.0, "{down:?}");
    bench.key(Modifiers::CTRL, Key::Z);
    bench.held(Modifiers::SHIFT);
    bench.drag(at, slow);
    assert_eq!(points(&mut bench, low), [(40, 0.0)], "or in its volume when he goes mostly across");
    bench.held(Modifiers::NONE);
    bench.key(Modifiers::NONE, Key::X);
    assert!(points(&mut bench, low).is_empty(), "X deletes the point that is picked");
}

#[test]
fn the_line_is_dragged_between_its_points_and_as_a_whole_without_any() {
    let (mut bench, [low, high]) = two();
    let (from, to) = (y(&bench, 0.0), y(&bench, -6.0));
    let middle = x(&mut bench, 50);
    bench.drag([middle, from], [middle + 9.0, to]);
    assert!((base(&mut bench, low) + 6.0).abs() < 1.0, "{}", base(&mut bench, low));
    assert_eq!(base(&mut bench, high), 0.0, "it was not picked");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(base(&mut bench, low), 0.0);
    bench.window().desk.run("layer.select_all");
    bench.settle();
    bench.drag([middle, from], [middle, to]);
    let both = [base(&mut bench, low), base(&mut bench, high)];
    assert!(both[0] < -5.0 && both[0] == both[1], "{both:?}");
    bench.key(Modifiers::CTRL, Key::Z);
    give(&mut bench, low, &[(20, 0.0), (60, 0.0), (75, 0.0)]);
    bench.drag([middle, from], [middle, to]);
    let all = points(&mut bench, low);
    assert!(all[0].1 < -5.0 && all[0].1 == all[1].1 && all[2].1 == 0.0, "{all:?}");
}

#[test]
fn the_right_button_lets_go_and_opens_no_menu() {
    let (mut bench, [low, _]) = two();
    let (from, to) = (y(&bench, 0.0), y(&bench, -6.0));
    let middle = x(&mut bench, 50);
    bench.carry([middle, from], [middle, to]);
    assert!(base(&mut bench, low) < -5.0);
    bench.button(PointerButton::Secondary, egui::pos2(middle, to), true);
    bench.button(PointerButton::Secondary, egui::pos2(middle, to), false);
    bench.let_go([middle, to]);
    assert_eq!(base(&mut bench, low), 0.0);
    assert!(bench.find(app_labels::text("timeline.close_row")).is_none());
}

#[test]
fn backspace_near_a_point_is_about_that_one_and_else_about_the_line() {
    let (mut bench, [low, _]) = two();
    give(&mut bench, low, &[(20, -12.0), (70, -12.0)]);
    let at = [x(&mut bench, 20) + 10.0, y(&bench, -12.0) - 11.0];
    bench.point(at[0], at[1]);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(points(&mut bench, low), [(20, 0.0), (70, -12.0)]);
    let (away, top) = (x(&mut bench, 45), y(&bench, 6.0));
    bench.point(away, top);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert!(points(&mut bench, low).is_empty() && base(&mut bench, low) == 0.0);
}

#[test]
fn the_menu_of_a_point_holds_and_deletes_it() {
    let (mut bench, [low, _]) = two();
    give(&mut bench, low, &[(20, 0.0), (70, -12.0)]);
    let at = [x(&mut bench, 20), y(&bench, 0.0)];
    bench.press_right(at[0], at[1]);
    bench.picture("volume_menu");
    bench.choose("command.key.hold");
    let is_held = |b: &mut Bench| b.window().desk.app.store.project().prop(&volume(low)).unwrap().keys[0].hold;
    assert!(is_held(&mut bench));
    bench.picture("volume_held");
    bench.press_right(at[0], at[1]);
    bench.choose("command.key.delete_selected");
    assert_eq!(points(&mut bench, low), [(70, -12.0)]);
    // On the line between.
    let away = x(&mut bench, 40);
    let line = y(&bench, -12.0);
    bench.press_right(away, line);
    bench.choose("menu.add_key");
    assert_eq!(points(&mut bench, low), [(40, -12.0), (70, -12.0)]);
}

#[test]
fn a_box_picks_only_the_points_inside_it() {
    let (mut bench, [low, _]) = two();
    give(&mut bench, low, &[(20, 0.0), (40, -30.0), (70, 0.0)]);
    let (left, right) = (x(&mut bench, 10), x(&mut bench, 76));
    let (top, under) = (y(&bench, 9.0), y(&bench, -10.0));
    bench.drag([left, top], [right, under]);
    assert_eq!(bench.window().desk.app.session.keys.len(), 2);
}

#[test]
fn the_edge_of_the_row_makes_it_higher_on_all_picked() {
    let (mut bench, [low, high]) = two();
    let heights = |b: &mut Bench| b.window().desk.app.session.timeline.heights.clone();
    let (at, edge) = (x(&mut bench, 50), row(&bench)[1]);
    let before = row(&bench)[0];
    bench.drag([at, edge], [at, edge - 40.0]);
    assert_eq!((heights(&mut bench).get(&low), heights(&mut bench).get(&high)), (Some(&56.0), None));
    assert_eq!(row(&bench)[0], before, "the clip stays where it is");
    bench.window().desk.run("layer.select_all");
    bench.settle();
    // From the names too.
    let edge = row(&bench)[0] + 56.0;
    bench.drag([100.0, edge], [100.0, edge - 300.0]);
    assert_eq!((heights(&mut bench).get(&low), heights(&mut bench).get(&high)), (Some(&22.0), Some(&22.0)));
    bench.picture("volume_low");
    let edge = row(&bench)[0] + 22.0;
    bench.carry([100.0, edge], [100.0, edge + 60.0]);
    assert_eq!(heights(&mut bench).get(&low), Some(&82.0));
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([100.0, edge + 60.0]);
    bench.carry([100.0, edge], [100.0, edge + 60.0]);
    bench.button(PointerButton::Secondary, egui::pos2(100.0, edge + 60.0), true);
    bench.button(PointerButton::Secondary, egui::pos2(100.0, edge + 60.0), false);
    bench.let_go([100.0, edge + 60.0]);
    assert!(bench.find(app_labels::text("timeline.close_row")).is_none());
    assert_eq!((heights(&mut bench).get(&low), heights(&mut bench).get(&high)), (Some(&22.0), Some(&22.0)));
}

#[test]
fn a_sound_alone_has_its_wave_in_the_row_and_code_decides_over_his_hand() {
    let (mut bench, film) = with_file("voice.ogg");
    let app = &mut bench.window().desk.app;
    let comp = app.comp().unwrap().clone();
    let low = comp.draw_order()[0].id;
    assert!(film.is_some() && matches!(comp.draw_order()[0].kind, app_project::LayerKind::Audio { .. }));
    app.pick([]);
    app.open_value(low, &volume(low));
    bench.settle();
    let [top, bottom] = row(&bench);
    let end = last(&mut bench);
    let (from, to) = (x(&mut bench, end / 4) as u32, x(&mut bench, end * 3 / 4) as u32);
    let bars = |bench: &mut Bench| {
        let seen = bench.picture("volume_sound");
        // Between the line and the edge, where only the wave can be.
        let y = (top + (bottom - top) * 0.3) as u32;
        let light = |x| seen.at(x, y).iter().map(|c| u32::from(*c)).sum::<u32>();
        (from..to).filter(|x| light(*x) > 160).count()
    };
    bench.until("the wave", |bench| bars(bench) > 0);
    bench.window().desk.app.write_code(&volume(low), "-6 + 6 * Math.sin(time * 3)").unwrap();
    bench.settle();
    bench.picture("volume_code");
    let steps = bench.window().desk.app.store.steps();
    let middle = x(&mut bench, end / 2);
    for volume in [2.0, -3.0, -6.0, -9.0, -12.0] {
        let at = [middle, y(&bench, volume)];
        bench.drag(at, [middle, at[1] + 20.0]);
    }
    assert_eq!(bench.window().desk.app.store.steps(), steps);
}

#[test]
fn close_to_a_point_it_is_still_the_side_he_is_on_that_goes_along() {
    let (mut bench, [low, _]) = two();
    give(&mut bench, low, &[(10, 0.0), (40, 0.0), (70, 0.0)]);
    // In until a frame is wide: a third of one is not on the point.
    let on = [x(&mut bench, 40), y(&bench, 0.0)];
    bench.point(on[0], on[1]);
    bench.wheel(8.0, Modifiers::NONE);
    let at = [on[0] - 13.0, y(&bench, 0.0)];
    let to = y(&bench, -6.0);
    bench.drag(at, [at[0], to]);
    bench.picture("volume_near");
    let all = points(&mut bench, low);
    assert!(all[0].1 < -5.0 && all[1].1 < -5.0 && all[2].1 == 0.0, "{all:?}");
}

#[test]
fn in_edit_it_is_the_one_row_that_opens_and_its_points_can_be_worked_on() {
    let (mut bench, [low, high]) = two();
    let app = &mut bench.window().desk.app;
    app.set_mode(app_commands::Mode::Edit);
    app.pick([low, high]);
    app.go_to(Frame(0));
    bench.window().desk.run("key.position");
    bench.settle();
    let sound = app_labels::text("section.sound");
    assert!(bench.find_all_left_of(sound, 280.0).is_empty());
    bench.window().desk.run("km.show_keyed");
    bench.settle();
    bench.picture("edit_volume");
    assert_eq!(bench.find_all_left_of(sound, 280.0).len(), 2);
    assert!(bench.find_left_of(app_labels::text("param.position"), 280.0).is_none());
    let (end, at) = (last(&mut bench), y(&bench, 0.0));
    let to = x(&mut bench, end / 2);
    bench.press(to, at);
    assert!(!points(&mut bench, low).is_empty(), "a click on the line sets a point");
    bench.settle();
    assert!(!bench.window().desk.app.session.keys.is_empty(), "and it stays picked");
    let app = &mut bench.window().desk.app;
    app.set_mode(app_commands::Mode::Composite);
    assert!(app.session.keys.is_empty(), "the next X is not about a point in a row that is closed");
}
