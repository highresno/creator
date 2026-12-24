//! Dropdown lists.

use super::{Field, touched};
use crate::Desk;
use crate::buttons::dropdown;
use crate::menu::{self, Pointed, Row};
use crate::paint::width;
use crate::tokens::{self, Type};
use app_project::Value;
use app_project::schema::{Choices, ParamSpec};
use egui::{Rect, Ui, vec2};

/// A list. The picture shows each choice while the pointer is on it; nothing is kept before he clicks.
pub(super) fn choice(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let Value::Choice(chosen) = value else { return };
    let chosen = chosen.to_string();
    let all = choices(field.spec);
    let name = all.iter().find(|(code, _)| *code == chosen).map_or(chosen.as_str(), |(_, name)| name.as_str());
    let wide = width(ui.painter(), name, Type::LabelStrong) + tokens::ICON + tokens::SPACE_1;
    let button = rect.with_min_x((rect.right() - wide).max(rect.left()));
    let response = dropdown(ui, field.id, button, name);
    touched(ui, desk, field, &response, None);
    // While the list is open it remembers what was chosen before; the store holds the rest, as in any drag.
    let list = field.id.with("choices");
    if response.clicked() {
        menu::open(ui.ctx(), list, rect.left_bottom() + vec2(0.0, tokens::SPACE_1), rect.width());
        ui.ctx().data_mut(|d| d.insert_temp(list, chosen.clone()));
    }
    let Some(before) = ui.ctx().data(|d| d.get_temp::<String>(list)) else { return };
    let mut pointed = (None, false);
    menu::show(ui.ctx(), list, |m| {
        for (code, name) in &all {
            let row = Row { words: name, current: *code == before, to_the_right: true, ..Row::default() };
            match m.row(&row) {
                Pointed::No => {}
                Pointed::Over => pointed = (Some(code), false),
                Pointed::Chosen => pointed = (Some(code), true),
            }
        }
    });
    let open = menu::is_open(ui.ctx(), list);
    let (code, picked) = pointed;
    let done = match code {
        Some(code) => desk.app.drag_value(field.at, |_| Value::choice(code)),
        None if desk.app.store.is_dragging() => desk.app.drag_value(field.at, Value::clone),
        None => Ok(()),
    };
    desk.check(done);
    if open {
        return;
    }
    ui.ctx().data_mut(|d| d.remove::<String>(list));
    if desk.app.store.is_dragging() {
        let done = if picked { desk.app.store.end_drag() } else { desk.app.store.cancel_drag() };
        desk.check(done);
    }
}

/// Code and name of everything a dropdown can be.
pub(super) fn choices(spec: &ParamSpec) -> Vec<(String, String)> {
    match &spec.choices {
        Choices::Fixed(list) => {
            let name = |code: &str| app_labels::text(&format!("enum.{}.{code}", spec.key)).to_owned();
            list.iter().map(|code| ((*code).to_owned(), name(code))).collect()
        }
        Choices::Own(list) => {
            list.iter().map(|(code, name)| (code.as_str().to_owned(), app_labels::name(name, None))).collect()
        }
    }
}
