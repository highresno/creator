//! The values of the active layer: its head, the list of what it has, and the values of the one that is chosen.

use crate::thumb::thumb;
use app_project::{Family, ItemId, Layer, Thing};
use app_ui_kit::icons::icon;
use app_ui_kit::paint::{bottom_line, standing_line, text, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, UiBuilder, pos2, rows, vec2};
use std::sync::Arc;

#[derive(Default)]
pub struct Properties;

const HEAD: f32 = 80.0;
const LIST: f32 = 168.0;
const LINE: f32 = 18.0;

impl Properties {
    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect) {
        let project = Arc::clone(desk.app.store.project());
        let Some(layer) = desk.app.session.active.and_then(|id| project.layer(id)) else { return };
        let (top, rest) = body.split_top_bottom_at_y(body.top() + HEAD);
        head(ui, desk, layer, top);
        let list = rest.with_max_x(rest.left() + LIST);
        standing_line(ui.painter(), list.right(), rest.top(), rest.bottom(), tokens::BORDER);
        let chosen = desk.app.shown_effect();
        parts(ui, desk, layer, list, chosen);
        let owner = chosen.map_or(Thing::Layer(layer.id), Thing::Item);
        let values = rest.with_min_x(list.right() + tokens::HAIRLINE);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(values).id_salt("values"));
        app_ui_kit::scroll::down(&mut inner, "values", |ui| {
            let place = ui.max_rect().shrink2(vec2(tokens::SPACE_2, 0.0));
            let place = place.with_min_y(ui.cursor().top() + tokens::SPACE_2);
            let height = rows::block(ui, desk, owner, place);
            let _ = ui.allocate_space(vec2(1.0, height + 2.0 * tokens::SPACE_2));
        });
    }
}

fn head(ui: &Ui, desk: &Desk, layer: &Layer, head: Rect) {
    let painter = ui.painter();
    bottom_line(painter, head, tokens::BORDER);
    let small =
        Rect::from_min_size(head.min + vec2(tokens::SPACE_3, tokens::SPACE_2), vec2(tokens::TILE, tokens::TILE));
    painter.rect_filled(small, tokens::RADIUS, tokens::SURFACE_RAISED);
    thumb(painter, desk, layer, small, true);
    let words = Rect::from_min_max(pos2(small.right() + tokens::SPACE_3, small.top()), head.max - vec2(12.0, 0.0));
    let name = words.with_max_y(words.top() + LINE);
    text_in(painter, name, Align2::LEFT_CENTER, &app_labels::name(&layer.name, None), Type::MenuStrong, tokens::TEXT);
    let line = words.with_max_y(words.top() + 23.0).with_min_x(words.left() - 4.0);
    bottom_line(painter, line, tokens::BORDER);
    let project = desk.app.store.project();
    let parent = layer.parent.and_then(|p| project.layer(p)).map(|p| app_labels::name(&p.name, None));
    let parent = parent.unwrap_or_else(|| app_labels::text("layer.no_parent").to_owned());
    let kind = format!("name.{}", layer.kind.code());
    let kind = app_labels::text(&kind);
    let size = desk.app.comp().map(|c| project.layer_size(c, layer)).unwrap_or_default();
    let size = format!("{:.0} \u{d7} {:.0}", size[0], size[1]);
    let rows = [
        (app_labels::text("layer.parent"), parent, Type::Label, tokens::TEXT, tokens::CONTROL_SMALL),
        (kind, size, Type::Number, tokens::TEXT_MUTED, 0.0),
    ];
    for (i, (label, value, look, color, right)) in rows.into_iter().enumerate() {
        let row =
            Rect::from_min_size(pos2(words.left(), words.top() + 27.0 + LINE * i as f32), vec2(words.width(), LINE));
        text(painter, row.left_center(), Align2::LEFT_CENTER, label, Type::Label, tokens::TEXT_MUTED);
        text(painter, row.right_center() - vec2(right, 0.0), Align2::RIGHT_CENTER, value, look, color);
    }
}

/// Transform first, then the effects in the order they are drawn.
fn parts(ui: &Ui, desk: &mut Desk, layer: &Layer, list: Rect, chosen: Option<ItemId>) {
    let row = |top: f32| Rect::from_min_size(pos2(list.left(), top), vec2(list.width(), tokens::CONTROL_SMALL));
    let first = row(list.top() + tokens::SPACE_1);
    if part_row(
        ui,
        first,
        "command.layer.reset_position",
        app_labels::text("section.transform"),
        (chosen.is_none(), false),
    ) {
        desk.app.session.parts.clear();
    }
    let effects = layer.items.of(Family::Effect);
    if effects.is_empty() {
        return;
    }
    let line = first.with_max_y(first.bottom() + tokens::SPACE_1 + tokens::HAIRLINE);
    bottom_line(ui.painter(), line, tokens::BORDER_CONTROL);
    let mut top = line.bottom() + tokens::SPACE_1;
    for item in effects {
        let kind = format!("{}.{}", Family::Effect.code(), item.kind.as_str());
        let name = item.name.as_ref().map_or_else(|| app_labels::text(&kind).to_owned(), |n| app_labels::name(n, None));
        let sign = app_ui_kit::icons::of_command(&kind);
        if part_row(ui, row(top), &sign, &name, (chosen == Some(item.id), !item.enabled)) {
            desk.app.session.parts = [item.id].into();
        }
        top += tokens::CONTROL_SMALL;
    }
}

fn part_row(ui: &Ui, rect: Rect, sign: &str, name: &str, (on, off): (bool, bool)) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("part", rect.top() as i32)), Sense::click());
    let painter = ui.painter();
    let (ground, sign_color, color) = match (on, response.hovered()) {
        (true, _) => (Some(tokens::faded(tokens::ACCENT, tokens::TINT)), tokens::ACCENT, tokens::ACCENT),
        (_, true) => (Some(tokens::SURFACE_RAISED), tokens::TEXT, tokens::TEXT),
        _ => (None, tokens::TEXT_MUTED, tokens::TEXT),
    };
    if let Some(ground) = ground {
        painter.rect_filled(rect, tokens::SQUARE, ground);
    }
    let shade = |c| if off { tokens::faded(c, tokens::DISABLED) } else { c };
    icon(painter, sign, rect.left_center() + vec2(16.0, 0.0), tokens::ICON, shade(sign_color));
    let words = rect.with_min_x(rect.left() + 32.0).with_max_x(rect.right() - tokens::SPACE_1);
    text_in(painter, words, Align2::LEFT_CENTER, name, Type::Label, shade(color));
    response.clicked()
}
