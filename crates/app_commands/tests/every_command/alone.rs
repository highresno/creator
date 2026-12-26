//! What single commands do, on the scenes of all of them.

use super::{SCENES, lock_first, scene, surveys};
use app_commands::{ActsOn, App, Registry};
use app_project::{Address, Family, Thing};
use std::sync::Arc;

#[test]
fn a_changed_effect_value_goes_to_the_same_effect_on_the_other_picked_layers() {
    let registry = Registry::default();
    let two = ["layer.new_solid", "layer.new_solid", "layer.new_adjustment", "layer.select_all"];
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
fn a_new_layer_never_lands_on_a_locked_track() {
    let registry = Registry::default();
    let mut app = scene(&registry, &["comp.new"], lock_first);
    registry.run("text.new", &mut app).unwrap();
    assert_eq!(app.targets().len(), 1);
}

#[test]
fn what_is_built_is_marked_in_the_ledger() {
    let ledger = include_str!("../../../../reference/ledger.tsv");
    let open: Vec<_> = Registry::default()
        .iter()
        .filter(|c| c.listed)
        .map(app_commands::Command::label_key)
        .filter(|key| {
            let row = ledger.lines().find(|l| l.split('\t').next() == Some(key));
            !key.starts_with("effect.") && row.is_none_or(|r| r.split('\t').nth(2) == Some("open"))
        })
        .collect();
    assert!(open.is_empty(), "these commands exist, so give them a status in reference/ledger.tsv: {open:?}");
}

/// A command that says it is not about picked layers must not change some of them and forget the rest.
#[test]
fn a_command_that_is_not_for_all_picked_changes_none_or_says_it_is_for_one() {
    let registry = Registry::default();
    let other = |a: ActsOn| !matches!(a, ActsOn::AllSelected | ActsOn::Picked(_));
    for command in registry.iter().filter(|c| other(c.acts_on)) {
        for (name, setup, then) in SCENES.iter().chain(surveys::SCENES) {
            let mut app = scene(&registry, setup, then);
            let before = Arc::clone(app.store.project());
            let not_here = matches!(command.acts_on, ActsOn::AllUsers | ActsOn::WholeComp);
            if registry.run(&command.id, &mut app).is_err()
                || not_here
                || command.id == "edit.undo"
                || command.id == "edit.redo"
            {
                continue;
            }
            let layers = before.comps().flat_map(|c| c.layers().cloned().collect::<Vec<_>>());
            let changed = layers.filter(|l| app.store.project().layer(l.id) != Some(l)).count();
            let allowed = usize::from(matches!(command.acts_on, ActsOn::One(_)));
            assert!(changed <= allowed, "{} changed {changed} layers in '{name}'", command.id);
        }
    }
}
