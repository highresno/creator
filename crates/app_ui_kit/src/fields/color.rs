//! A colour as a value: the tile in its row, and the picker that changes it.

use super::{Field, follows, now, touched};
use crate::board::on_screen;
use crate::picker::{self, Answer, Asked};
use crate::rows::name_of;
use crate::swatch::swatch;
use crate::{Desk, tokens};
use app_project::{Address, Value};
use egui::{Context, Id, Rect, Ui, pos2, vec2};

/// The value the picker is open for, and which stop of it when that is a gradient.
#[derive(Clone)]
struct Picking {
    id: Id,
    at: Address,
    stop: Option<usize>,
}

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
        pick(ui.ctx(), desk, field.at, field.id, on_screen(ui, tile));
    }
}

/// Opens the picker for a colour in the project, beside `anchor`. Also for a click on the picture of a plain layer.
pub fn pick(ctx: &Context, desk: &mut Desk, at: &Address, id: Id, anchor: Rect) {
    let Some(title) = desk.app.store.project().spec(at).map(|spec| name_of(&spec)) else { return };
    if let Some(Value::Color(color)) = now(desk, at) {
        open(ctx, desk, (at, None), &Asked { id, title: &title, anchor, color, alpha: true, bright: true });
    }
}

/// The same for one stop of a gradient.
pub(super) fn pick_stop(ctx: &Context, desk: &mut Desk, at: &Address, stop: usize, id: Id, anchor: Rect) {
    let Some(Value::Gradient(gradient)) = now(desk, at) else { return };
    let Some(color) = gradient.stops.get(stop).map(|s| s.color) else { return };
    let title = app_labels::text("ramp.stop_color");
    open(ctx, desk, (at, Some(stop)), &Asked { id, title, anchor, color, alpha: true, bright: true });
}

fn open(ctx: &Context, desk: &mut Desk, (at, stop): (&Address, Option<usize>), asked: &Asked<'_>) {
    if follows(desk, at) {
        desk.say("reason.follows_another");
        return;
    }
    picker::open(ctx, asked);
    ctx.data_mut(|d| d.insert_temp(slot(), Picking { id: asked.id, at: at.clone(), stop }));
}

/// After the picker: what he chose goes into the project. All of it is one step.
pub(super) fn follow(ctx: &Context, desk: &mut Desk) {
    let Some(Picking { id, at, stop }) = ctx.data(|d| d.get_temp(slot())) else { return };
    while let Some(answer) = picker::answer(ctx, id) {
        let dragging = desk.app.store.is_dragging();
        let done = match answer {
            Answer::Going(color) => {
                let new = match (stop, now(desk, &at)) {
                    (Some(stop), Some(Value::Gradient(now))) => {
                        Value::Gradient(now.with_stop_color(stop, color).into())
                    }
                    _ => Value::Color(color),
                };
                desk.app.drag_value(&at, |_| new.clone())
            }
            Answer::Kept if dragging => desk.app.store.end_drag(),
            Answer::Dropped if dragging => desk.app.store.cancel_drag(),
            Answer::Kept | Answer::Dropped => Ok(()),
        };
        desk.check(done);
        if answer == Answer::Kept {
            desk.app.remember(&at);
        }
        if !matches!(answer, Answer::Going(_)) {
            ctx.data_mut(|d| d.remove::<Picking>(slot()));
        }
    }
}
