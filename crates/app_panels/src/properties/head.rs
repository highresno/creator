//! What the layer is: its picture, its name, what it hangs on, how large it is.

use crate::layer_menus;
use crate::thumb::thumb;
use app_project::{Layer, LayerKind, Thing};
use app_ui_kit::buttons::small_dropdown;
use app_ui_kit::menu::{self, Menu, Row};
use app_ui_kit::paint::{bottom_line, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::whip::whip;
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, pos2, rename, vec2};
use app_ui_kit::{fields, keys};

pub(super) const LINE: f32 = 18.0;

/// A click on the picture of a plain or a drawn layer changes its colour, on all that are picked.
fn color_of_layer(ui: &Ui, desk: &mut Desk, layer: &Layer, small: Rect) {
    let inks = desk.app.inks(layer.id);
    if inks.is_empty() {
        return;
    }
    let id = ui.scope_id().with(("layer_color", layer.id));
    if ui.interact(small, id, Sense::click()).clicked() {
        fields::pick_ink(ui.ctx(), desk, inks, id, small);
    }
}

/// The line under a head, and the places in it: of the small picture, and of the words beside it.
pub(super) fn frame_of(ui: &Ui, head: Rect) -> (Rect, Rect) {
    bottom_line(ui.painter(), head, tokens::border());
    let corner = head.min + vec2(tokens::SPACE_3, tokens::SPACE_2);
    let small = Rect::from_min_size(corner, vec2(tokens::TILE, tokens::TILE));
    let words = Rect::from_min_max(pos2(small.right() + tokens::SPACE_3, small.top()), head.max - vec2(12.0, 0.0));
    (small, words)
}

/// The name that can be changed, with a line under it. `right` = where the room for it ends.
pub(super) fn name(ui: &mut Ui, desk: &mut Desk, thing: Thing, words: Rect, right: f32) {
    let room = words.with_max_y(words.top() + LINE).with_max_x(right);
    rename::name(ui, desk, thing, room, Type::MenuStrong, tokens::TEXT);
    let line = words.with_max_y(words.top() + 23.0).with_min_x(words.left() - 4.0);
    bottom_line(ui.painter(), line, tokens::border());
}

/// The rows under the name.
pub(super) fn row(words: Rect, number: usize) -> Rect {
    let top = words.top() + 27.0 + LINE * number as f32;
    Rect::from_min_size(pos2(words.left(), top), vec2(words.width(), LINE))
}

pub fn show(ui: &mut Ui, desk: &mut Desk, layer: &Layer, head: Rect) {
    let id = ui.scope_id().with(("head", layer.id));
    menu_of_layer(ui, desk, head, id);
    let (small, words) = frame_of(ui, head);
    ui.painter().rect_filled(small, tokens::RADIUS, tokens::surface_raised());
    thumb(ui.painter(), desk, layer, small, true);
    color_of_layer(ui, desk, layer, small);
    let first = words.with_max_y(words.top() + LINE);
    let right = layer.shown_comp().map_or(words.right(), |c| crate::linked::show(ui, desk, first, Thing::Comp(c)));
    name(ui, desk, Thing::Layer(layer.id), words, right);
    parent(ui, desk, layer, row(words, 0));
    let kind = format!("name.{}", layer.kind.code());
    let left = row(words, 1);
    text(
        ui.painter(),
        left.left_center(),
        Align2::LEFT_CENTER,
        app_labels::text(&kind),
        Type::Label,
        tokens::TEXT_MUTED,
    );
    let seen = !matches!(layer.kind, LayerKind::Audio { .. } | LayerKind::Camera | LayerKind::Empty);
    if let Some(comp) = desk.app.comp().filter(|_| seen) {
        // What its letters or shapes take, where it has any.
        let around = desk.app.layer_box(layer.id).map(|[x0, y0, x1, y1]| [x1 - x0, y1 - y0]);
        let [w, h] = around.unwrap_or_else(|| desk.app.store.project().layer_size(comp, layer));
        let size = format!("{w:.0} \u{d7} {h:.0}");
        text(ui.painter(), left.right_center(), Align2::RIGHT_CENTER, size, Type::Number, tokens::TEXT_MUTED);
    }
}

/// A list to choose from, and beside it a line to pull to the parent.
fn parent(ui: &Ui, desk: &mut Desk, layer: &Layer, row: Rect) {
    let label = app_labels::text("layer.parent");
    let words = text(ui.painter(), row.left_center(), Align2::LEFT_CENTER, label, Type::Label, tokens::TEXT_MUTED);
    let button = Rect::from_center_size(row.right_center() - vec2(8.0, 0.0), vec2(20.0, 20.0));
    let id = ui.scope_id().with(("parent", layer.id));
    let list =
        Rect::from_min_max(pos2(words.right() + tokens::SPACE_2, row.top()), pos2(button.left() - 2.0, row.bottom()));
    let project = desk.app.store.project();
    let name = layer.parent.map(|p| app_labels::thing(project, Thing::Layer(p)));
    let name = name.unwrap_or_else(|| app_labels::text("layer.no_parent").to_owned());
    let response = small_dropdown(ui, id, list, &name);
    if response.clicked() {
        let at = pos2(response.rect.right() - tokens::PARENT_LIST, response.rect.bottom() + tokens::SPACE_1);
        layer_menus::parent(ui.ctx(), Some(at));
    }
    let look = ("command.layer.parent", app_labels::text("layer.pick_parent"));
    let Some(pointed) = whip(ui, desk, id.with("whip"), button, look) else { return };
    let named = pointed.name.and_then(|t| if let Thing::Layer(l) = t { Some(l) } else { None });
    if let Some(to) = pointed.layer.or(named).filter(|l| desk.app.possible_parents().contains(l)) {
        let done = desk.app.set_parent(Some(to));
        desk.check(done);
    }
}

fn menu_of_layer(ui: &Ui, desk: &mut Desk, head: Rect, id: app_ui_kit::Id) {
    let response = ui.interact(head, id, Sense::click());
    if let Some(at) = keys::menu_wanted(&response) {
        menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
    }
    menu::show(ui.ctx(), id, |m: &mut Menu<'_>| {
        m.command(desk, "layer.rename");
        if desk.app.selected().len() > 1 {
            m.command(desk, "name.number");
        }
        m.command(desk, "layer.label_colour");
        m.line();
        m.command(desk, "layer.parent");
        m.command(desk, "layer.clear_parent");
        m.line();
        m.command(desk, "layer.remove_all_effects");
        m.command_row(desk, "layer.delete", &Row { danger: true, ..Row::default() });
    });
}
