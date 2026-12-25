//! The Media panel without its window: searching, smart bins, picking and what happens to the project.

#![cfg(test)]

use app_commands::{App, FilesFor, MediaPlace, Pick, Registry, ViewRequest};
use app_labels::media as words;
use app_project::{
    BinId, EntryKind, FileAbout, Filter, LayerKind, MediaFacts, MediaKind, NewMedia, Place, Resolution, Rule, Thing,
    Value,
};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;
use std::path::PathBuf;

struct Panel {
    app: App,
    registry: Registry,
}

/// A name, what it is, its size, its rate and its length in seconds.
type File = (&'static str, MediaKind, [u32; 2], Option<Fps>, f64);

const FILES: [File; 5] = [
    ("Sea wide.mov", MediaKind::Video, [3840, 2160], Some(Fps::FPS_25), 12.0),
    ("Sea phone.mov", MediaKind::Video, [1080, 1920], Some(Fps::FPS_25), 4.0),
    ("Boat 10.png", MediaKind::Image, [2000, 1000], None, 0.0),
    ("Boat 2.png", MediaKind::Image, [1920, 1080], None, 0.0),
    ("Waves.wav", MediaKind::Audio, [0, 0], None, 90.0),
];

impl Panel {
    fn new() -> Self {
        let mut app = App::default();
        let file = |(path, kind, size, fps, seconds): File| {
            let facts = MediaFacts { kind, size, fps, seconds, has_sound: kind != MediaKind::Image };
            let about = FileAbout { format: "prores".into(), ..FileAbout::default() };
            NewMedia { path: format!("D:\\Shoot\\{path}"), facts, about, color_profile: None }
        };
        let files = FILES.map(file).to_vec();
        app.store.edit("import", Place::default(), |e| Ok(e.add_files(files, None, 0))).unwrap();
        Self { app, registry: Registry::default() }
    }
    fn run(&mut self, command: &str) {
        self.registry.run(command, &mut self.app).unwrap_or_else(|e| panic!("{command}: {e:?}"));
    }
    fn grey(&self, command: &str) -> Option<&'static str> {
        self.registry.why_not(command, &self.app).map(|r| r.0)
    }
    /// The names on screen, in order.
    fn shown(&self) -> Vec<String> {
        self.app.found_media(&self.app.media_entries()).into_iter().map(|e| e.name).collect()
    }
    fn search(&mut self, words: &str, filters: &[Filter]) -> Vec<String> {
        self.app.session.media.rule = Rule { words: words.into(), filters: filters.to_vec() };
        self.shown()
    }
    fn thing(&self, name: &str) -> Thing {
        self.app.media_entries().into_iter().find(|e| e.name == name).unwrap().thing
    }
    fn pick(&mut self, names: &[&str]) {
        let things: Vec<_> = names.iter().map(|n| self.thing(n)).collect();
        self.app.session.media.pick(things);
    }
    fn bin(&mut self, parent: Option<BinId>) -> BinId {
        self.app.new_bin(parent).unwrap();
        self.app.store.project().bins().last().unwrap().id
    }
}

/// What he would type to find what has this name.
fn last_word(key: &str) -> String {
    app_labels::text(key).split(' ').next_back().unwrap().to_lowercase()
}

#[test]
fn typed_words_are_words_and_every_one_must_be_found() {
    let mut p = Panel::new();
    assert_eq!(p.search("sea", &[]), ["Sea phone.mov", "Sea wide.mov"]);
    assert_eq!(p.search("mov+WIDE", &[]), ["Sea wide.mov"]);
    assert_eq!(p.search("3840x21", &[]), ["Sea wide.mov"], "the size, with an x that is on the keyboard");
    let format = last_word("media_format.prores");
    assert_eq!(p.search(&format!("{format} boat"), &[]), ["Boat 2.png", "Boat 10.png"], "numbers are read as numbers");
    let still = last_word("media_kind.image");
    assert_eq!(p.search(&still, &[]).len(), 2, "what it is can be typed as well");
}

#[test]
fn filters_about_one_thing_add_up_and_about_two_things_narrow_down() {
    let mut p = Panel::new();
    let (video, image) = (Filter::Kind(EntryKind::Video), Filter::Kind(EntryKind::Image));
    assert_eq!(p.search("", &[video.clone(), image.clone()]).len(), 4);
    assert_eq!(p.search("", &[video.clone(), image, Filter::Upright]), ["Sea phone.mov"]);
    assert_eq!(p.search("wide", &[video, Filter::Resolution(Resolution::Uhd)]), ["Sea wide.mov"]);
    let between = [Filter::LongerThan(5.0), Filter::ShorterThan(20.0)];
    assert_eq!(p.search("", &between), ["Sea wide.mov"], "longer and shorter are two things");
}

#[test]
fn a_word_only_offers_filters_and_never_becomes_one() {
    let mut p = Panel::new();
    let bin = p.bin(None);
    let entries = p.app.media_entries();
    let meant = |word: &str| p.app.media_search().meant_by(word, &entries);
    let kind = last_word("filter.kind");
    assert_eq!(meant(&kind), EntryKind::ALL.map(Filter::Kind), "the name of the filter offers all it can be");
    assert_eq!(meant(">30s"), [Filter::LongerThan(30.0)]);
    assert_eq!(meant("<2m"), [Filter::ShorterThan(120.0)]);
    assert_eq!(meant("25fps"), [Filter::Rate(Fps::FPS_25)]);
    assert_eq!(meant(""), []);
    let offers = meant(&last_word("filter.bin"));
    assert!(offers.contains(&Filter::Bin(bin)) && offers.contains(&Filter::NoBin), "{offers:?}");
}

#[test]
fn a_smart_bin_saves_what_is_on_screen_and_changes_are_a_trial() {
    let mut p = Panel::new();
    let bin = p.bin(None);
    let files = [p.thing("Sea wide.mov"), p.thing("Boat 2.png")];
    p.app.move_to_bin(&files, Some(bin)).unwrap();
    p.app.pick_place(MediaPlace::Bin(bin), false);
    assert_eq!(p.grey("media.save_smart_bin"), Some("nothing_to_save"));
    assert_eq!(p.search("sea", &[]), ["Sea wide.mov"]);
    p.run("media.save_smart_bin");
    // It is picked, its rule stands in the field, and it finds the same.
    let smart = p.app.searched_smart_bin().unwrap().clone();
    assert_eq!(smart.rule, Rule { words: "sea".into(), filters: vec![Filter::Bin(bin)] });
    assert_eq!((&p.app.session.media.rule, p.shown()), (&smart.rule, vec!["Sea wide.mov".to_owned()]));
    assert_eq!(p.grey("media.save_smart_bin"), Some("nothing_to_save"));
    // Its name is what it looks for.
    let thing = Thing::SmartBin(smart.id);
    let name = |p: &Panel| app_labels::thing(p.app.store.project(), thing);
    assert_eq!(name(&p), format!("{} sea", words::bin_path(p.app.store.project(), bin)));

    p.search("boat", &smart.rule.filters);
    assert_eq!(p.shown(), ["Boat 2.png"], "a trial shows at once");
    assert_eq!(p.app.store.project().smart_bin(smart.id).unwrap().rule, smart.rule, "and is not saved");
    p.app.clear_media_search();
    assert_eq!(p.app.session.media.rule, smart.rule);

    p.search("boat", &smart.rule.filters);
    p.run("media.save_smart_bin");
    assert!(name(&p).ends_with("boat"));
    p.run("edit.undo");
    p.app.look_after_files();
    assert_eq!(p.app.session.media.rule, smart.rule, "undo puts the old rule back in the field");

    p.app.pick_place(MediaPlace::All, false);
    assert!(p.app.session.media.rule.is_empty(), "the rule goes along when he leaves");
}

#[test]
fn several_places_at_once_show_all_that_is_in_any_of_them() {
    let mut p = Panel::new();
    let (outer, other) = (p.bin(None), p.bin(None));
    let inner = p.bin(Some(outer));
    let (wide, boat) = (p.thing("Sea wide.mov"), p.thing("Boat 2.png"));
    p.app.move_to_bin(&[wide], Some(inner)).unwrap();
    p.app.move_to_bin(&[boat], Some(other)).unwrap();
    p.app.pick_place(MediaPlace::Bin(outer), false);
    assert_eq!(p.shown(), ["Sea wide.mov"], "with what lies in the bins inside it");
    p.app.pick_place(MediaPlace::Bin(other), true);
    assert_eq!(p.shown(), ["Boat 2.png", "Sea wide.mov"]);
    p.app.pick_place(MediaPlace::Bin(outer), true);
    assert_eq!(p.shown(), ["Boat 2.png"]);
    p.app.pick_place(MediaPlace::Bin(other), true);
    assert_eq!(p.shown(), ["Boat 2.png"], "the last one stays");
}

#[test]
fn x_deletes_the_bins_or_the_media_whichever_was_picked_last() {
    let mut p = Panel::new();
    let bin = p.bin(None);
    let wide = p.thing("Sea wide.mov");
    p.app.move_to_bin(&[wide], Some(bin)).unwrap();
    p.pick(&["Waves.wav"]);
    p.app.pick_place(MediaPlace::Bin(bin), false);
    p.run("media.delete");
    assert_eq!(p.app.store.project().bins().count(), 0);
    assert_eq!(p.app.store.project().media().count(), 5, "what lies in a bin is never deleted with it");
    assert_eq!(p.app.media_places(), [MediaPlace::All]);
    p.pick(&["Waves.wav", "Boat 2.png"]);
    p.run("media.delete");
    assert_eq!(p.app.store.project().media().count(), 3);
    p.run("edit.undo");
    assert_eq!(p.app.store.project().media().count(), 5);
    assert_eq!(p.app.picked_media().len(), 2, "what came back is still picked");
}

#[test]
fn what_a_search_or_another_bin_hides_is_let_be() {
    let mut p = Panel::new();
    p.pick(&["Sea wide.mov", "Waves.wav", "Boat 2.png"]);
    p.search("boat", &[]);
    assert_eq!(p.app.picked_media(), [p.thing("Boat 2.png")]);
    p.run("media.favorite");
    p.run("media.delete");
    assert_eq!(p.app.store.project().media().count(), 4);
    assert_eq!(p.grey("media.delete"), Some("nothing_selected"), "the others are picked but not seen");
    p.search("", &[]);
    assert_eq!(p.app.picked_media().len(), 2);
    let favorites = p.app.media_entries().iter().filter(|e| e.filing.favorite).count();
    assert_eq!(favorites, 0);
    p.run("media.delete");
    assert!(p.app.notices.last().unwrap().text().contains('2'));
}

#[test]
fn deleting_the_open_comp_opens_another() {
    let mut p = Panel::new();
    p.run("comp.new");
    let first = p.app.session.comp.unwrap();
    p.run("comp.new");
    let second = p.app.session.comp.unwrap();
    p.app.session.media.pick([Thing::Comp(second)]);
    p.run("media.delete");
    assert_eq!(p.app.session.comp, Some(first));
    p.app.session.media.pick([Thing::Comp(first)]);
    p.run("media.delete");
    assert_eq!(p.app.session.comp, None);
    p.run("edit.undo");
    assert_eq!(p.app.session.comp, Some(first));
}

#[test]
fn a_file_that_goes_says_how_many_layers_went_with_it() {
    let mut p = Panel::new();
    p.pick(&["Sea wide.mov"]);
    p.run("media.new_comp");
    p.pick(&["Sea wide.mov"]);
    p.run("media.delete");
    assert_eq!(p.app.comp().unwrap().layers().count(), 0);
    assert_eq!(p.app.notices[0].label, "message.layer_went_too");
}

#[test]
fn a_comp_from_media_is_shaped_by_the_first_picture() {
    let mut p = Panel::new();
    p.pick(&["Waves.wav", "Sea phone.mov", "Boat 2.png"]);
    p.run("media.new_comp");
    let comp = p.app.comp().unwrap();
    assert_eq!((comp.size, comp.fps, comp.range.end), ([1920, 1080], Fps::FPS_25, Frame(90 * 25)));
    assert_eq!(app_labels::thing(p.app.store.project(), Thing::Comp(comp.id)), "Boat 2");
    let top_down: Vec<_> = comp.draw_order().iter().rev().map(|l| l.kind.code().to_owned()).collect();
    assert_eq!(top_down, ["image", "video", "audio"], "the first in the panel lies on top");
    let still = comp.layers().find(|l| matches!(l.kind, LayerKind::Image { .. })).unwrap();
    assert_eq!(still.span.end, Frame(125), "a still picture lasts 5 seconds");
    let film = comp.layers().find(|l| matches!(l.kind, LayerKind::Video { .. })).unwrap();
    let Value::Pair([x, y]) = film.params.get("scale").unwrap().base else { panic!("no scale") };
    assert!((x - 1920.0 / 1080.0 * 100.0).abs() < 1e-9 && x == y, "it fills the comp: {x}");
}

#[test]
fn a_comp_never_goes_into_itself() {
    let mut p = Panel::new();
    p.pick(&["Sea wide.mov"]);
    p.run("media.new_comp");
    let inner = p.app.session.comp.unwrap();
    p.app.session.media.pick([Thing::Comp(inner)]);
    p.run("media.new_comp");
    p.app.open_comp(inner);
    let layer = p.app.comp().unwrap().layers().next().unwrap().id;
    p.app.pick([layer]);
    let outer = p.app.store.project().comps().last().unwrap().id;
    for comp in [inner, outer] {
        p.app.session.media.pick([Thing::Comp(comp)]);
        assert_eq!(p.grey("layer.replace_source"), Some("comp_in_itself"));
    }
    p.pick(&["Boat 2.png"]);
    p.run("layer.replace_source");
    assert!(matches!(p.app.selected()[0].kind, LayerKind::Image { .. }));
    assert_eq!(p.grey("layer.replace_source"), Some("already_there"));
}

#[test]
fn shift_picks_from_the_last_one_and_ctrl_one_by_one() {
    let mut p = Panel::new();
    let order: Vec<_> = p.app.found_media(&p.app.media_entries()).iter().map(|e| e.thing).collect();
    let picked = |p: &Panel| order.iter().map(|t| p.app.session.media.picked.contains(t)).collect::<Vec<_>>();
    p.app.pick_media(order[1], Pick::Only, &order);
    p.app.pick_media(order[3], Pick::UpTo { keep: false }, &order);
    assert_eq!(picked(&p), [false, true, true, true, false]);
    p.app.pick_media(order[0], Pick::UpTo { keep: false }, &order);
    assert_eq!(picked(&p), [true, true, false, false, false], "Shift still counts from the same one");
    p.app.pick_media(order[4], Pick::Toggle, &order);
    p.app.pick_media(order[0], Pick::Toggle, &order);
    assert_eq!(picked(&p), [false, true, false, false, true]);
}

#[test]
fn labels_favourites_and_profiles_go_on_all_that_is_picked_in_one_step() {
    let mut p = Panel::new();
    p.pick(&["Sea wide.mov", "Boat 2.png", "Waves.wav"]);
    p.run("media.favorite");
    p.app.label_media(Some("red")).unwrap();
    p.app.pick_color_profile(Some("slog3_sgamut3cine")).unwrap();
    assert_eq!(p.search("", &[Filter::Favorite, Filter::Label("red".into())]).len(), 3);
    let color = |p: &Panel, name: &str| {
        let entry = p.app.media_entries().into_iter().find(|e| e.name == name).unwrap();
        entry.color_text().to_owned()
    };
    let log = app_labels::text("color_profile.slog3_sgamut3cine");
    assert_eq!([color(&p, "Sea wide.mov"), color(&p, "Waves.wav")], [log, ""], "a sound has no colours");
    p.run("edit.undo");
    assert_ne!(color(&p, "Boat 2.png"), log);
    p.run("media.favorite");
    assert_eq!(p.search("", &[Filter::Favorite]).len(), 0, "all were favourites, so none is now");
}

#[test]
fn files_go_into_the_bin_he_looks_in_and_are_picked() {
    let mut p = Panel::new();
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app_media/tests/files");
    let bin = p.bin(None);
    p.app.pick_place(MediaPlace::Bin(bin), false);
    let ask = FilesFor::Import(p.app.bin_for_new());
    p.app.files.look_into(ask, vec![folder.join("hevc_groups.mp4"), folder.join("make.sh")]);
    p.app.look_after_files();
    let entry = p.app.media_entries().into_iter().find(|e| e.name == "hevc_groups.mp4").unwrap();
    assert_eq!((entry.filing.bin, entry.missing), (Some(bin), false));
    assert_eq!(p.app.picked_media(), [entry.thing]);
    let about = &entry.item.unwrap().about;
    assert!(about.format == "hevc" && about.bytes > 0);
    let said: Vec<_> = p.app.notices.iter().map(|n| n.text()).collect();
    assert!(said.len() == 1 && said[0].starts_with("make.sh"), "{said:?}");
    // The others were made up, so they are missing.
    assert_eq!(p.app.media_entries().iter().filter(|e| e.missing).count(), 5);
    assert_eq!(p.grey("media.relink"), None);

    let missing = p.thing("Sea wide.mov");
    p.pick(&["Sea wide.mov"]);
    assert_eq!(p.grey("media.new_comp"), Some("no_media_selected"), "there is no picture to make it from");
    let Thing::Media(media) = missing else { panic!("not a file") };
    p.app.files.look_into(FilesFor::Change { media, same: true }, vec![folder.join("h264_groups.mov")]);
    p.app.look_after_files();
    p.app.look_after_files();
    let found = p.app.media_entries().into_iter().find(|e| e.thing == missing).unwrap();
    assert_eq!((found.name.as_str(), found.missing), ("Sea wide.mov", false), "it keeps its name");
    assert_eq!(found.source_name(), "h264_groups.mov");
}

#[test]
fn a_new_bin_is_named_at_once() {
    let mut p = Panel::new();
    let bin = p.bin(None);
    assert_eq!(p.app.requests, [ViewRequest::Rename(Thing::Bin(bin))]);
}

#[test]
fn several_are_named_from_the_top_down_and_not_as_they_came() {
    let mut p = Panel::new();
    p.pick(&["Sea wide.mov", "Boat 2.png", "Boat 10.png"]);
    let one = p.thing("Sea wide.mov");
    p.app.rename(one, "Shot #").unwrap();
    let source = |name: &str| p.app.media_entries().iter().find(|e| e.name == name).unwrap().source_name().to_owned();
    assert_eq!(["Shot 1", "Shot 2", "Shot 3"].map(source), ["Boat 2.png", "Boat 10.png", "Sea wide.mov"]);
}

#[test]
fn esc_over_the_media_empties_the_search_first_and_then_lets_go_of_them() {
    let mut p = Panel::new();
    p.run("comp.new");
    p.run("layer.new_solid");
    p.app.panel = Some(app_commands::keys::Panel::Media);
    p.pick(&["Waves.wav"]);
    p.search("waves", &[]);
    p.run("edit.deselect");
    assert_eq!((p.shown().len(), p.app.picked_media().len()), (6, 1));
    p.run("edit.deselect");
    assert_eq!((p.app.picked_media().len(), p.app.selected().len()), (0, 1), "the layer is still picked");
    assert_eq!(p.grey("edit.deselect"), Some("nothing_selected"));
}

#[test]
fn letters_with_accents_are_found_however_they_are_written() {
    let mut p = Panel::new();
    let one = p.thing("Waves.wav");
    p.app.rename(one, "Bla\u{30a}ba\u{308}r").unwrap();
    assert_eq!(p.search("bl\u{e5}b", &[]).len(), 1);
    let words = app_commands::media::split("l\u{e5}");
    let marked = app_commands::media::places_of(&words, "Bla\u{30a}b");
    assert_eq!((marked.len(), marked[0].clone()), (1, 1..5), "the whole letter is marked");
}

#[test]
fn saving_a_search_does_not_make_x_about_the_smart_bin() {
    let mut p = Panel::new();
    p.pick(&["Waves.wav"]);
    p.search("wav", &[]);
    p.run("media.save_smart_bin");
    p.run("media.delete");
    assert_eq!((p.app.store.project().media().count(), p.app.store.project().smart_bins().count()), (4, 1));
}

#[test]
fn a_bin_that_is_gone_is_not_looked_for() {
    let mut p = Panel::new();
    let bin = p.bin(None);
    p.app.pick_place(MediaPlace::All, false);
    p.search("", &[Filter::Bin(bin)]);
    p.app.remove_media(&[Thing::Bin(bin)]).unwrap();
    assert!(p.app.session.media.rule.is_empty());
}

#[test]
fn files_looked_into_for_one_project_do_not_land_in_the_next() {
    let mut p = Panel::new();
    let film = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app_media/tests/files/uneven.mp4");
    p.app.files.look_into(FilesFor::Import(None), vec![film.clone()]);
    p.app.take_project(app_project::Store::default());
    p.app.look_after_files();
    assert_eq!(p.app.store.project().media().count(), 0);
    p.app.files.look_into(FilesFor::Import(None), vec![film]);
    p.app.look_after_files();
    assert_eq!(p.app.store.project().media().count(), 1);
}

#[test]
fn a_film_that_was_exported_again_has_its_new_length_after_reload() {
    let mut p = Panel::new();
    let film = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app_media/tests/files/uneven.mp4");
    p.app.files.look_into(FilesFor::Import(None), vec![film]);
    p.app.look_after_files();
    let seconds = |p: &Panel| p.app.media_entries().iter().find(|e| e.name == "uneven.mp4").unwrap().seconds;
    let (real, Thing::Media(id)) = (seconds(&p), p.app.picked_media()[0]) else { panic!("no file") };
    p.app.store.edit("test", Place::default(), |e| e.media_item(id).map(|i| i.facts.seconds = 99.0)).unwrap();
    p.app.reload_media();
    p.app.look_after_files();
    assert_eq!(seconds(&p), real);
    let steps = p.app.store.revision();
    p.app.reload_media();
    p.app.look_after_files();
    assert_eq!(p.app.store.revision(), steps, "nothing new is no step");
}

#[test]
fn numbered_pictures_become_one_film_in_their_place() {
    let folder = std::env::temp_dir().join(format!("app_commands_sequence_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let red = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../video_app/tests/window/red.png"));
    let names: Vec<_> = (8..12).map(|n| folder.join(format!("shot {n}.png"))).collect();
    names.iter().for_each(|n| std::fs::copy(&red, n).map(|_| ()).unwrap());
    let mut p = Panel::new();
    let (size, fps) = ([1920, 1080], Fps::new(24, 1).unwrap());
    p.app
        .store
        .edit("t", Place::default(), |e| Ok(e.add_comp(app_project::Name::own("C"), size, fps, Frame(100))))
        .unwrap();
    p.app.session.comp = p.app.store.project().comps().next().map(|c| c.id);
    let bin = p.bin(None);
    p.app.look_into(FilesFor::Import(Some(bin)), names);
    p.app.look_after_files();
    let before = p.app.media_entries().len();
    // One of the pictures is on a layer: that one stays.
    p.pick(&["Boat 2.png"]);
    assert_eq!(p.grey("media.make_sequence"), Some("not_numbered"));
    let used = p.thing("shot 9.png");
    let comp = p.app.session.comp.unwrap();
    let Thing::Media(media) = used else { panic!() };
    p.app
        .store
        .edit("t", Place::default(), |e| {
            let track = e.add_track(comp, None)?;
            let span = app_project::Span { start: Frame(0), end: Frame(5) };
            e.add_layer(comp, track, span, LayerKind::Image { media }, app_project::Name::Source)
        })
        .unwrap();
    p.pick(&["shot 8.png", "shot 9.png", "shot 10.png", "shot 11.png"]);
    let steps = p.app.store.steps();
    p.run("media.make_sequence");
    p.app.look_after_files();
    assert_eq!((p.app.store.steps(), p.app.media_entries().len()), (steps + 1, before - 3 + 1));
    let film = p.app.store.project().media_item(p.app.picked_files()[0]).unwrap().clone();
    assert_eq!((film.file_name(), film.facts.kind, film.facts.fps), ("shot [8-11].png", MediaKind::Video, Some(fps)));
    assert_eq!((film.facts.seconds * 24.0, film.filing.bin), (4.0, Some(bin)));
    // Read again it goes as fast as before, whatever comp is open.
    p.app.session.comp = None;
    p.run("media.reload");
    p.app.reload_media();
    p.app.look_after_files();
    assert_eq!(p.app.store.project().media_item(film.id).unwrap().facts, film.facts);
    // Choosing one of the pictures finds the whole film, also when more of it was made.
    std::fs::copy(&red, folder.join("shot 12.png")).unwrap();
    p.app.look_into(FilesFor::Change { media: film.id, same: true }, vec![folder.join("shot 10.png")]);
    p.app.look_after_files();
    assert!(p.app.store.project().media_item(film.id).unwrap().path.ends_with("shot [8-12].png"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A folder of its own that is gone when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("app_commands_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// The same picture under this name, in as many folders as it says.
    fn file(&self, name: &str) -> PathBuf {
        // Each part by itself, so that it is written as Windows writes it there.
        let path = name.split('/').fold(self.0.clone(), |at, part| at.join(part));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../video_app/tests/window/red.png"), &path).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What it is about and the code of the words, for those can change.
fn said(p: &mut Panel) -> Vec<(&'static str, String)> {
    std::mem::take(&mut p.app.notices).into_iter().map(|n| (n.label, n.about)).collect()
}

#[test]
fn when_one_missing_file_is_found_the_others_are_too() {
    let (mut p, folder) = (Panel::new(), Folder::new("relink"));
    let old: Vec<_> = ["old/a.png", "old/b.png", "old/deep/c.png", "old/other.png"].map(|n| folder.file(n)).into();
    p.app.look_into(FilesFor::Import(None), old);
    p.app.look_after_files();
    let made = p.app.picked_files();
    std::fs::rename(folder.0.join("old"), folder.0.join("new")).unwrap();
    // It has the name of one of them, but it is another film.
    let film = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app_media/tests/files/uneven.mp4");
    std::fs::copy(film, folder.0.join("new/other.png")).unwrap();
    // Seen as missing only once somebody has looked.
    p.app.files.watch([]);
    let paths: Vec<_> = p.app.store.project().media().map(|m| PathBuf::from(&m.path)).collect();
    p.app.files.watch(paths);
    let (steps, _) = (p.app.store.steps(), said(&mut p));
    p.app.look_into(FilesFor::Change { media: made[0], same: true }, vec![folder.0.join("new/a.png")]);
    p.app.look_after_files();
    let path = |p: &Panel, n: usize| p.app.store.project().media_item(made[n]).unwrap().path.clone();
    let is_new = |p: &Panel| [0, 1, 2, 3].map(|n| path(p, n).contains("new"));
    assert_eq!(is_new(&p), [true, true, true, false]);
    assert_eq!((said(&mut p), p.app.store.steps()), (vec![("message.files_found", "2".to_owned())], steps + 1));
    p.run("edit.undo");
    assert_eq!(is_new(&p), [false; 4]);
}

#[test]
fn a_folder_becomes_a_bin_and_no_file_comes_twice() {
    let (mut p, folder) = (Panel::new(), Folder::new("folders"));
    let first = folder.file("Day/one.png");
    let deep = folder.file("Day/Close/two.png");
    std::fs::write(folder.file("Day/Notes/words.png"), "not a picture").unwrap();
    let above = p.bin(None);
    let (steps, day) = (p.app.store.steps(), folder.0.join("Day"));
    p.app.look_into(FilesFor::Import(Some(above)), vec![day.clone()]);
    p.app.look_after_files();
    let bins = |p: &Panel| {
        let project = p.app.store.project();
        let of = |m: &app_project::MediaItem| {
            let path = project.bin_path(m.filing.bin.unwrap());
            path.iter().map(|b| app_labels::thing(project, Thing::Bin(b.id))).collect::<Vec<_>>().join("/")
        };
        p.app.picked_files().iter().map(|m| of(project.media_item(*m).unwrap())).collect::<Vec<_>>()
    };
    let bin = app_labels::thing(p.app.store.project(), Thing::Bin(above));
    let mut found = bins(&p);
    found.sort();
    assert_eq!(found, [format!("{bin}/Day"), format!("{bin}/Day/Close")]);
    assert_eq!((p.app.store.project().bins().count(), p.app.store.steps()), (3, steps + 1));

    let picked = p.app.picked_media();
    p.app.session.media.pick([]);
    p.app.look_into(FilesFor::Import(None), vec![first, deep]);
    p.app.look_after_files();
    assert_eq!((p.app.picked_media(), p.app.store.steps()), (picked, steps + 1), "those that are there are picked");
    assert_eq!(said(&mut p), [("message.files_are_there", "2".to_owned())]);

    // More came into the folder: it goes into the bin that is there.
    let third = folder.file("Day/three.png");
    p.app.look_into(FilesFor::Import(Some(above)), vec![day, third]);
    p.app.look_after_files();
    assert_eq!((p.app.store.project().bins().count(), p.app.picked_files().len()), (3, 3));
    assert_eq!(p.app.media_entries().iter().filter(|e| e.name == "three.png").count(), 1);
}

#[test]
fn numbered_pictures_with_a_hole_are_one_film_and_he_is_told() {
    let (mut p, folder) = (Panel::new(), Folder::new("holes"));
    let names = [1, 2, 3, 5, 6, 9].map(|n| folder.file(&format!("s_{n:04}.png")));
    p.app.look_into(FilesFor::Import(None), names.into());
    p.app.look_after_files();
    p.run("media.make_sequence");
    p.app.look_after_files();
    let made = p.app.picked_files();
    let film = p.app.store.project().media_item(made[0]).unwrap();
    assert_eq!((made.len(), film.file_name(), film.facts.seconds), (1, "s_[0001-0009].png", 9.0 / 25.0));
    assert_eq!(said(&mut p), [("message.pictures_missing", "s_[0001-0009].png: 4, 7-8".to_owned())]);
}

#[test]
fn a_file_that_is_gone_takes_no_layers_place() {
    let mut p = Panel::new();
    p.pick(&["Boat 2.png"]);
    p.run("media.new_comp");
    p.run("layer.select_all");
    p.pick(&["Boat 10.png"]);
    assert_eq!(p.grey("layer.replace_source"), None, "nobody has looked for it yet");
    p.app.look_after_files();
    assert_eq!(p.grey("layer.replace_source"), Some("file_missing"));
}

#[test]
fn select_all_picks_what_is_shown_and_nothing_else() {
    let mut p = Panel::new();
    p.run("media.select_all");
    assert_eq!(p.app.picked_media().len(), 5);
    assert_eq!(p.grey("media.select_all"), Some("already_selected"));
    p.search("boat", &[]);
    p.run("media.select_all");
    p.search("", &[]);
    let boats = BTreeSet::from([p.thing("Boat 2.png"), p.thing("Boat 10.png")]);
    assert_eq!(p.app.session.media.picked, boats, "what the search hid is let go of");
    p.search("nothing like this", &[]);
    assert_eq!(p.grey("media.select_all"), Some("no_media_here"));
    p.search("", &[]);

    let outer = p.bin(None);
    let inner = p.bin(Some(outer));
    let (wide, waves) = (p.thing("Sea wide.mov"), p.thing("Waves.wav"));
    p.app.move_to_bin(&[wide], Some(outer)).unwrap();
    p.app.move_to_bin(&[waves], Some(inner)).unwrap();
    p.app.pick_place(MediaPlace::Bin(outer), false);
    p.run("media.select_all");
    assert_eq!(p.app.session.media.picked, BTreeSet::from([wide, waves]), "all he sees, with the bins inside it");
    p.app.pick_place(MediaPlace::Bin(outer), false);
    p.run("media.select_all");
    p.run("media.delete");
    let project = p.app.store.project();
    assert_eq!((project.media().count(), project.bins().count()), (3, 2), "X is about the media, not the bin");
    p.app.pick_place(MediaPlace::All, false);
    p.run("media.select_all");
    let boat = p.thing("Boat 2.png");
    p.app.store.edit("test", Place::default(), |e| e.remove(&[boat], Frame(0))).unwrap();
    assert_eq!(p.grey("media.select_all"), Some("already_selected"), "one that is gone is not left to pick");
}
