//! A colour as a value: the tile in its row, and the picker that changes it.

use super::{Field, touched};
use crate::picker::{self, Answer, Asked};
use crate::rows::name_of;
use crate::swatch::swatch;
use crate::{Desk, tokens};
use app_project::{Address, Value};
use egui::{Context, Id, Rect, Ui, pos2, vec2};

/// The value the picker is open for.
fn slot() -> Id {
    Id::unique("the_value_being_picked")
}

pub(super) fn color(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, value: &Value) {
    let Value::Color(color) = value else { return };
    let [w, h] = tokens::SWATCH;
    let tile = Rect::from_min_size(pos2(rect.right() - w, rect.center().y - h / 2.0), vec2(w, h));
    let response = swatch(ui, field.id, tile, *color, picker::is_open_for(ui.ctx(), field.id));
    touched(ui, desk, field, &response, None);
    if response.clicked() {
        pick(ui.ctx(), desk, field.at, field.id, tile);
    }
}

/// Opens the picker for a colour in the project, beside `anchor`. Also for a click on the picture of a plain layer.
pub fn pick(ctx: &Context, desk: &mut Desk, at: &Address, id: Id, anchor: Rect) {
    let project = desk.app.store.project();
    let Some(spec) = project.spec(at) else { return };
    let title = name_of(&spec);
    let now = desk.app.now().and_then(|now| desk.app.eval().value(at, now));
    let Some(Value::Color(color)) = now else { return };
    if project.prop(at).is_some_and(|p| !p.drivers.is_empty()) {
        desk.say("reason.follows_another");
        return;
    }
    picker::open(ctx, &Asked { id, title: &title, anchor, color, alpha: true, bright: true });
    ctx.data_mut(|d| d.insert_temp(slot(), (id, at.clone())));
}

/// After the picker: what he chose goes into the project. All of it is one step.
pub(super) fn follow(ctx: &Context, desk: &mut Desk) {
    let Some((id, at)) = ctx.data(|d| d.get_temp::<(Id, Address)>(slot())) else { return };
    while let Some(answer) = picker::answer(ctx, id) {
        let dragging = desk.app.store.is_dragging();
        let done = match answer {
            Answer::Going(color) => desk.app.drag_value(&at, |_| Value::Color(color)),
            Answer::Kept if dragging => desk.app.store.end_drag(),
            Answer::Dropped if dragging => desk.app.store.cancel_drag(),
            Answer::Kept | Answer::Dropped => Ok(()),
        };
        desk.check(done);
        if !matches!(answer, Answer::Going(_)) {
            ctx.data_mut(|d| d.remove::<(Id, Address)>(slot()));
        }
    }
}
