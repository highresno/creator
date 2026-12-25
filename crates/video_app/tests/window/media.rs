//! The Media panel as he sees it: hold the pictures up against `reference/pictures/media_*.png`.

use crate::bench::Bench;
use app_commands::media::Column;
use app_commands::{App, FileRequest, FilesFor, MediaPlace};
use app_project::{BinId, EntryKind, Filter, Place, Thing};
use egui::{Key, Modifiers};
use std::path::PathBuf;

/// The middle of the pictures in the first row, from the left.
const FIRST: [f32; 6] = [304.0, 486.0, 669.0, 851.0, 1034.0, 1216.0];
const ROW: f32 = 716.0;
const BIN: [f32; 2] = [100.0, 727.0];
const SEARCH: [f32; 2] = [200.0, 640.0];

/// Two comps, three films, a picture, a film on end and a sound, with the panel under the viewer.
fn with_media() -> Bench {
    let mut bench = Bench::with(&["comp.new", "comp.new"]);
    let films = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files"));
    let names = ["film_rate.mp4", "h264_groups.mov", "hevc_groups.mp4", "upright_phone.mp4", "voice.ogg"];
    let mut files: Vec<_> = names.iter().map(|n| films.join(n)).collect();
    files.push(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/red.png").into());
    bench.show_media(640.0);
    bench.window().dropped(files);
    until(&mut bench, "the files are in", |a| a.store.project().media().count() == 6);
    // Names of his own, so they stay first in the row whatever the app calls a comp.
    let comps: Vec<_> = app(&mut bench).store.project().comps().map(|c| Thing::Comp(c.id)).collect();
    for (comp, name) in comps.into_iter().zip(["Comp A", "Comp B"]) {
        app(&mut bench).store.edit("test", Place::default(), |e| e.rename(comp, name)).unwrap();
    }
    bench.settle();
    bench
}

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn until(bench: &mut Bench, what: &str, there: impl Fn(&App) -> bool) {
    bench.until(what, |bench| there(app(bench)));
}

/// The names of what is picked, in the order of the panel.
fn picked(bench: &mut Bench) -> Vec<String> {
    let app = app(bench);
    let picked = app.picked_media();
    app.media_entries().into_iter().filter(|e| picked.contains(&e.thing)).map(|e| e.name).collect()
}

fn new_bin(bench: &mut Bench) -> BinId {
    bench.window().desk.run("media.new_bin");
    bench.settle();
    bench.key(Modifiers::NONE, Key::Escape);
    app(bench).store.project().bins().last().unwrap().id
}

#[test]
fn a_click_picks_and_the_details_and_the_menu_are_about_it() {
    let mut bench = with_media();
    bench.press(FIRST[5], ROW);
    assert_eq!(picked(&mut bench), ["red.png"]);
    let seen = bench.picture("media_grid");
    let red = |[r, g, b]: [u8; 3]| r > 200 && g < 60 && b < 60;
    assert!(red(seen.at(1216, 700)) && red(seen.at(1455, 740)), "the picture itself, small and in the details");
    bench.held(Modifiers::CTRL);
    bench.press(FIRST[2], ROW);
    bench.held(Modifiers::NONE);
    assert_eq!(picked(&mut bench), ["film_rate.mp4", "red.png"]);
    bench.press_right(FIRST[2], ROW);
    bench.picture("media_menu");
    assert_eq!(picked(&mut bench).len(), 2, "the menu is about both");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.press(1150.0, 840.0);
    assert!(picked(&mut bench).is_empty());
    bench.press_right(1000.0, 840.0);
    bench.picture("media_empty_menu");
}

#[test]
fn media_are_dragged_into_a_bin_and_become_a_comp() {
    let mut bench = with_media();
    let bin = new_bin(&mut bench);
    bench.held(Modifiers::SHIFT);
    bench.press(FIRST[2], ROW);
    bench.held(Modifiers::NONE);
    bench.press(FIRST[2], ROW);
    bench.held(Modifiers::SHIFT);
    bench.press(FIRST[4], ROW);
    bench.held(Modifiers::NONE);
    assert_eq!(picked(&mut bench).len(), 3);
    bench.carry([FIRST[3], ROW], BIN);
    bench.picture("media_carried");
    bench.let_go(BIN);
    let in_bin = |a: &App| a.media_entries().iter().filter(|e| e.filing.bin == Some(bin)).count();
    assert_eq!(in_bin(app(&mut bench)), 3, "all that were picked went along");
    bench.window().desk.run("edit.undo");
    assert_eq!(in_bin(app(&mut bench)), 0, "in one step");
    // Esc on the way puts them back.
    bench.carry([FIRST[3], ROW], BIN);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go(BIN);
    assert_eq!(in_bin(app(&mut bench)), 0);
    bench.press(FIRST[5], ROW);
    bench.drag([FIRST[5], ROW], [1271.0, 871.0]);
    let app = app(&mut bench);
    assert_eq!(app.store.project().comps().count(), 3);
    assert_eq!(app.comp().map(|c| c.layers().count()), Some(1), "the new comp shows the picture");
}

#[test]
fn a_filter_is_picked_in_the_search_field_and_saved_as_a_smart_bin() {
    let mut bench = with_media();
    bench.press(SEARCH[0], SEARCH[1]);
    let word = app_labels::text("filter.kind").split(' ').next_back().unwrap();
    bench.write(word);
    bench.picture("media_offers");
    // The first is video.
    bench.press(110.0, 675.0);
    let rule = app(&mut bench).session.media.rule.clone();
    assert_eq!((rule.words.as_str(), rule.filters.as_slice()), ("", &[Filter::Kind(EntryKind::Video)][..]));
    bench.write("groups");
    bench.picture("media_chip");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.window().desk.run("media.save_smart_bin");
    bench.settle();
    bench.key(Modifiers::NONE, Key::Escape);
    let app = app(&mut bench);
    let smart = app.store.project().smart_bins().next().unwrap();
    assert_eq!(smart.rule.filters, rule.filters);
    assert_eq!(app.media_places(), [MediaPlace::SmartBin(smart.id)]);
    assert_eq!(app.found_media(&app.media_entries()).len(), 2);
}

#[test]
fn the_wheel_with_ctrl_makes_them_smaller_and_then_a_list() {
    let mut bench = with_media();
    bench.point(FIRST[2], ROW);
    let tile = app(&mut bench).session.media.view.tile;
    bench.wheel(-1.0, Modifiers::CTRL);
    assert!(app(&mut bench).session.media.view.tile < tile);
    for _ in 0..8 {
        bench.wheel(-1.0, Modifiers::CTRL);
    }
    assert!(app(&mut bench).session.media.view.list);
    // The first is on top again.
    bench.wheel(20.0, Modifiers::NONE);
    bench.press(400.0, 691.0);
    assert_eq!(picked(&mut bench), ["Comp A"]);
    bench.picture("media_list");
    // The head of a column sorts, and sorts the other way. Alone it stands to the left whatever it is called.
    app(&mut bench).session.media.view.columns = vec![Column::Name];
    bench.settle();
    bench.press(240.0, 667.0);
    assert!(app(&mut bench).session.media.view.down);
    bench.press_right(240.0, 667.0);
    bench.picture("media_columns");
    bench.key(Modifiers::NONE, Key::Escape);
    bench.wheel(1.0, Modifiers::CTRL);
    assert!(!app(&mut bench).session.media.view.list);
}

#[test]
fn a_name_is_typed_where_it_stands() {
    let mut bench = with_media();
    new_bin(&mut bench);
    for (at, name) in [([200.0 + 30.0, 777.0], "Titles"), ([70.0, 727.0], "Shoot")] {
        bench.press_twice(at[0], at[1]);
        bench.write(name);
        bench.key(Modifiers::NONE, Key::Enter);
    }
    let project = app(&mut bench).store.project().clone();
    let names = |t| app_labels::thing(&project, t);
    assert_eq!(project.comps().next().map(|c| names(Thing::Comp(c.id))), Some("Titles".to_owned()));
    assert_eq!(project.bins().next().map(|b| names(Thing::Bin(b.id))), Some("Shoot".to_owned()));
}

#[test]
fn the_columns_beside_are_pulled_wider_and_closed() {
    let mut bench = with_media();
    bench.press(FIRST[2], ROW);
    bench.drag([1315.0, 800.0], [1100.0, 800.0]);
    let wide = app(&mut bench).session.media.view.details_width;
    assert!(wide > 400.0, "{wide}");
    // Esc puts it back, and what is pulled shut is as wide as before when it opens again.
    bench.carry([204.0, 850.0], [300.0, 850.0]);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([300.0, 850.0]);
    assert_eq!(app(&mut bench).session.media.view.bins_width, 200.0);
    bench.drag([204.0, 850.0], [20.0, 850.0]);
    let view = &app(&mut bench).session.media.view;
    assert_eq!((view.bins, view.bins_width), (false, 200.0));
    // Everything about a film, in a panel that is high enough for it.
    let edge = 624.0;
    bench.drag([600.0, edge], [600.0, edge - 420.0]);
    bench.picture("media_details");
}

#[test]
fn media_let_go_on_the_viewer_become_layers_on_top_from_the_playhead() {
    let mut bench = with_media();
    let comp = app(&mut bench).store.project().comps().next().unwrap().id;
    app(&mut bench).open_comp(comp);
    app(&mut bench).go_to(app_time::Frame(20));
    bench.settle();
    let layers = |bench: &mut Bench| -> Vec<(i64, bool)> {
        let app = app(bench);
        let picked = app.session.picked.clone();
        app.comp().unwrap().layers().map(|l| (l.span.start.0, picked.contains(&l.id))).collect()
    };
    bench.carry([FIRST[0], ROW], [600.0, 300.0]);
    bench.picture("viewer_media_over");
    bench.let_go([600.0, 300.0]);
    assert!(layers(&mut bench).is_empty(), "the comp itself does not go in");
    for n in [1, 2] {
        bench.drag([FIRST[1 + n], ROW], [600.0, 300.0]);
        let now = layers(&mut bench);
        assert_eq!(now.len(), n);
        assert!(now.iter().all(|(start, _)| *start == 20), "{now:?}");
        assert_eq!(now.iter().filter(|(_, picked)| *picked).count(), 1);
    }
    let tracks: std::collections::BTreeSet<_> = app(&mut bench).comp().unwrap().layers().map(|l| l.track).collect();
    assert_eq!(tracks.len(), 2, "each on a track of its own");
    bench.picture("viewer_media_dropped");
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(layers(&mut bench).len(), 1, "one step");
}

#[test]
fn a_comp_shows_what_is_in_it() {
    let mut bench = with_media();
    let before = bench.picture("media_comps_empty").at(FIRST[1] as u32, ROW as u32);
    bench.window().desk.run("layer.new_solid");
    let now = |bench: &mut Bench| bench.picture("media_comps").at(FIRST[1] as u32, ROW as u32);
    bench.until("it has a picture", |bench| now(bench) != before);
    assert_eq!(now(&mut bench), [255, 255, 255]);
}

#[test]
fn a_sound_shows_its_waveform() {
    let mut bench = with_media();
    let voice = [486.0, 846.0];
    let bars = |bench: &mut Bench| {
        let seen = bench.picture("media_waveform");
        (0..90).filter(|x| seen.at(voice[0] as u32 - 45 + x, voice[1] as u32)[0] > 100).count()
    };
    bench.until("the bars", |bench| (25..35).contains(&bars(bench)));
}

#[test]
fn the_search_over_media_begins_with_what_is_done_there() {
    let mut bench = with_media();
    // As he may have it from before: nothing of Media among what is pinned.
    let media = Some(app_commands::keys::Panel::Media);
    for id in ["media.new_bin", "file.import", "media.list", "media.new_comp"] {
        app(&mut bench).habits.pin_or_unpin(media, id);
    }
    bench.press(FIRST[2], ROW);
    bench.key(Modifiers::CTRL, Key::Space);
    bench.picture("media_search_first");
    let own = bench.find(app_labels::text("command.media.new_bin")).expect("it can be done here");
    let keys = bench.find(app_labels::text("command.app.keys")).unwrap();
    assert!(own.y > keys.y, "what he pinned comes first");
    assert!(bench.find(app_labels::text("effect.gaussian_blur")).is_none_or(|e| e.y > own.y));
}

#[test]
fn a_box_from_empty_ground_picks_what_it_touches() {
    let mut bench = with_media();
    // From the free ground under the row, over the third and the fourth.
    bench.carry([700.0, 850.0], [820.0, ROW]);
    bench.picture("media_box");
    bench.let_go([820.0, ROW]);
    let two = picked(&mut bench);
    assert_eq!(two.len(), 2);
    // With Ctrl held another box adds to them.
    bench.held(Modifiers::CTRL);
    bench.drag([FIRST[4], 850.0], [FIRST[4] + 20.0, ROW]);
    bench.held(Modifiers::NONE);
    assert_eq!(picked(&mut bench).len(), 3);
    // Esc in the middle of one puts back what was picked.
    bench.carry([1200.0, 850.0], [300.0, ROW]);
    assert_eq!(picked(&mut bench).len(), 8);
    bench.key(Modifiers::NONE, Key::Escape);
    bench.let_go([300.0, ROW]);
    assert_eq!(picked(&mut bench).len(), 3);
}

#[test]
fn ctrl_a_picks_all_that_is_shown_and_in_the_search_field_the_words() {
    let mut bench = with_media();
    bench.point(1150.0, 840.0);
    bench.key(Modifiers::CTRL, Key::A);
    assert_eq!(picked(&mut bench).len(), 8);
    bench.picture("media_all");
    bench.press(1150.0, 840.0);
    assert!(picked(&mut bench).is_empty());
    bench.press(SEARCH[0], SEARCH[1]);
    bench.write("groups");
    // As the window says it: a field looks for the one, and the keys of the app for the other.
    bench.key(Modifiers::CTRL | Modifiers::COMMAND, Key::A);
    assert!(picked(&mut bench).is_empty(), "he is writing");
    bench.write("mp4");
    assert_eq!(app(&mut bench).session.media.rule.words, "mp4", "the words were picked, so these took their place");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.window().desk.run("media.list");
    bench.settle();
    bench.point(1150.0, 840.0);
    bench.key(Modifiers::CTRL, Key::A);
    assert_eq!(picked(&mut bench), ["film_rate.mp4", "hevc_groups.mp4", "upright_phone.mp4"]);
    bench.picture("media_all_found");
}

#[test]
fn twice_on_empty_ground_asks_for_files() {
    let mut bench = with_media();
    let bin = new_bin(&mut bench);
    let import = |bin| [FileRequest::Choose(FilesFor::Import(bin))];
    assert_eq!(bench.asked_by_two_presses(1000.0, 840.0), import(None));
    assert_eq!(bench.asked_by_two_presses(FIRST[2], ROW), [], "that is a film");
    bench.window().desk.run("media.list");
    bench.settle();
    assert_eq!(bench.asked_by_two_presses(FIRST[2], ROW), [], "and a row of the list");
    app(&mut bench).pick_place(MediaPlace::Bin(bin), false);
    bench.settle();
    assert_eq!(bench.asked_by_two_presses(700.0, 760.0), import(Some(bin)), "into the bin he looks in, which is empty");
}
