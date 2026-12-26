//! Grade in the window: pulling at the histogram, the wheels and the mixer, taking colours from the picture, and sections
//! that fold, go back and are switched off.

use crate::bench::{Bench, Seen};
use app_commands::App;
use app_project::{Address, Family, ItemId, Thing, Value};
use egui::{Key, Modifiers, PointerButton, Pos2, pos2, vec2};

/// Where the picture is in the viewer, and where the histogram is.
const PICTURE: [f32; 4] = [176.0, 101.0, 864.0, 486.0];
const HISTOGRAM: [f32; 4] = [1401.0, 161.0, 178.0, 112.0];

fn within([left, top, wide, high]: [f32; 4], x: f32, y: f32) -> [f32; 2] {
    [left + wide * x, top + high * y]
}

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

/// Four fields: what should be grey but is blue, orange, all white and all black.
fn graded() -> (Bench, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fields.png");
    let field = |x: u32, y: u32| match (x < 320, y < 180) {
        (true, true) => image::Rgb([110, 125, 150]),
        (false, true) => image::Rgb([200, 110, 40]),
        (true, false) => image::Rgb([255, 255, 255]),
        (false, false) => image::Rgb([0, 0, 0]),
    };
    image::RgbImage::from_fn(640, 360, field).save(&path).unwrap();
    let mut bench = Bench::open();
    bench.window().dropped(vec![path]);
    bench.until("the picture is in", |bench| app(bench).store.project().media().count() == 1);
    let media = app(&mut bench).store.project().media().next().unwrap().id;
    app(&mut bench).session.media.pick([Thing::Media(media)]);
    for command in ["media.new_comp", "layer.select_all", "effect.grade"] {
        bench.window().desk.run(command);
        bench.settle();
    }
    (bench, folder)
}

fn effects(bench: &mut Bench) -> Vec<ItemId> {
    app(bench).selected().iter().map(|l| l.items.of(Family::Effect)[0].id).collect()
}

fn value(bench: &mut Bench, key: &str) -> Value {
    let at = Address::new(Thing::Item(effects(bench)[0]), key);
    app(bench).value_now(&at).unwrap()
}

/// Has it a key on this frame?
fn has_key(bench: &mut Bench, key: &str) -> Option<bool> {
    let at = Address::new(Thing::Item(effects(bench)[0]), key);
    app(bench).has_key_here(&at)
}

fn number(bench: &mut Bench, key: &str) -> f64 {
    value(bench, key).numbers()[0]
}

/// Where these words stand in Properties.
fn word(bench: &Bench, label: &str) -> Pos2 {
    let all = bench.find_all_left_of(app_labels::text(label), 1600.0);
    all.into_iter().find(|p| p.x > 1390.0 && p.y < 620.0).unwrap_or_else(|| panic!("{label} is not there"))
}

fn press(bench: &mut Bench, at: Pos2) {
    bench.press(at.x, at.y);
    bench.settle();
}

fn fold(bench: &mut Bench, sections: &[&str]) {
    for section in sections {
        let at = word(bench, &format!("section.{section}"));
        press(bench, at);
    }
}

fn seen(bench: &mut Bench, name: &str, [x, y]: [f32; 2]) -> [u8; 3] {
    let picture: Seen = bench.picture(name);
    picture.at(x as u32, y as u32)
}

const BLUE: [f32; 2] = [0.2, 0.25];
const ORANGE: [f32; 2] = [0.8, 0.25];

fn in_picture([x, y]: [f32; 2]) -> [f32; 2] {
    within(PICTURE, x, y)
}

#[test]
fn he_pulls_at_the_part_of_the_histogram_he_wants_to_move() {
    let (mut bench, _folder) = graded();
    let [x, y] = within(HISTOGRAM, 0.5, 0.5);
    let before = seen(&mut bench, "grade_new", in_picture(ORANGE));
    bench.carry([x, y], [x + 40.0, y]);
    let after = seen(&mut bench, "grade_histogram", in_picture(ORANGE));
    bench.let_go([x + 40.0, y]);
    assert!(number(&mut bench, "exposure") > 0.3 && after[1] > before[1], "{before:?} became {after:?}");
    for (part, key) in
        [(0.05, "grade_blacks"), (0.2, "grade_shadows"), (0.8, "grade_highlights"), (0.95, "grade_whites")]
    {
        let [x, y] = within(HISTOGRAM, part, 0.5);
        bench.drag([x, y], [x + 20.0, y]);
        assert!(number(&mut bench, key) > 5.0, "{key}");
        bench.point(x, y);
        bench.key(Modifiers::NONE, Key::Backspace);
        assert_eq!(number(&mut bench, key), 0.0, "{key}");
    }
}

#[test]
fn a_corner_shows_where_the_picture_has_lost_something() {
    let (mut bench, _folder) = graded();
    let (white, black) = (in_picture([0.2, 0.8]), in_picture([0.8, 0.8]));
    let under = HISTOGRAM[1] + HISTOGRAM[3] + 10.0;
    bench.press(HISTOGRAM[0] + HISTOGRAM[2] - 10.0, under);
    let [r, g, _] = seen(&mut bench, "grade_lost_white", white);
    assert!(r > 200 && g < 90, "the white is marked: {r} {g}");
    assert_eq!(bench.picture("grade_lost_white").at(black[0] as u32, black[1] as u32), [0; 3]);
    bench.press(HISTOGRAM[0] + 10.0, under);
    let [r, _, b] = seen(&mut bench, "grade_lost", black);
    assert!(b > 150 && r < 120, "the black is marked: {r} {b}");
}

#[test]
fn a_wheel_gives_a_colour_and_its_ring_turns_only_the_hue() {
    let (mut bench, _folder) = graded();
    fold(&mut bench, &["light", "color"]);
    let middle = word(&bench, "grade.midtones") + vec2(0.0, 10.0 + 2.0 + 40.0);
    let tint = |bench: &mut Bench| value(bench, "wheel_midtones").pair().unwrap();
    bench.drag([middle.x, middle.y], [middle.x + 16.0, middle.y]);
    let [x, y] = tint(&mut bench);
    assert!(x > 35.0 && x < 65.0 && y.abs() < 8.0, "{x} {y}");
    bench.picture("grade_wheel");
    // The ring, straight up.
    bench.drag([middle.x + 26.0, middle.y - 26.0], [middle.x, middle.y - 37.0]);
    let [up_x, up_y] = tint(&mut bench);
    assert!((up_x.hypot(up_y) - x.hypot(y)).abs() < 1.0 && up_y > 5.0 * up_x.abs(), "{up_x} {up_y}");
    bench.picture("grade_ring");
    bench.point(middle.x, middle.y);
    bench.key(Modifiers::NONE, Key::I);
    assert_eq!(has_key(&mut bench, "wheel_midtones"), Some(true));
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(tint(&mut bench), [0.0; 2]);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(tint(&mut bench), [up_x, up_y]);
}

#[test]
fn up_on_a_colour_in_the_picture_changes_that_colour_only() {
    let (mut bench, _folder) = graded();
    fold(&mut bench, &["light", "color", "mixer"]);
    bench.picture("grade_mixer");
    let row = word(&bench, "section.mixer").y + 14.0 + 3.0 + 16.0;
    // The last of three that share the room evenly.
    bench.press(HISTOGRAM[0] + 126.0, row);
    bench.press(HISTOGRAM[0] + HISTOGRAM[2] - 12.0, row);
    bench.settle();
    let (orange, blue) = (in_picture(ORANGE), in_picture(BLUE));
    bench.point(orange[0], orange[1]);
    let before = bench.picture("grade_pull_begins");
    let [x, y] = orange;
    bench.carry(orange, [x, y - 80.0]);
    let after = bench.picture("grade_pull");
    bench.let_go([x, y - 80.0]);
    bench.picture("grade_pulled");
    assert!(number(&mut bench, "mix_luminance_orange") > 20.0);
    assert_eq!((number(&mut bench, "mix_luminance_blue"), number(&mut bench, "mix_hue_orange")), (0.0, 0.0));
    let of = |seen: &Seen, [x, y]: [f32; 2]| seen.at(x as u32, y as u32);
    assert!(of(&after, orange)[1] > of(&before, orange)[1]);
    assert_eq!(of(&after, blue), of(&before, blue));
    // The layer was not moved, and it is one step.
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(number(&mut bench, "mix_luminance_orange"), 0.0);
    // The right button takes back what he is doing, and then puts the tool away.
    bench.carry(orange, [x, y - 40.0]);
    bench.button(PointerButton::Secondary, pos2(x, y - 40.0), true);
    bench.button(PointerButton::Secondary, pos2(x, y - 40.0), false);
    bench.let_go([x, y - 40.0]);
    assert_eq!(number(&mut bench, "mix_luminance_orange"), 0.0);
    assert!(bench.window().desk.grading.tool.is_some());
    bench.press_right(x, y);
    assert!(bench.window().desk.grading.tool.is_none());
}

#[test]
fn what_he_points_at_becomes_grey_and_haze_gets_its_colour_from_the_picture() {
    let (mut bench, _folder) = graded();
    fold(&mut bench, &["light"]);
    let words = word(&bench, "param.temperature");
    // The button stands after its name, however long that is.
    let mut x = HISTOGRAM[0];
    while bench.window().desk.grading.tool.is_none() {
        x += 8.0;
        assert!(x < HISTOGRAM[0] + 110.0, "there is no pipette");
        bench.press(x, words.y);
    }
    bench.settle();
    let blue = in_picture(BLUE);
    bench.point(blue[0], blue[1]);
    bench.picture("grade_pipette");
    press(&mut bench, blue.into());
    let [r, g, b] = seen(&mut bench, "grade_grey", blue);
    assert!(r.abs_diff(g) < 4 && g.abs_diff(b) < 4, "{r} {g} {b}");
    assert!(number(&mut bench, "temperature") > 20.0 && bench.window().desk.grading.tool.is_none());
    fold(&mut bench, &["color", "wheels", "detail"]);
    // The fourth row, beside its colour.
    let line = word(&bench, "section.detail");
    bench.press(HISTOGRAM[0] + HISTOGRAM[2] - 42.0, line.y + 4.0 * 34.0 - 3.0);
    bench.settle();
    let orange = in_picture(ORANGE);
    press(&mut bench, orange.into());
    let Value::Color([r, _, b, _]) = value(&mut bench, "haze_color") else { panic!("not a colour") };
    assert!((r - 200.0 / 255.0).abs() < 0.02 && (b - 40.0 / 255.0).abs() < 0.02, "{r} {b}");
    bench.picture("grade_haze");
}

#[test]
fn a_section_is_closed_switched_off_and_put_back_as_one() {
    let (mut bench, _folder) = graded();
    let effect = effects(&mut bench)[0];
    let exposure = Address::new(Thing::Item(effect), "exposure");
    app(&mut bench).set_value(&exposure, |_| Value::Number(1.0)).unwrap();
    let line = word(&bench, "section.light");
    let lit = seen(&mut bench, "grade_lit", in_picture(ORANGE));
    bench.press(HISTOGRAM[0] + HISTOGRAM[2] - 16.0, line.y);
    let off = seen(&mut bench, "grade_section_off", in_picture(ORANGE));
    assert!(off[1] < lit[1], "{lit:?} {off:?}");
    bench.press(HISTOGRAM[0] + HISTOGRAM[2] - 16.0, line.y);
    bench.point(line.x, line.y);
    bench.key(Modifiers::NONE, Key::Backspace);
    assert_eq!(number(&mut bench, "exposure"), 0.0);
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(number(&mut bench, "exposure"), 1.0);
    bench.press_right(line.x, line.y);
    bench.picture("grade_section_menu");
    bench.choose("menu.reset");
    assert_eq!(number(&mut bench, "exposure"), 0.0);
}

#[test]
fn a_wheel_opens_from_its_row_in_the_timeline_and_three_layers_follow() {
    let new = "layer.new_solid";
    let mut bench = Bench::with(&[new, new, new, "layer.select_all", "effect.grade"]);
    assert_eq!(effects(&mut bench).len(), 3);
    let [x, y] = within(HISTOGRAM, 0.5, 0.5);
    bench.drag([x, y], [x + 40.0, y]);
    for effect in effects(&mut bench) {
        let at = Address::new(Thing::Item(effect), "exposure");
        assert!(app(&mut bench).value_now(&at).unwrap().numbers()[0] > 0.3);
    }
    let layer = app(&mut bench).selected()[0].id;
    let wheel = Address::new(Thing::Item(effects(&mut bench)[0]), "wheel_midtones");
    app(&mut bench).open_value(layer, &wheel);
    bench.settle();
    let row = bench.find_left_of(app_labels::text("param.wheel_midtones"), 300.0).unwrap();
    bench.press(168.0, row.y);
    bench.settle();
    bench.picture("grade_unfolded");
    // The wheel stands over its row, 240 wide, as the window ends under it.
    let middle = pos2(257.0, row.y - 109.0);
    bench.drag([middle.x, middle.y], [middle.x, middle.y - 37.0]);
    bench.picture("grade_three");
    for effect in effects(&mut bench) {
        let at = Address::new(Thing::Item(effect), "wheel_midtones");
        let [x, y] = app(&mut bench).value_now(&at).unwrap().pair().unwrap();
        assert!(x.abs() < 8.0 && y > 40.0, "{x} {y}");
    }
}
