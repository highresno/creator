//! What could cost him work, or stop the app: each of these has happened.

use crate::bench::Bench;
use app_commands::keys::Panel;
use app_commands::{Pick, WhyStay};
use app_project::Thing;
use app_ui_kit::{Id, menu};
use egui::{Key, Modifiers, Rect, pos2};
use std::path::PathBuf;

fn red() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/red.png").into()
}

fn media(bench: &mut Bench) -> Vec<Thing> {
    bench.window().desk.app.store.project().media().map(|m| Thing::Media(m.id)).collect()
}

fn place(bench: &mut Bench, panel: Panel) -> Rect {
    bench.window().shell.panels().into_iter().find(|(p, _)| *p == panel).unwrap().1
}

/// Types in the search window and presses Enter.
fn search(bench: &mut Bench, words: &str) {
    bench.window().desk.run("app.search");
    bench.settle();
    bench.write(words);
    bench.key(Modifiers::NONE, Key::Enter);
}

#[test]
fn a_menu_that_nobody_draws_lets_go_of_the_keys() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    menu::open(&bench.harness.ctx, Id::unique("nobody draws this"), pos2(300.0, 300.0), 100.0);
    bench.settle();
    assert!(!menu::any_open(&bench.harness.ctx));
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(bench.window().desk.app.comp().map_or(0, |c| c.layers().count()), 0, "Ctrl+Z works");
}

#[test]
fn colour_profiles_open_from_the_search_also_when_media_is_not_shown() {
    let mut bench = Bench::with(&["comp.new"]);
    bench.window().dropped(vec![red()]);
    bench.until("the file is in", |bench| !media(bench).is_empty());
    let picked = media(&mut bench);
    bench.window().desk.app.session.media.pick(picked);
    bench.point(600.0, 300.0);
    bench.window().desk.run("media.color_profile");
    bench.settle();
    assert!(menu::any_open(&bench.harness.ctx));
    bench.picture("profiles_without_media");
    bench.key(Modifiers::NONE, Key::Escape);
    assert!(!menu::any_open(&bench.harness.ctx));
    bench.key(Modifiers::CTRL, Key::Z);
    assert!(media(&mut bench).is_empty(), "Ctrl+Z works");
}

#[test]
fn delete_with_nothing_picked_never_takes_the_layout() {
    let mut bench = Bench::with(&["layer.new_solid", "layer.select_none"]);
    bench.point(600.0, 300.0);
    let layouts = |bench: &mut Bench| bench.window().shell.layouts().len();
    let before = layouts(&mut bench);
    for words in ["delete", "remove", "reset", "clear", "undo"] {
        search(&mut bench, words);
        bench.key(Modifiers::NONE, Key::Escape);
        assert_eq!(
            (layouts(&mut bench), bench.window().desk.app.store.project().comps().count()),
            (before, 1),
            "{words}"
        );
    }
    search(&mut bench, app_labels::text("command.layout.save_as_new"));
    assert_eq!(layouts(&mut bench), before + 1, "he said what");
    search(&mut bench, app_labels::text("command.layout.delete"));
    assert_eq!(layouts(&mut bench), before, "he said what");
}

#[test]
fn the_groups_give_way_in_a_narrow_timeline() {
    let mut bench = Bench::with(&["layer.new_solid", "timeline.groups"]);
    let (timeline, properties) = (place(&mut bench, Panel::Timeline), place(&mut bench, Panel::Properties));
    let left = [timeline.center().x - 36.0, timeline.center().y];
    bench.drag([properties.right() - 60.0, properties.top() + 4.0], left);
    for pull in [420.0, 600.0] {
        let beside = place(&mut bench, Panel::Timeline);
        let edge = [beside.left() - 2.0, beside.center().y];
        bench.drag(edge, [edge[0] + pull, edge[1]]);
        bench.picture(if pull < 500.0 { "groups_narrow" } else { "groups_narrowest" });
    }
    let least = place(&mut bench, Panel::Timeline);
    assert!(least.width() < 200.0, "{least}");
    bench.window().desk.run("timeline.groups");
    bench.settle();
}

#[test]
fn what_comes_in_waits_until_he_lets_go() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let place = bench.window().desk.app.place();
    bench.window().desk.app.store.begin_drag("step.move", place).unwrap();
    bench.window().dropped(vec![red()]);
    for _ in 0..40 {
        bench.settle();
    }
    assert!(media(&mut bench).is_empty());
    bench.window().desk.app.store.end_drag().unwrap();
    bench.until("the file is in", |bench| !media(bench).is_empty());
    assert!(bench.window().shell.messages().is_empty());
}

#[test]
fn x_only_deletes_the_files_he_sees() {
    let mut bench = Bench::with(&["comp.new"]);
    let folder = tempfile::tempdir().unwrap();
    let copies: Vec<_> = ["one.png", "two.png"].iter().map(|name| folder.path().join(name)).collect();
    for copy in &copies {
        std::fs::copy(red(), copy).unwrap();
    }
    bench.window().dropped(copies);
    bench.until("the files are in", |bench| media(bench).len() == 2);
    let all = media(&mut bench);
    let app = &mut bench.window().desk.app;
    app.pick_media(all[0], Pick::Only, &all);
    app.pick_media(all[1], Pick::Toggle, &all);
    app.session.media.rule.words = "two".into();
    bench.window().desk.run("media.delete");
    bench.harness.step();
    assert_eq!(media(&mut bench).len(), 1);
    let said = bench.window().shell.messages();
    assert!(said.iter().any(|m| m.contains("two")), "{said:?}");
}

#[test]
fn he_is_asked_when_closing_would_lose_something() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    for (why, name) in [(WhyStay::NotSaved, "closing_not_saved"), (WhyStay::MakingFilm, "closing_making_film")] {
        bench.window().desk.app.stays = Some(why);
        bench.picture(name);
        bench.key(Modifiers::NONE, Key::Delete);
        assert_eq!(bench.window().desk.app.stays, Some(why), "keys are for the question");
        bench.key(Modifiers::NONE, Key::Escape);
        assert_eq!(bench.window().desk.app.stays, None);
    }
    assert_eq!(bench.window().desk.app.comp().unwrap().layers().count(), 1);
    bench.window().desk.app.warning = Some("message.work_not_saved");
    bench.picture("warning");
}
