//! A value that points at something: a mask, a painting, a layer, a file. A list he can search, with nothing on top.

use super::mask_slot::before_name;
use super::value_menu::plain;
use super::{Field, open_list, put, touched_with};
use crate::buttons::dropdown;
use crate::menu::{self, Menu, Pointed, Row};
use crate::paint::frame;
use crate::tokens::{self, Type};
use crate::{Desk, carry, rename};
use app_commands::{DrawnKind, ViewRequest};
use app_labels::find::{fits, fitting};
use app_project::schema::Control;
use app_project::{MaskId, Thing, ThingKind, Value};
use egui::{Id, Rect, Ui};

pub(super) fn thing(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: Option<Thing>) {
    let words = name(desk, now);
    let mask = if let Some(Thing::Mask(mask)) = now { Some(mask) } else { None };
    if let Some(mask) = mask.map(Thing::Mask).filter(|m| rename::is_renaming(ui.ctx(), *m)) {
        let button = rect.with_min_x((rect.right() - tokens::RENAME_LEAST).max(rect.left()));
        rename::over(ui, desk, mask, button, Type::LabelStrong);
        return;
    }
    let response = dropdown(ui, field.id, rect, &words);
    touched_with(ui, desk, field, &response, None, |m, desk| {
        if let Some(mask) = mask {
            of_mask(m, desk, field, mask);
        }
    });
    if let Some(mask) = mask.filter(|_| !field.small && field.at.param.as_str() == DrawnKind::Mask.param()) {
        before_name(ui, desk, mask, &words, rect.with_max_x(rect.right() - tokens::ICON - tokens::SPACE_1));
    }
    takes_carried(ui, desk, field, rect);
    let list = field.id.with("things");
    if response.clicked() {
        open_list(ui, desk, field.at, list, rect);
    }
    things(ui, desk, field, list, now);
}

fn name(desk: &Desk, thing: Option<Thing>) -> String {
    match thing {
        Some(thing) => app_labels::thing(desk.app.store.project(), thing),
        None => app_labels::text("value.points_at_nothing").to_owned(),
    }
}

/// The list of what it can point at, while it is open. `true` = he has chosen.
pub(super) fn things(ui: &Ui, desk: &mut Desk, field: &Field<'_>, list: Id, now: Option<Thing>) -> bool {
    let mut is_chosen = false;
    let new = match field.spec.control() {
        Control::Picker(ThingKind::Mask) => Some(app_labels::text("command.mask.new")),
        Control::Picker(ThingKind::Painting) => Some(app_labels::text("menu.painting_new")),
        _ => None,
    };
    menu::searched(ui.ctx(), list, |m, typed| {
        let all = std::iter::once(None).chain(desk.app.may_point_at(field.at).into_iter().map(Some));
        let found = fitting(all.map(|t| (t, name(desk, t))).collect::<Vec<_>>(), typed);
        for (thing, words) in &found {
            // A mask is shared: how many use it says what a change of it would reach.
            let users = if let Some(Thing::Mask(mask)) = thing { desk.app.mask_users(*mask) } else { 0 };
            let (users, any) = (users.to_string(), users > 0);
            let row = Row { words, current: *thing == now, key: any.then_some(&users), ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                put(desk, field, false, Value::Ref(*thing));
                is_chosen = true;
            }
        }
        if let Some(new) = new
            && fits(new, typed).is_some()
            && m.row(&Row { words: new, ..Row::default() }) == Pointed::Chosen
        {
            let done = desk.app.give_new_drawn(field.at);
            desk.check(done);
            is_chosen = true;
        }
    });
    is_chosen
}

/// What can be done to the mask or painting itself, over what is done to every value.
pub(super) fn of_mask(m: &mut Menu<'_>, desk: &mut Desk, field: &Field<'_>, mask: MaskId) {
    if m.row(&Row { words: app_labels::text("menu.rename"), ..Row::default() }) == Pointed::Chosen {
        desk.app.requests.push(ViewRequest::Rename(Thing::Mask(mask)));
    }
    let alone = desk.app.mask_users(mask) < 2;
    plain(m, desk, "menu.mask_own", None, alone, |d| d.app.give_own_drawn(field.at));
    let is_painting = field.at.param.as_str() == DrawnKind::Painting.param();
    let remove = if is_painting { "menu.painting_remove" } else { "menu.mask_remove" };
    plain(m, desk, remove, None, false, |d| d.app.set_value(field.at, |_| Value::Ref(None)));
    m.line();
}

/// A file he lets go of on a field for media, or a clip on one for a layer, is what it points at.
pub(super) fn takes_carried(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect) {
    if matches!(field.spec.control(), Control::Picker(ThingKind::Layer | ThingKind::Trace)) {
        carry::takes_layers(ui.ctx());
    }
    let Some(carried) = carry::carried(ui.ctx()) else { return };
    let may = desk.app.may_point_at(field.at);
    let thing = carried.iter().copied().find(|t| may.contains(t));
    if let Some(thing) = thing.filter(|_| carry::over(ui, rect).is_some()) {
        frame(ui.painter(), rect, tokens::RADIUS, tokens::accent());
        if carry::dropped_on(ui, rect).is_some() {
            put(desk, field, false, Value::Ref(Some(thing)));
        }
    }
}
