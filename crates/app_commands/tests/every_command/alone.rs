//! What single commands do, on the scenes of all of them.

use super::{lock_first, scene};
use app_commands::{App, Registry};
use app_project::{Address, Family, Thing};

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
