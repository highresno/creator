//! A value that points at something: a mask, a layer, a file. A list he can search, with nothing on top.

use super::{Field, put, touched};
use crate::Desk;
use crate::buttons::dropdown;
use crate::menu::{self, Pointed, Row};
use crate::paint::width;
use crate::tokens::{self, Type};
use app_labels::find::fits;
use app_project::{Thing, Value};
use egui::{Rect, Ui, vec2};

pub(super) fn thing(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: Option<Thing>) {
    let name = |desk: &Desk, thing: Option<Thing>| match thing {
        Some(thing) => app_labels::thing(desk.app.store.project(), thing),
        None => app_labels::text("value.points_at_nothing").to_owned(),
    };
    let words = name(desk, now);
    let wide = width(ui.painter(), &words, Type::LabelStrong) + tokens::ICON + tokens::SPACE_1;
    let response = dropdown(ui, field.id, rect.with_min_x((rect.right() - wide).max(rect.left())), &words);
    touched(ui, desk, field, &response, None);
    let list = field.id.with("things");
    if response.clicked() {
        menu::open(ui.ctx(), list, rect.left_bottom() + vec2(0.0, tokens::SPACE_1), rect.width());
    }
    menu::searched(ui.ctx(), list, |m, typed| {
        let all = std::iter::once(None).chain(desk.app.may_point_at(field.at).into_iter().map(Some));
        let mut found: Vec<_> = all.map(|t| (t, name(desk, t))).collect();
        found.retain(|(_, name)| fits(name, typed).is_some());
        for (thing, words) in &found {
            let row = Row { words, current: *thing == now, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                put(desk, field, false, Value::Ref(*thing));
            }
        }
    });
}
