//! Which graph: its name, how many use it, and the list of all graphs. In the head of the panel, and in Properties for
//! an effect that is a graph.

use crate::assets::kind_icon;
use app_commands::assets::{AssetKind, AssetPlace, Kept};
use app_project::{GraphId, ItemId, Thing};
use app_ui_kit::buttons::{Button, Look, command_button, count, tip, word_button};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{frame, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Id, Rect, Sense, Ui, icons, pos2, rename, vec2};

/// `chosen` = the graph it is about. `of` = the effect that uses it; `None` = in the head of the panel: with edges, and
/// the button that keeps it open.
pub(crate) fn show(ui: &mut Ui, desk: &mut Desk, room: Rect, chosen: Option<GraphId>, of: Option<ItemId>) {
    let id = ui.scope_id().with(("which_graph", of));
    let in_head = of.is_none();
    let in_render = desk.app.session.nodes.in_render();
    let new = if in_render { "render.new_setup" } else { "nodes.new_graph" };
    let has_kept = desk.app.library.iter().any(|(_, kept)| may_be_chosen(kept, in_render, of));
    let has_any = desk.app.store.project().graphs().any(|g| g.makes_files == in_render) || has_kept;
    if !has_any {
        let words = desk.name_of(new);
        let wide = app_ui_kit::paint::width(ui.painter(), &words, Type::Label) + 2.0 * tokens::SPACE_3;
        let button = Rect::from_center_size(room.center(), vec2(wide, tokens::CONTROL));
        if word_button(ui, id.with("first"), button, &words, false).clicked() {
            desk.run(new);
        }
        return;
    }
    let buttons: &[(&str, &str)] =
        &[("plus", new), ("copy", "nodes.duplicate_graph"), ("command.nodes.pin", "nodes.pin")];
    let buttons = if in_head && !in_render { buttons } else { buttons.get(..2).unwrap_or_default() };
    let mut right = room.right();
    for (icon, command) in buttons.iter().rev() {
        let rect = Rect::from_min_size(
            pos2(right - tokens::CONTROL, room.center().y - tokens::CONTROL / 2.0),
            vec2(tokens::CONTROL, tokens::CONTROL),
        );
        let is_on = *command == "nodes.pin" && desk.app.session.nodes.pinned.is_some();
        let (look, color) = if in_head { (Look::Tile, tokens::TEXT_MUTED) } else { (Look::Plain, tokens::TEXT) };
        let button = Button::new(icon).look(look).color(color).on(is_on);
        if let Some(effect) = of {
            let words = desk.name_of(command);
            if tip(button.show(ui, id.with(icon), rect), &words, None).clicked() {
                let is_new = *command == "nodes.new_graph";
                let app = &mut desk.app;
                let done = if is_new { app.new_graph_on(effect) } else { app.copy_graph_of(of) };
                desk.check(done);
            }
        } else {
            command_button(ui, desk, button, command, rect);
        }
        if in_head && !is_on {
            frame(ui.painter(), rect, tokens::RADIUS, tokens::BORDER_CONTROL);
        }
        right = rect.left() - tokens::SPACE_1;
    }
    if let (Some(graph), false) = (chosen, in_head) {
        right = crate::linked::show(ui, desk, room.with_max_x(right), Thing::Graph(graph));
    }
    let field = Rect::from_min_max(
        pos2(room.left(), room.center().y - tokens::CONTROL / 2.0),
        pos2(right, room.center().y + tokens::CONTROL / 2.0),
    );
    name(ui, desk, id, (field, of), chosen);
    list(ui, desk, id, (chosen, of));
}

fn name(ui: &mut Ui, desk: &mut Desk, id: Id, (field, of): (Rect, Option<ItemId>), chosen: Option<GraphId>) {
    let in_head = of.is_none();
    let response = ui.interact(field, id.with("field"), Sense::click());
    let painter = ui.painter();
    let ground = if response.hovered() { tokens::surface_overlay() } else { tokens::surface_raised() };
    if in_head || response.hovered() {
        painter.rect_filled(field, tokens::RADIUS, ground);
    }
    if in_head {
        frame(painter, field, tokens::RADIUS, tokens::BORDER_CONTROL);
    }
    let pad = if in_head { tokens::SPACE_2 } else { 0.0 };
    let mut inside = field.with_min_x(field.left() + pad).with_max_x(field.right() - tokens::SPACE_2);
    let arrow = inside.right_center() - vec2(tokens::ICON_SMALL / 2.0, 0.0);
    icons::icon(painter, "chevron_down", arrow, tokens::ICON_SMALL, tokens::TEXT_MUTED);
    inside.max.x -= tokens::ICON_SMALL + tokens::SPACE_1;
    let mut on_other = false;
    match chosen {
        Some(graph) => {
            let users = desk.app.store.project().users(graph).len();
            if users > 1 {
                let badge = count(ui, id.with("users"), inside.right_center(), users);
                inside.max.x = badge.rect.left() - tokens::SPACE_1;
                on_other = badge.hovered();
                if tip(badge, app_labels::text("nodes.own_copy"), None).clicked() {
                    let done = desk.app.copy_graph_of(of);
                    desk.check(done);
                }
            }
            rename::name(ui, desk, Thing::Graph(graph), inside, Type::Label, tokens::TEXT);
        }
        None => {
            let is_files = desk.app.session.nodes.in_render();
            let words = app_labels::text(if is_files { "nodes.choose_render" } else { "nodes.choose" });
            text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT_MUTED);
        }
    }
    if response.clicked() && !on_other {
        menu::open_below(ui, id, field);
    }
}

fn list(ui: &Ui, desk: &mut Desk, id: Id, (chosen, of): (Option<GraphId>, Option<ItemId>)) {
    // A group is used by a node, never by a layer.
    let may_be = |is_group: bool| of.is_none() || !is_group;
    menu::searched(ui.ctx(), id, |m, typed| {
        let project = std::sync::Arc::clone(desk.app.store.project());
        let fits = |name: &str| app_labels::find::fits(name, typed).is_some();
        let in_render = desk.app.session.nodes.in_render();
        for graph in project.graphs().filter(|g| g.makes_files == in_render && may_be(g.is_group())) {
            let words = app_labels::thing(&project, Thing::Graph(graph.id));
            if !fits(&words) {
                continue;
            }
            let icon = match graph.is_group() {
                true => "command.nodes.group",
                false if in_render => "panel_render",
                false => "command.effect.effect_nodes",
            };
            let users = project.users(graph.id).len();
            let current = chosen == Some(graph.id);
            let row = Row { words: &words, icon: Some(icon), current, users, cross: true, ..Row::default() };
            let done = match m.row(&row) {
                Pointed::Chosen => desk.app.choose_graph(graph.id, of),
                Pointed::Crossed => desk.app.delete_graph(graph.id),
                _ => continue,
            };
            desk.check(done);
        }
        let linked = desk.app.session.assets.view.linked;
        // What is linked here already stands among those of the project.
        let is_here = |number: &str| linked && project.assets().any(|(_, l)| l.linked && *l.number == *number);
        let kept = desk.app.assets_in(&AssetPlace::All).into_iter().filter(|n| !is_here(n));
        let kept: Vec<_> = kept.filter_map(|n| desk.app.library.get(&n).cloned().map(|k| (n, k))).collect();
        let mut rest = kept.iter().filter(|(_, k)| may_be_chosen(k, in_render, of) && fits(&k.name())).peekable();
        if rest.peek().is_some() {
            m.line();
            m.heading(app_labels::text("editor.assets"));
        }
        let about = app_labels::text(if linked { "assets.linked" } else { "assets.own_copy" });
        for (number, kept) in rest {
            let (words, icon) = (kept.name(), kind_icon(kept.kind()));
            if m.row(&Row { words: &words, icon: Some(icon), about, ..Row::default() }) == Pointed::Chosen {
                let done = desk.app.choose_kept(number, of);
                desk.check(done);
            }
        }
    });
}

/// Something from the library that can be the graph here.
fn may_be_chosen(kept: &Kept, in_render: bool, of: Option<ItemId>) -> bool {
    match kept.kind() {
        AssetKind::Comp => false,
        AssetKind::Effect => !in_render,
        AssetKind::Group => !in_render && of.is_none(),
        AssetKind::Workflow | AssetKind::Setup => in_render,
    }
}
