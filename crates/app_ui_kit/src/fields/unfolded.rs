//! In a low row a curve or a gradient is a small picture. A click opens the real one under it.

use super::{Columns, Field, control, tall, touched};
use crate::board::on_screen;
use crate::paint::{frame, hairline};
use crate::{Desk, keys, menu, picker, tokens};
use app_project::Address;
use egui::{Area, Color32, Id, Order, Painter, Rect, Sense, StrokeKind, Ui, UiBuilder, pos2, vec2};

/// The one that is open.
#[derive(Clone)]
struct Open {
    at: Address,
    anchor: Rect,
    new: bool,
}

fn slot() -> Id {
    Id::unique("unfolded")
}

pub(super) fn small_picture(
    ui: &Ui,
    desk: &mut Desk,
    field: &Field<'_>,
    row: Rect,
    paint: impl FnOnce(&Painter, Rect),
) {
    let rect = row.with_min_x(row.right() - tokens::FIELD_WIDTH);
    let response = ui.interact(rect, field.id, Sense::click());
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface());
    let inside = rect.shrink(tokens::HAIRLINE);
    paint(&ui.painter().with_clip_rect(inside.intersect(ui.clip_rect())), inside);
    let edge: Color32 = match desk.app.has_key_here(field.at) {
        Some(true) => tokens::KEY,
        _ if response.hovered() => tokens::TEXT_MUTED,
        _ => tokens::border(),
    };
    frame(ui.painter(), rect, tokens::RADIUS, edge);
    touched(ui, desk, field, &response, None);
    if response.clicked() {
        let open = Open { at: field.at.clone(), anchor: on_screen(ui, rect), new: true };
        ui.ctx().data_mut(|d| d.insert_temp(slot(), open));
    }
}

/// After all panels.
pub(super) fn show(ui: &Ui, desk: &mut Desk) {
    let ctx = ui.ctx();
    let Some(mut now) = ctx.data(|d| d.get_temp::<Open>(slot())) else { return };
    let busy = menu::any_open(ctx) || picker::is_open(ctx) || ctx.text_edit_focused() || desk.app.store.is_dragging();
    let project = desk.app.store.project();
    let spec = project.spec(&now.at).map(|s| s.into_owned());
    let wide = tokens::UNFOLDED;
    let Some((spec, high)) = spec.and_then(|s| tall(ui, desk, &now.at, &s, wide).map(|high| (s, high))) else {
        ctx.data_mut(|d| d.remove::<Open>(slot()));
        return;
    };
    let window = ctx.content_rect().shrink(tokens::SPACE_2);
    let under = now.anchor.bottom() + tokens::SPACE_1;
    let top = if under + high > window.bottom() { now.anchor.top() - tokens::SPACE_1 - high } else { under };
    let left = now.anchor.left().min(window.right() - wide).max(window.left());
    let whole = Rect::from_min_size(pos2(left, top.max(window.top())), vec2(wide, high));
    let id = slot().with("area");
    Area::new(id).order(Order::Foreground).fixed_pos(whole.min).constrain(false).show(ctx, |ui| {
        ui.allocate_rect(whole, Sense::click_and_drag());
        ui.painter().rect_filled(whole, tokens::RADIUS, tokens::menu());
        ui.painter().rect_stroke(whole, tokens::RADIUS, hairline(tokens::menu_border()), StrokeKind::Inside);
        let mut child = ui.new_child(UiBuilder::new().max_rect(whole).id_salt("inside"));
        let field = Field { at: &now.at, spec: &spec, id: id.with(&now.at), small: false };
        control(&mut child, desk, &field, whole, Columns { pair: None });
    });
    let outside =
        ctx.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| whole.contains(p)));
    let gone = !busy && !now.new && (outside || keys::escaped(ctx));
    now.new = false;
    ctx.data_mut(|d| {
        if gone {
            d.remove::<Open>(slot());
        } else {
            d.insert_temp(slot(), now);
        }
    });
}
