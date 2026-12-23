//! Runs EVERY command in several projects. One that can run must change something; a grey one must change nothing.
//! A new command is covered by itself. A new kind of state (a mask open, nodes picked) gets a scene here.

#![cfg(test)]

use app_commands::{ActsOn, App, Refused, Registry};
use app_project::{Address, Family, LayerKind, MediaFacts, MediaKind, Name, Project, Span, Thing};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

fn scene(registry: &Registry, commands: &[&str], then: impl Fn(&mut App)) -> App {
    let mut app = App::default();
    for id in commands {
        registry.run(id, &mut app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
    }
    then(&mut app);
    app
}

type Scene = (&'static str, &'static [&'static str], fn(&mut App));

const THREE: &[&str] =
    &["layer.new_solid", "effect.gaussian_blur", "layer.new_empty", "layer.new_adjustment", "layer.select_all"];

const SCENES: &[Scene] = &[
    ("nothing", &[], |_| {}),
    ("empty comp", &["comp.new"], |_| {}),
    ("not picked", &["layer.new_solid", "layer.new_empty", "edit.deselect"], |a| a.go_to(Frame(15))),
    ("one picked", &["layer.new_solid"], |a| a.go_to(Frame(15))),
    ("three picked", THREE, |a| a.go_to(Frame(15))),
    ("undone", &["layer.new_solid", "layer.new_empty", "edit.undo"], |_| {}),
    (
        "keyed",
        &["layer.new_solid", "key.position", "key.scale", "key.rotation", "key.opacity", "time.next_frame"],
        |_| {},
    ),
    ("keyed here", &["layer.new_solid", "key.position", "key.opacity"], |_| {}),
    ("anchor keyed", &["layer.new_solid"], |a| {
        let values = a.target_values("anchor");
        a.store.edit("key", a.place(), |e| values.iter().try_for_each(|v| e.add_key(v, Frame(0)))).unwrap();
    }),
    ("at the end", &["layer.new_solid", "time.end"], |_| {}),
    ("one of three locked", &["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.select_all"], |a| {
        a.go_to(Frame(15));
        lock_first(a);
    }),
    ("locked", &["layer.new_solid"], lock_first),
    ("sound and a solid", &["layer.new_solid"], |a| {
        add_sounds(a, 1);
        a.pick(a.comp().unwrap().layers().map(|l| l.id).collect::<Vec<_>>());
    }),
];

/// Clips with only sound, one after the other from frame 100, on the first track of the open comp.
fn add_sounds(app: &mut App, count: i64) {
    let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
    let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 9.0, has_sound: true };
    let place = app.place();
    app.store
        .edit("add", place, |e| {
            let kind = LayerKind::Audio { media: e.add_media("a.wav", "a.wav", facts) };
            (0..count).try_for_each(|i| {
                let span = Span { start: Frame(100 + 20 * i), end: Frame(110 + 20 * i) };
                e.add_layer(comp, track, span, kind.clone(), Name::Source).map(|_| ())
            })
        })
        .unwrap();
}

fn lock_first(app: &mut App) {
    let track = app.comp().unwrap().tracks[0].id;
    app.store.edit("lock", app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
}

type Seen = (Arc<Project>, app_commands::Session, usize);

fn look(app: &App) -> Seen {
    (Arc::clone(app.store.project()), app.session.clone(), app.requests.len())
}

fn same((p1, s1, r1): &Seen, (p2, s2, r2): &Seen) -> bool {
    p1.same_content(p2) && s1 == s2 && r1 == r2
}

#[test]
fn white_does_something_and_grey_does_nothing() {
    let registry = Registry::default();
    let mut ran = BTreeSet::new();
    let mut wrong = Vec::new();
    for (name, setup, then) in SCENES {
        for command in registry.iter() {
            let mut app = scene(&registry, setup, then);
            let before = look(&app);
            let why = registry.why_not(&command.id, &app);
            let result = registry.run(&command.id, &mut app);
            let changed = !same(&before, &look(&app));
            match (why, &result) {
                (None, Ok(())) if changed => _ = ran.insert(command.id.clone()),
                (Some(_), Err(Refused::Grey(reason))) if !changed => {
                    let key = format!("reason.{}", reason.0);
                    assert!(app_labels::get(&key).is_some(), "add to labels.txt: {key}");
                }
                _ => wrong.push(format!("{} in '{name}': grey {why:?}, {result:?}, changed {changed}", command.id)),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let never: Vec<_> = registry.iter().filter(|c| !ran.contains(&c.id)).map(|c| &c.id).collect();
    assert!(never.is_empty(), "no scene lets these run, add one: {never:?}");
}

#[test]
fn all_picked_layers_follow_in_one_step_and_the_others_are_left_alone() {
    let registry = Registry::default();
    // Each scene: three picked layers and one that is not.
    let keyed: &[&str] = &["key.position", "key.scale", "key.rotation", "key.opacity", "time.next_frame"];
    let solids: &[&str] = &["layer.new_solid", "layer.new_solid", "layer.new_solid", "layer.new_solid"];
    let setups = [(solids, 0, &[][..], false), (solids, 0, keyed, true), (&["comp.new"], 4, &[], false)];
    for command in registry.iter().filter(|c| c.acts_on == ActsOn::AllSelected) {
        let mut tried = false;
        for (first, sounds, extra, anchor) in setups {
            let mut app = scene(&registry, first, |a| add_sounds(a, sounds));
            let comp = app.session.comp.unwrap();
            let layers: Vec<_> = app.comp().unwrap().layers().map(|l| l.id).collect();
            let (left_alone, picked) = layers.split_first().unwrap();
            app.pick(picked.iter().copied());
            for id in extra {
                registry.run(id, &mut app).unwrap();
            }
            if anchor {
                let values = app.target_values("anchor");
                app.store.edit("a", app.place(), |e| values.iter().try_for_each(|v| e.add_key(v, Frame(0)))).unwrap();
            }
            if registry.why_not(&command.id, &app).is_some() {
                continue;
            }
            tried = true;
            let before = Arc::clone(app.store.project());
            registry.run(&command.id, &mut app).unwrap();
            let (old, new) = (before.comp(comp).unwrap(), app.store.project().comp(comp).unwrap().clone());
            for layer in picked {
                assert_ne!(old.layer(*layer), new.layer(*layer), "{} skipped a picked layer", command.id);
            }
            assert_eq!(old.layer(*left_alone), new.layer(*left_alone), "{} touched another layer", command.id);
            app.store.undo().unwrap();
            assert!(app.store.project().same_content(&before), "{} is more than one step", command.id);
        }
        assert!(tried, "{} could not run with three picked layers: extend this test", command.id);
    }
}

/// A command that says it is not about picked layers must not change some of them and forget the rest.
#[test]
fn a_command_that_is_not_for_all_picked_changes_none_or_says_it_is_for_one() {
    let registry = Registry::default();
    for command in registry.iter().filter(|c| c.acts_on != ActsOn::AllSelected) {
        for (name, setup, then) in SCENES {
            let mut app = scene(&registry, setup, then);
            let before = Arc::clone(app.store.project());
            if registry.run(&command.id, &mut app).is_err() || command.id == "edit.undo" || command.id == "edit.redo" {
                continue;
            }
            let layers = before.comps().flat_map(|c| c.layers().cloned().collect::<Vec<_>>());
            let changed = layers.filter(|l| app.store.project().layer(l.id) != Some(l)).count();
            let allowed = usize::from(matches!(command.acts_on, ActsOn::One(_)));
            assert!(changed <= allowed, "{} changed {changed} layers in '{name}'", command.id);
        }
    }
}

#[test]
fn a_changed_effect_value_goes_to_the_same_effect_on_the_other_picked_layers() {
    let registry = Registry::default();
    let two = ["layer.new_solid", "layer.new_solid", "layer.new_empty", "layer.select_all"];
    let mut app = scene(&registry, &two, |_| {});
    registry.run("effect.gaussian_blur", &mut app).unwrap();
    registry.run("effect.gaussian_blur", &mut app).unwrap();
    let nth = |app: &App, layer: usize, n: usize| app.selected()[layer].items.of(Family::Effect)[n].id;
    let wanted: Vec<_> = (0..3).map(|l| Address::new(Thing::Item(nth(&app, l, 1)), "radius")).collect();
    assert_eq!(app.same_value(&wanted[1]), wanted);
    let own = app.selected()[0].id;
    app.pick([own]);
    assert_eq!(app.same_value(&wanted[1]), wanted[1..2], "not picked: only itself");
}

#[test]
fn undo_and_redo_open_the_comp_it_happened_in() {
    let registry = Registry::default();
    let mut app = scene(&registry, &["comp.new", "comp.new"], |_| {});
    let second = app.session.comp;
    registry.run("edit.undo", &mut app).unwrap();
    assert!(app.session.comp.is_some() && app.session.comp != second);
    registry.run("edit.redo", &mut app).unwrap();
    assert_eq!(app.session.comp, second);
}

#[test]
fn in_the_middle_of_a_drag_everything_is_grey() {
    let registry = Registry::default();
    let mut app = scene(&registry, THREE, |_| {});
    app.store.begin_drag("value", app.place()).unwrap();
    for command in registry.iter() {
        assert_eq!(registry.why_not(&command.id, &app), Some(app_commands::Reason("busy")), "{}", command.id);
    }
}

#[test]
fn what_is_built_is_marked_in_the_ledger() {
    let ledger = include_str!("../../../reference/ledger.tsv");
    let open: Vec<_> = Registry::default()
        .iter()
        .map(app_commands::Command::label_key)
        .filter(|key| {
            let row = ledger.lines().find(|l| l.split('\t').next() == Some(key));
            !key.starts_with("effect.") && row.is_none_or(|r| r.split('\t').nth(2) == Some("open"))
        })
        .collect();
    assert!(open.is_empty(), "these commands exist, so give them a status in reference/ledger.tsv: {open:?}");
}

#[test]
fn every_command_has_a_name() {
    let missing: Vec<_> = Registry::default()
        .iter()
        .map(app_commands::Command::label_key)
        .filter(|k| app_labels::get(k).is_none())
        .collect();
    assert!(missing.is_empty(), "add to labels.txt: {missing:?}");
}
