//! The menus on the canvas: of nodes, of a line on a node, and of the canvas itself.

use super::floating_id;
use app_commands::nodes::shape::{self, has_name};
use app_commands::nodes::{Line, ShownGraph};
use app_project::graph::kind;
use app_project::{GraphId, ItemId};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2, Ui, lines, rename, tokens};

fn nodes(desk: &Desk) -> Id {
    floating_id(desk, "menu_of_nodes")
}

fn canvas(desk: &Desk) -> Id {
    floating_id(desk, "menu_of_canvas")
}

/// The line on a node the pointer is on, for the menu that may open there.
type PointedLine = (ItemId, GraphId, Line);

fn pointed() -> Id {
    Id::unique("pointed_line_of_node")
}

pub(super) fn point_at_line(ui: &Ui, node: ItemId, graph: GraphId, line: Line) {
    let now: (u64, PointedLine) = (ui.ctx().cumulative_pass_nr(), (node, graph, line));
    ui.ctx().data_mut(|d| d.insert_temp(pointed(), now));
}

/// On a node; a line of it that he points at has its own rows first.
pub(super) fn open(ctx: &Context, desk: &Desk, node: ItemId, at: Pos2) {
    let now = ctx.cumulative_pass_nr();
    let line = ctx.data(|d| d.get_temp::<(u64, PointedLine)>(pointed()));
    let line = line.filter(|(when, (on, ..))| *when == now && *on == node).map(|(_, line)| line);
    let id = nodes(desk);
    ctx.data_mut(|d| d.insert_temp(id, (node, line)));
    menu::open(ctx, id, at, tokens::MENU_MIN_WIDTH);
}

pub(super) fn open_board(ctx: &Context, desk: &Desk, at: Pos2) {
    menu::open(ctx, canvas(desk), at, tokens::MENU_MIN_WIDTH);
}

pub(super) fn show(ctx: &Context, desk: &mut Desk, shown: &ShownGraph) {
    menu::show(ctx, canvas(desk), |m| {
        for id in ["nodes.palette", "nodes.paste"] {
            m.command(desk, id);
        }
        if desk.app.session.nodes.in_render() {
            m.line();
            m.command(desk, "render.add_comp");
            m.command(desk, "render.start_all");
        }
        m.line();
        for id in ["nodes.arrange", "nodes.add_frame", "nodes.select_all", "nodes.frame_all"] {
            m.command(desk, id);
        }
    });
    let Some((node, line)) = ctx.data(|d| d.get_temp::<(ItemId, Option<PointedLine>)>(nodes(desk))) else { return };
    let Some(item) = desk.app.store.project().graph(shown.graph).and_then(|g| g.node(node)).cloned() else { return };
    let kind = item.kind.as_str();
    menu::show(ctx, nodes(desk), |m| {
        if let Some((_, graph, line)) = &line {
            line_rows(m, ctx, desk, (*graph, line), (shown.graph, node));
        }
        match kind {
            kind::GROUP => group_rows(m, desk, node, &item),
            kind::FILE => {
                for id in ["render.start_picked", "render.cancel", "render.choose_place", "render.show_file"] {
                    m.command(desk, id);
                }
                m.line();
            }
            kind::CROP => {
                m.command(desk, "render.share_frame");
                m.line();
            }
            kind::IN => {
                m.command(desk, "nodes.duplicate");
                m.command(desk, "nodes.hide_unused");
                m.line();
            }
            _ => {}
        }
        let is_group = desk.app.store.project().graph(shown.graph).is_some_and(|g| g.is_group());
        if is_group && !matches!(kind, kind::IN | kind::OUT) {
            m.command(desk, "nodes.separate");
        }
        if has_name(kind) && kind != kind::GROUP {
            m.command(desk, "nodes.rename");
            number_names(m, desk);
        }
        m.command(desk, "nodes.label_colour");
        let look = desk.app.store.project().graph(shown.graph).map(|g| g.look(node)).unwrap_or_default();
        if !desk.app.session.nodes.in_render() && !matches!(kind, kind::OUT | kind::FRAME | kind::REROUTE) {
            let word = |on: bool, a: &'static str, b: &'static str| app_labels::text(if on { a } else { b });
            let words = word(look.picture, "in_menu.nodes.picture_off", "in_menu.nodes.picture_on");
            m.command_row(desk, "nodes.picture", &Row { words, ..Row::default() });
            let words = word(look.time, "in_menu.nodes.time_off", "in_menu.nodes.time_on");
            m.command_row(desk, "nodes.time", &Row { words, ..Row::default() });
        }
        if look.width.is_some() && shape::has_width(kind) {
            m.command(desk, "nodes.reset_width");
        }
        m.line();
        if kind == kind::FRAME {
            let nodes = desk.app.framed_by(node);
            let words = app_labels::text("in_menu.nodes.fit_frame");
            if m.row(&Row { words, grey: nodes.is_empty(), ..Row::default() }) == Pointed::Chosen {
                let done = desk.app.fit_frame(node);
                desk.check(done);
            }
        } else {
            for id in ["nodes.pull_out", "nodes.arrange", "nodes.add_frame"] {
                m.command(desk, id);
            }
        }
        m.line();
        m.command_row(desk, "nodes.delete", &Row { danger: true, ..Row::default() });
    });
}

/// One name has nothing to count.
fn number_names(m: &mut Menu<'_>, desk: &mut Desk) {
    if desk.app.picked_nodes().len() > 1 {
        m.command(desk, "name.number");
    }
}

fn group_rows(m: &mut Menu<'_>, desk: &mut Desk, node: ItemId, item: &app_project::Item) {
    let project = desk.app.store.project();
    let users = project.graph_of(item).map_or(0, |g| project.users(g).len());
    m.command_row(desk, "nodes.enter", &Row { words: app_labels::text("in_menu.nodes.enter"), ..Row::default() });
    m.command(desk, "nodes.rename");
    number_names(m, desk);
    let own = Row { words: app_labels::text("nodes.own_copy"), grey: users < 2, ..Row::default() };
    if m.row(&own) == Pointed::Chosen {
        let done = desk.app.copy_group_of(node);
        desk.check(done);
    }
    m.command(desk, "nodes.ungroup");
    m.command(desk, "nodes.insert_group");
    for id in ["nodes.library_save", "nodes.library_update", "nodes.update_linked", "nodes.make_own"] {
        m.command(desk, id);
    }
    m.line();
}

/// Rename, move, delete: the rows about one line.
fn line_rows(
    m: &mut Menu<'_>,
    ctx: &Context,
    desk: &mut Desk,
    (graph, line): (GraphId, &Line),
    (open, node): (GraphId, ItemId),
) {
    let Some((words, place, many)) = place_of(desk, graph, line) else { return };
    if m.row(&Row { words: app_labels::text("in_menu.layer.rename"), ..Row::default() }) == Pointed::Chosen {
        rename::start_word(ctx, lines::id(graph, line), &words);
    }
    // Only its name can be changed from outside a group.
    let is_open = graph == open;
    if let (true, Line::Input(key)) = (is_open, line)
        && m.row(&Row { words: app_labels::text("nodes.copy_single"), ..Row::default() }) == Pointed::Chosen
    {
        let board = desk.app.board();
        let at = board.map(|b| (b.graph.place(node), b.width(node))).unwrap_or_default();
        let done = desk.app.show_input_at(key, [at.0[0] + at.1 + 48.0, at.0[1]]);
        desk.check(done);
    }
    if is_open && !matches!(line, Line::Input(_)) {
        for (label, by, grey) in [("nodes.move_up", -1, place == 0), ("nodes.move_down", 1, place + 1 == many)] {
            let row = Row { words: app_labels::text(label), grey, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                let done = desk.app.move_line(line, by);
                desk.check(done);
            }
        }
        let words = format!("{} {words}", app_labels::text("in_menu.layer.delete"));
        let grey = matches!(line, Line::Of(..)) && many < 2;
        if m.row(&Row { words: &words, grey, danger: true, ..Row::default() }) == Pointed::Chosen {
            let done = desk.app.delete_line(line);
            desk.check(done);
        }
    }
    m.line();
}

/// What it is called, which one in its list it is, and how many there are.
fn place_of(desk: &Desk, graph: GraphId, line: &Line) -> Option<(String, usize, usize)> {
    let home = desk.app.store.project().graph(graph)?;
    let words = |n: &app_project::Name| app_labels::name(n, None);
    match line {
        Line::Input(key) => home.input(key.as_str()).map(|i| (words(&i.name), 0, 1)),
        Line::Section(key) => home.section(key.as_str()).map(|s| (words(&s.name), 0, 1)),
        Line::Output(_) | Line::Of(..) => {
            let (list, key) = match line {
                Line::Of(node, key) => (home.list(*node), key),
                Line::Output(key) => (home.outputs.as_deref().unwrap_or_default(), key),
                _ => return None,
            };
            let at = list.iter().position(|e| e.key == *key)?;
            Some((words(&list.get(at)?.name), at, list.len()))
        }
    }
}
