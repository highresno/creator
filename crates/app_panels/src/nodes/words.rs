//! Rows of a node that say something or are one of several: what a film is called, the files of a source, the rules of a
//! name with their numbers.

use app_commands::nodes::{Line, ShownGraph};
use app_project::schema::ParamSpec;
use app_project::{Address, ItemId, Thing};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::fields::{self, Columns, Field};
use app_ui_kit::paint::text_in;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, pos2, vec2};

/// What it is called to the left, and `words` to the right with the `whole` of it when he points there.
pub(super) fn one_line(ui: &Ui, id: (&'static str, ItemId), row: Rect, label: &str, (words, whole): (&str, &str)) {
    let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    let name = text_in(ui.painter(), inside, Align2::LEFT_CENTER, label, Type::Label, tokens::TEXT_MUTED);
    let place = inside.with_min_x(name.right() + tokens::SPACE_2);
    text_in(ui.painter(), place, Align2::RIGHT_CENTER, words, Type::LabelStrong, tokens::TEXT);
    if !whole.is_empty() {
        tip(ui.interact(place, ui.scope_id().with(id), Sense::hover()), whole, None);
    }
}

/// What the first film that comes through is called after this node.
pub(super) fn film_name(ui: &Ui, desk: &Desk, shown: &ShownGraph, node: ItemId, row: Rect) {
    let name = desk.app.name_at(&shown.spot(node)).unwrap_or_default();
    one_line(ui, ("film_name", node), row, app_labels::text("export.name"), (&name, &name));
}

/// One of the comps or files of a source, or one rule: what it is, and what moves it and takes it away. Rules have a
/// number, for they are read from the top.
pub(super) fn line(
    ui: &mut Ui,
    desk: &mut Desk,
    (node, spec): (ItemId, &ParamSpec),
    (place, of, counts): (usize, usize, bool),
    row: Rect,
) {
    let at = Address::new(Thing::Item(node), &spec.key);
    let id = ui.scope_id().with(("list_line", &at));
    let line = Line::Of(node, at.param.clone());
    let mut inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
    if counts {
        let number = (place + 1).to_string();
        text_in(ui.painter(), inside, Align2::LEFT_CENTER, &number, Type::Number, tokens::TEXT_MUTED);
        inside.min.x += tokens::SPACE_4;
    }
    let mut button = |ui: &mut Ui, sign: &str, label: &str, on: bool| {
        let size = vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY);
        let rect = Rect::from_center_size(pos2(inside.right() - size.x / 2.0, row.center().y), size);
        inside.max.x = rect.left();
        let show = Button::new(sign).icon_size(tokens::ICON_CLOSE).color(tokens::TEXT_MUTED);
        let mut within = ui.new_child(app_ui_kit::UiBuilder::new().max_rect(rect).id_salt((id, sign)));
        if !on {
            within.disable();
        }
        tip(show.show(&within, id.with(sign), rect), app_labels::text(label), None).clicked() && on
    };
    let gone = button(ui, "close", "nodes.delete_line", true);
    let moved = if counts {
        let down = button(ui, "chevron_down", "nodes.move_down", place + 1 < of);
        let up = button(ui, "chevron_up", "nodes.move_up", place > 0);
        isize::from(down) - isize::from(up)
    } else {
        0
    };
    let room = inside.with_max_x(inside.right() - tokens::SPACE_1).shrink2(vec2(0.0, 1.5));
    let field = Field { at: &at, spec, id: id.with("what"), small: false };
    fields::control(ui, desk, &field, room, Columns::of(row.width(), false));
    if gone {
        let done = desk.app.delete_line(&line);
        desk.check(done);
    } else if moved != 0 {
        let done = desk.app.move_line(&line, moved);
        desk.check(done);
    }
}
