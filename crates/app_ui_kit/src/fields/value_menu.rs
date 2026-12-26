//! The right-click menu of a value, the same in every panel.

use super::Field;
use super::in_words::in_words;
use crate::menu::{Menu, Pointed, Row};
use crate::rows::name_of;
use crate::{Desk, keys};
use app_commands::Copied;
use app_project::Address;

pub(super) fn rows(m: &mut Menu<'_>, desk: &mut Desk, field: &Field<'_>, component: Option<u8>) {
    let locked = desk.app.is_locked(field.at.owner);
    let copied = desk.app.session.copied.clone();
    let says =
        |desk: &Desk, words: fn(&Desk, &Copied) -> String| copied.as_ref().map_or(String::new(), |c| words(desk, c));
    let (value, whence) = (says(desk, copied_value), says(desk, copied_from));
    let as_new = desk.app.is_as_new(field.at, component);
    plain(m, desk, "menu.reset", Some(keys::RESET), locked || as_new, |desk| desk.app.reset_part(field.at, component));
    m.command(desk, "value.copy_value");
    m.command_row(desk, "value.paste_value", &Row { caption: &value, ..Row::default() });
    if field.spec.keyable {
        m.line();
        let key = desk.app.has_key_here(field.at);
        let animated = desk.app.store.project().prop(field.at).is_some_and(|p| p.is_animated());
        plain(m, desk, "menu.add_key", Some(keys::KEY_HERE), locked || key != Some(false), |d| {
            d.app.toggle_key(field.at)
        });
        plain(m, desk, "menu.delete_key", None, locked || key != Some(true), |d| d.app.toggle_key(field.at));
        plain(m, desk, "menu.clear_keys", None, locked || !animated, |d| d.app.clear_keys(field.at));
    }
    if desk.app.store.project().is_on_a_node(field.at) {
        m.line();
        let is_wired = desk.app.wired(field.at).is_some();
        m.command(desk, if is_wired { "nodes.unlink" } else { "nodes.expose" });
    } else if desk.app.is_exposed(field.at) {
        m.line();
        m.command(desk, "value.unexpose");
    } else if desk.app.store.project().can_be_set_outside(field.at) {
        m.line();
        m.command(desk, "value.expose");
    }
    m.line();
    m.command_row(desk, "value.paste_driver", &Row { caption: &whence, ..Row::default() });
    m.command(desk, "value.remove_driver");
    m.command(desk, "value.select_driven");
    if field.spec.can_have_code() {
        m.line();
        let code = desk.app.store.project().prop(field.at).and_then(|p| p.expression.as_ref()).map(|e| e.enabled);
        let words = |label| Row { words: app_labels::text(label), ..Row::default() };
        let edit = if code.is_some() { "menu.edit_expression" } else { "menu.add_expression" };
        m.command_row(desk, "value.expression", &words(edit));
        let turn = if code == Some(false) { "menu.expression_on" } else { "menu.expression_off" };
        m.command_row(desk, "value.expression_toggle", &words(turn));
        m.command(desk, "value.copy_expression");
        m.command(desk, "value.paste_expression");
        m.command(desk, "value.expression_bake");
        m.command(desk, "value.expression_remove");
    }
}

/// A row for something that is done to a value without being a command.
pub(super) fn plain(
    m: &mut Menu<'_>,
    desk: &mut Desk,
    label: &str,
    key: Option<&str>,
    grey: bool,
    run: impl FnOnce(&mut Desk) -> Result<(), app_project::EditError>,
) {
    if m.row(&Row { words: app_labels::text(label), key, grey, ..Row::default() }) == Pointed::Chosen {
        let done = run(desk);
        desk.check(done);
    }
}

fn copied_value(desk: &Desk, copied: &Copied) -> String {
    let project = desk.app.store.project();
    let spec = project.spec(&copied.from);
    let one = copied.component.and_then(|c| copied.value.numbers().get(usize::from(c)).copied());
    in_words(project, spec.as_deref(), &one.map_or_else(|| copied.value.clone(), app_project::Value::Number))
}

fn copied_from(desk: &Desk, copied: &Copied) -> String {
    where_it_is(desk, &copied.from, copied.component)
}

/// "Solid 2 · Position X".
pub(crate) fn where_it_is(desk: &Desk, at: &Address, component: Option<u8>) -> String {
    let project = desk.app.store.project();
    let value = project.spec(at).map(|s| name_of(&s)).unwrap_or_default();
    let axis = component.map(|c| app_labels::text(if c == 0 { "value.x" } else { "value.y" }));
    let value = axis.map_or(value.clone(), |axis| format!("{value} {axis}"));
    let layer = match at.owner {
        app_project::Thing::Item(id) => project.holder(id).map(|h| app_labels::thing(project, h)),
        _ => None,
    };
    let owner = app_labels::thing(project, at.owner);
    let owner = layer.map_or(owner.clone(), |layer| format!("{layer} \u{b7} {owner}"));
    format!("{owner} \u{b7} {value}")
}
