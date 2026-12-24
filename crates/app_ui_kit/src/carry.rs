//! Media, bins and layers on their way from one panel to another. A panel lets them be taken with [`take`], and asks each
//! picture whether they are [`over`] a place of its own and whether they were [`dropped_on`] it. The right button or
//! Esc puts them back.

use crate::board::on_screen;
use crate::{keys, landing, tokens};
use app_project::Thing;
use egui::{Context, Id, PointerButton, Pos2, Rect, Response, Ui};
use std::sync::Arc;

#[derive(Debug, Clone)]
struct Carried {
    things: Arc<[Thing]>,
    sign: String,
    words: String,
    /// Let go in this picture.
    let_go: bool,
    /// The pointer is on a place that takes them.
    welcome: bool,
}

fn slot() -> Id {
    Id::unique("carried_things")
}

fn now(ctx: &Context) -> Option<Carried> {
    ctx.data(|d| d.get_temp::<Carried>(slot()))
}

/// When this is dragged with the left button, the things go along. `sign` and `words` stand beside the pointer.
pub fn take(response: &Response, things: impl FnOnce() -> (Vec<Thing>, String, String)) {
    if response.drag_started_by(PointerButton::Primary) {
        let (things, sign, words) = things();
        send(&response.ctx, things, sign, words);
    }
}

/// They go along from now on, whatever he took hold of them by. The left button is down.
pub fn send(ctx: &Context, things: Vec<Thing>, sign: String, words: String) {
    let carried = Carried { things: things.into(), sign, words, let_go: false, welcome: false };
    ctx.data_mut(|d| d.insert_temp(slot(), carried));
}

fn layer_places() -> Id {
    Id::unique("places_for_layers")
}

/// A place that takes layers says so each time it is drawn.
pub fn takes_layers(ctx: &Context) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(layer_places(), now));
}

/// Is there one on screen? Else a clip pulled out of the timeline is only being moved.
pub fn has_place_for_layers(ctx: &Context) -> bool {
    let last = ctx.data(|d| d.get_temp::<u64>(layer_places()));
    last.is_some_and(|n| n + 1 >= ctx.cumulative_frame_nr())
}

/// What is on its way, wherever the pointer is.
pub fn carried(ctx: &Context) -> Option<Arc<[Thing]>> {
    now(ctx).map(|c| c.things)
}

/// What is held over `rect` now. Ask only when the place would take it: the pointer shows that it does.
pub fn over(ui: &Ui, rect: Rect) -> Option<Arc<[Thing]>> {
    let carried = now(ui.ctx())?;
    let at = ui.ctx().pointer_latest_pos().filter(|p| on_screen(ui, rect.intersect(ui.clip_rect())).contains(*p));
    at.filter(|p| is_on_top(ui, *p))?;
    ui.ctx().data_mut(|d| d.insert_temp(slot(), Carried { welcome: true, ..carried.clone() }));
    Some(carried.things)
}

/// What was let go over `rect`. It is given once.
pub fn dropped_on(ui: &Ui, rect: Rect) -> Option<Arc<[Thing]>> {
    let things = over(ui, rect)?;
    let let_go = now(ui.ctx()).is_some_and(|c| c.let_go);
    let_go.then(|| {
        stop(ui.ctx());
        things
    })
}

pub fn stop(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Carried>(slot()));
}

/// Before all panels: has he let go, or changed his mind?
pub fn begin(ctx: &Context) {
    let Some(carried) = now(ctx) else { return };
    if keys::cancelled(ctx) {
        stop(ctx);
        return;
    }
    let let_go = !ctx.input(|i| i.pointer.primary_down());
    ctx.data_mut(|d| d.insert_temp(slot(), Carried { let_go, welcome: false, ..carried }));
}

/// After all panels: draws them beside the pointer. Nobody took what was let go.
pub fn end(ctx: &Context) {
    let Some(carried) = now(ctx) else { return };
    if carried.let_go {
        stop(ctx);
        return;
    }
    if let Some(at) = ctx.pointer_latest_pos() {
        let shade = if carried.welcome { 1.0 } else { tokens::DISABLED };
        let mut painter = landing::over_all(ctx);
        painter.set_opacity(shade);
        landing::carried(&painter, at, &carried.sign, &carried.words);
    }
    ctx.request_repaint();
}

fn is_on_top(ui: &Ui, at: Pos2) -> bool {
    ui.ctx().layer_id_at(at).is_none_or(|l| l == ui.layer_id())
}
