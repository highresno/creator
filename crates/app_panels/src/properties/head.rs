//! What the layer is: its picture, its name, what it hangs on, how large it is.

use crate::layer_menus;
use crate::thumb::thumb;
use app_project::{Address, Family, Layer, LayerKind, Thing};
use app_ui_kit::buttons::small_dropdown;
use app_ui_kit::menu::{self, Menu, Row};
use app_ui_kit::paint::{bottom_line, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::whip::whip;
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, pos2, rename, vec2};
use app_ui_kit::{fields, keys};

const LINE: f32 = 18.0;

/// A click on the picture of a plain or a drawn layer changes its colour, on all that are picked.
fn color_of_layer(ui: &Ui, desk: &mut Desk, layer: &Layer, small: Rect) {
    let at = match layer.kind {
        LayerKind::Solid => Address::layer(layer.id, "solid_color"),
        LayerKind::Vector => {
            let Some(shape) = layer.items.of(Family::Shape).iter().find(|s| s.params.get("fill_color").is_some())
            else {
                return;
            };
            Address::new(Thing::Item(shape.id), "fill_color")
        }
        _ => return,
    };
    let id = ui.scope_id().with(("layer_color", layer.id));
    if ui.interact(small, id, Sense::click()).clicked() {
        fields::pick(ui.ctx(), desk, &at, id, small);
    }
}

pub fn show(ui: &mut Ui, desk: &mut Desk, layer: &Layer, head: Rect) {
    bottom_line(ui.painter(), head, tokens::BORDER);
    let id = ui.scope_id().with(("head", layer.id));
    menu_of_layer(ui, desk, head, id);
    let small =
        Rect::from_min_size(head.min + vec2(tokens::SPACE_3, tokens::SPACE_2), vec2(tokens::TILE, tokens::TILE));
    ui.painter().rect_filled(small, tokens::RADIUS, tokens::SURFACE_RAISED);
    thumb(ui.painter(), desk, layer, small, true);
    color_of_layer(ui, desk, layer, small);
    let words = Rect::from_min_max(pos2(small.right() + tokens::SPACE_3, small.top()), head.max - vec2(12.0, 0.0));
    let name = words.with_max_y(words.top() + LINE);
    rename::name(ui, desk, Thing::Layer(layer.id), name, Type::MenuStrong, tokens::TEXT);
    let line = words.with_max_y(words.top() + 23.0).with_min_x(words.left() - 4.0);
    bottom_line(ui.painter(), line, tokens::BORDER);
    let row =
        |i: f32| Rect::from_min_size(pos2(words.left(), words.top() + 27.0 + LINE * i), vec2(words.width(), LINE));
    parent(ui, desk, layer, row(0.0));
    let kind = format!("name.{}", layer.kind.code());
    let left = row(1.0);
    text(
        ui.painter(),
        left.left_center(),
        Align2::LEFT_CENTER,
        app_labels::text(&kind),
        Type::Label,
        tokens::TEXT_MUTED,
    );
    let seen = !matches!(layer.kind, LayerKind::Audio { .. });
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
    let Some(pointed) = whip(ui, desk, id.with("whip"), button, app_labels::text("layer.pick_parent")) else { return };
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
        m.command(desk, "name.number");
        m.command(desk, "layer.label_colour");
        m.line();
        m.command(desk, "layer.parent");
        m.command(desk, "layer.clear_parent");
        m.line();
        m.command(desk, "layer.remove_all_effects");
        m.command_row(desk, "layer.delete", &Row { danger: true, ..Row::default() });
    });
}
