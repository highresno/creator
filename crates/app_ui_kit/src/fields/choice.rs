//! Dropdown lists.

use super::{Field, open_list, touched};
use crate::Desk;
use crate::buttons::dropdown;
use crate::menu::{self, Pointed, Row};
use app_project::schema::{BLEND_GROUPS, BLEND_MODES, Choices, ParamSpec};
use app_project::{Address, EditError, Name, ParamKey, Value};
use egui::{Context, Id, Rect, Ui};

/// A list. The picture shows each choice while the pointer is on it; nothing is kept before he clicks.
pub(super) fn choice(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let Value::Choice(chosen) = value else { return };
    let chosen = chosen.to_string();
    let name = choice_name(field.spec, value);
    let response = dropdown(ui, field.id, rect, &name);
    touched(ui, desk, field, &response, None);
    // While the list is open it remembers what was chosen before; the store holds the rest, as in any drag.
    let list = field.id.with("choices");
    if response.clicked() {
        open_list(ui, desk, field.at, list, rect);
    }
    if !menu::is_open(ui.ctx(), list) && !Tried::is_going(ui.ctx(), list) {
        return;
    }
    let (all, before) = (choices(field.spec), Tried::keep(ui.ctx(), list, || chosen));
    let mut pointed = (None, false);
    let is_blend = matches!(field.spec.choices, Choices::Fixed(all) if all == BLEND_MODES);
    menu::show(ui.ctx(), list, |m| {
        for (code, name) in &all {
            if is_blend && BLEND_GROUPS.contains(&code.as_str()) {
                m.line();
            }
            let row = Row { words: name, current: *code == before, to_the_right: true, ..Row::default() };
            match m.row(&row) {
                Pointed::No | Pointed::Crossed => {}
                Pointed::Over => pointed = (Some(code), false),
                Pointed::Chosen => pointed = (Some(code), true),
            }
        }
    });
    let (code, picked) = pointed;
    let new = code.map(|code| |desk: &mut Desk| desk.app.drag_value(field.at, |_| Value::choice(code)));
    try_out(ui, desk, field.at, list, picked, new);
}

/// What was chosen when the list opened. It is there until the list is done.
#[derive(Clone)]
pub(super) struct Tried(String);

impl Tried {
    pub fn is_going(ctx: &Context, list: Id) -> bool {
        ctx.data(|d| d.get_temp::<Self>(list)).is_some()
    }

    pub fn keep(ctx: &Context, list: Id, now: impl FnOnce() -> String) -> String {
        ctx.data_mut(|d| d.get_temp_mut_or_insert_with(list, || Self(now())).0.clone())
    }
}

/// The picture shows what the pointer is on in a list, `new`; nothing is kept before he clicks (`chosen`). Called as
/// long as the list is open, and once after.
pub(super) fn try_out(
    ui: &Ui,
    desk: &mut Desk,
    at: &Address,
    list: Id,
    chosen: bool,
    new: Option<impl FnOnce(&mut Desk) -> Result<(), EditError>>,
) {
    let done = match new {
        Some(new) => new(desk),
        // On none of them, so nothing is going on: a command at the end of the list can be run.
        None if desk.app.store.is_dragging() => desk.app.store.cancel_drag(),
        None => Ok(()),
    };
    desk.check(done);
    if menu::is_open(ui.ctx(), list) {
        return;
    }
    ui.ctx().data_mut(|d| d.remove::<Tried>(list));
    if desk.app.store.is_dragging() {
        let done = if chosen { desk.app.store.end_drag() } else { desk.app.store.cancel_drag() };
        desk.check(done);
    }
    if chosen {
        desk.app.remember(at);
    }
}

/// What a dropdown says when this is chosen.
pub fn choice_name(spec: &ParamSpec, value: &Value) -> String {
    let Value::Choice(chosen) = value else { return String::new() };
    let found = match &spec.choices {
        Choices::Fixed(list) => list.iter().find(|code| ***code == **chosen).map(|code| fixed_name(spec, code)),
        Choices::Own(list) => list.iter().find(|(code, _)| *code.as_str() == **chosen).map(own_name),
    };
    found.unwrap_or_else(|| chosen.to_string())
}

fn fixed_name(spec: &ParamSpec, code: &str) -> String {
    app_labels::text(&format!("enum.{}.{code}", spec.key)).to_owned()
}

fn own_name((_, name): &(ParamKey, Name)) -> String {
    app_labels::name(name, None)
}

/// Code and name of everything a dropdown can be.
pub(super) fn choices(spec: &ParamSpec) -> Vec<(String, String)> {
    match &spec.choices {
        Choices::Fixed(list) => list.iter().map(|code| ((*code).to_owned(), fixed_name(spec, code))).collect(),
        Choices::Own(list) => list.iter().map(|own| (own.0.as_str().to_owned(), own_name(own))).collect(),
    }
}
