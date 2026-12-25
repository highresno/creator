//! Rows of the small menus, pressed with three things there and the middle one picked: the row must do what it says, and
//! only to that one.

use crate::bench::Bench;
use app_commands::Column;
use app_commands::value_search::SavedSearch;
use app_project::Thing;
use egui::{Key, Modifiers, pos2};

/// Where the menu of a thing is asked for, and a row in it is pressed.
fn choose(bench: &mut Bench, at: [f32; 2], label: &str) {
    bench.press_right(at[0], at[1]);
    bench.choose(label);
}

fn there(bench: &Bench, words: &str) -> [f32; 2] {
    let at = bench.find(words).unwrap_or_else(|| panic!("{words} is not on the screen"));
    [at.x, at.y]
}

const SEARCHES: [&str; 3] = ["opacity", "rotation", "scale"];

/// Three saved searches in the head of the timeline.
fn searches() -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    app.searches = SEARCHES
        .map(|word| SavedSearch { name: Some(word.to_owned()), wanted: Vec::new(), typed: word.to_owned() })
        .to_vec();
    bench.settle();
    bench
}

fn named(bench: &mut Bench) -> Vec<String> {
    bench.window().desk.app.searches.iter().map(SavedSearch::title).collect()
}

#[test]
fn the_saved_search_he_deletes_is_the_one_that_goes() {
    let mut bench = searches();
    let middle = there(&bench, SEARCHES[1]);
    choose(&mut bench, middle, "timeline.delete_search");
    assert_eq!(named(&mut bench), [SEARCHES[0], SEARCHES[2]]);
}

#[test]
fn two_presses_on_a_saved_search_name_it_and_open_nothing() {
    let mut bench = searches();
    let middle = there(&bench, SEARCHES[1]);
    let rows = bench.window().desk.app.session.timeline.rows.clone();
    bench.press_twice(middle[0], middle[1]);
    assert_eq!(bench.window().desk.app.session.timeline.rows, rows);
    bench.write("Mine");
    bench.key(Modifiers::NONE, Key::Enter);
    assert_eq!(named(&mut bench), [SEARCHES[0], "Mine", SEARCHES[2]]);
}

#[test]
fn one_column_is_hidden_and_the_others_stay() {
    let mut bench = Bench::with(&["comp.new", "comp.new", "comp.new"]);
    bench.window().desk.app.session.media.view.list = true;
    bench.show_media(640.0);
    let before = bench.window().desk.app.session.media.view.shown_columns();
    let hidden = *before.iter().filter(|c| **c != Column::Name).nth(1).unwrap();
    let head = there(&bench, app_labels::of("media_column", before[0].code()));
    choose(&mut bench, head, &format!("media_column.{}", hidden.code()));
    let after = bench.window().desk.app.session.media.view.shown_columns();
    let wanted: Vec<_> = before.into_iter().filter(|c| *c != hidden).collect();
    assert_eq!(after, wanted);
}

#[test]
fn a_favourite_is_the_one_he_picked_and_the_row_then_says_the_opposite() {
    let mut bench = Bench::with(&["comp.new", "comp.new", "comp.new"]);
    bench.show_media(640.0);
    let comps: Vec<_> = bench.window().desk.app.media_entries().into_iter().map(|e| e.thing).collect();
    let favourites = |bench: &mut Bench| -> Vec<Thing> {
        bench.window().desk.app.media_entries().into_iter().filter(|e| e.filing.favorite).map(|e| e.thing).collect()
    };
    let middle = [486.0, 716.0];
    choose(&mut bench, middle, "media.favorite");
    assert_eq!(favourites(&mut bench), [comps[1]]);
    choose(&mut bench, middle, "media.no_favorite");
    assert!(favourites(&mut bench).is_empty());
}

#[test]
fn the_menu_of_a_saved_colour_is_about_that_colour() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.press(1565.0, 237.0);
    let colors = |bench: &mut Bench| -> Vec<_> {
        bench.window().desk.app.shelf.swatches().iter().map(|s| s.color.map(|n| (n * 255.0).round())).collect()
    };
    let before = colors(&mut bench);
    let third = [SWATCHES[0] + 2.0 * SWATCHES[2], SWATCHES[1]];
    choose(&mut bench, third, "picker.replace");
    let mut wanted = before.clone();
    wanted[2] = [255.0; 4];
    assert_eq!(colors(&mut bench), wanted);
    choose(&mut bench, third, "picker.delete_swatch");
    wanted.remove(2);
    assert_eq!(colors(&mut bench), wanted);
}

/// The first saved colour, and how far it is to the next.
const SWATCHES: [f32; 3] = [1294.0, 545.0, 25.0];

#[test]
fn a_viewer_on_a_screen_at_150_percent_follows_the_pointer() {
    let mut bench = Bench::open_as(None, 1.5);
    bench.window().desk.run("layer.new_solid");
    bench.settle();
    let handle = |bench: &mut Bench| {
        let seen = bench.picture("viewer_150");
        // The left edge of the white layer in the middle row, in pixels of the screen.
        (0..1800).find(|x| seen.at(*x, 480).iter().all(|n| *n > 235)).unwrap() as f32 / 1.5
    };
    let before = handle(&mut bench);
    let at = pos2(500.0, 320.0);
    bench.button(egui::PointerButton::Middle, at, true);
    bench.point(at.x + 60.0, at.y);
    bench.button(egui::PointerButton::Middle, pos2(at.x + 60.0, at.y), false);
    let after = handle(&mut bench);
    assert!((after - before - 60.0).abs() < 2.0, "{before} to {after}");
}

#[test]
fn a_short_clip_can_be_moved_and_two_slow_presses_are_not_a_double_one() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let app = &mut bench.window().desk.app;
    let layer = app.session.active.unwrap();
    let span = |start: i64, end: i64| app_project::Span { start: app_time::Frame(start), end: app_time::Frame(end) };
    app.store.edit("test", app.place(), |e| e.layer(layer).map(|l| l.span = span(100, 103))).unwrap();
    bench.settle();
    // Three frames are some 15 points on the screen.
    let x = |frame: f32| 309.0 + frame * 1262.0 / 250.0;
    let is = |bench: &mut Bench| bench.window().desk.app.store.project().layer(layer).unwrap().span;
    bench.drag([x(101.5), 791.0], [x(121.5), 791.0]);
    assert_eq!(is(&mut bench), span(120, 123));
    for _ in 0..2 {
        bench.press(x(121.5), 791.0);
        (0..12).for_each(|_| bench.harness.step());
    }
    assert!(bench.window().desk.app.session.timeline.rows.is_empty(), "nothing opened");
}

#[test]
fn a_time_he_types_as_the_end_is_the_first_frame_that_is_not_there() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let end = |bench: &mut Bench| bench.window().desk.app.comp().unwrap().range.end.0;
    for (typed, wanted) in [("4s", 100), ("00:00:03:00", 75), ("49", 50)] {
        bench.press(1472.0, 640.0);
        bench.write(typed);
        bench.key(Modifiers::NONE, Key::Enter);
        assert_eq!(end(&mut bench), wanted, "{typed}");
    }
}

#[test]
fn a_picture_that_is_changed_and_read_again_is_seen_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.jpg");
    let write = |color: [u8; 3]| image::RgbImage::from_pixel(64, 36, image::Rgb(color)).save(&path).unwrap();
    write([255, 0, 0]);
    let mut bench = Bench::with(&[]);
    bench.window().dropped(vec![path.clone()]);
    bench.until("it is in", |bench| bench.window().desk.app.store.project().media().count() == 1);
    let media = Thing::Media(bench.window().desk.app.store.project().media().next().unwrap().id);
    bench.window().desk.app.session.media.pick([media]);
    bench.window().desk.run("media.new_comp");
    let middle = |bench: &mut Bench| bench.picture("viewer_reload").at(608, 345);
    bench.until("it is red", |bench| {
        let [r, g, _] = middle(bench);
        r > 150 && g < 100
    });
    write([0, 0, 255]);
    bench.window().desk.app.session.media.pick([media]);
    bench.window().desk.run("media.reload");
    bench.until("it is blue", |bench| {
        let [r, _, b] = middle(bench);
        b > 150 && r < 100
    });
}
