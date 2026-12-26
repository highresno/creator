//! What is done to picked nodes.

use super::board::{self, Board};
use super::place::What;
use super::shape::{has_name, has_width, is_partial, usual_width};
use super::view::CopiedNodes;
use super::{NodesRequest, a_graph, a_node, not_in_render};
use crate::needs::when;
use crate::{ActsOn, App, Command, LayoutRequest, Need, Reason, ViewRequest};
use app_project::graph::{Flow, NodeLook, Socket, Spot, kind};
use app_project::{Edit, EditError, Graph, GraphId, Item, ItemId, ParamKey};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The line under the pointer, or what is picked.
fn delete_pointed(app: &mut App) -> Result<(), EditError> {
    match app.session.nodes.over_line.take() {
        Some(line) => app.delete_line(&line),
        None => delete(app, "step.delete_nodes"),
    }
}

pub(super) fn commands() -> Vec<Command> {
    let on = |id: &str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    vec![
        on("nodes.delete", can_delete, delete_pointed),
        on("nodes.duplicate", can_copy, |app| {
            let nodes = to_copy(app);
            app.add_to_graph(What::Copies(nodes), None)
        }),
        on("nodes.copy", can_copy, |app| {
            copy(app);
            app.say_copied();
            Ok(())
        }),
        on("nodes.cut", can_copy, |app| {
            copy(app);
            delete(app, "nodes.cut")
        }),
        on("nodes.paste", can_paste, |app| {
            let Some(copied) = app.session.nodes.copied.clone() else { return Ok(()) };
            app.add_to_graph(What::Pasted(copied), None)
        }),
        on("nodes.move", can_move, pick_up),
        on("nodes.mute", |a| a_node(a, does_something), mute),
        on("nodes.solo", |a| not_in_render(a).and_then(|()| a_node(a, does_something)), solo),
        on(
            "nodes.menu_item",
            |a| a_node(a, has_lines),
            |app| {
                let menus = app.picked_nodes().into_iter().filter(|n| has_lines(n.kind.as_str()));
                app.add_menu_lines(&menus.map(|n| n.id).collect::<Vec<_>>())
            },
        ),
        on("nodes.show", can_show, |app| {
            let first = app.picked_nodes().first().map(|n| n.id);
            first.into_iter().for_each(|n| app.look_at(n));
            Ok(())
        }),
        on("nodes.select_all", |a| can_pick(a, everything), |app| pick(app, everything)),
        on("nodes.select_linked", can_pick_linked, |app| pick(app, linked)),
        on("nodes.link_picked", can_link, |app| {
            let (Some(graph), links) = (open(app), new_links(app)) else { return Ok(()) };
            app.store.edit("nodes.link_picked", app.place(), |e| {
                links.iter().try_for_each(|(from, to)| e.link(graph, from, to))
            })
        }),
        on("nodes.pull_out", can_pull_out, pull_out),
        on("nodes.arrange", has_nodes, |app| {
            let Some(graph) = open(app) else { return Ok(()) };
            let sizes = &app.session.nodes.sizes;
            let place = app.place();
            app.store.edit("nodes.arrange", place, |e| board::arrange(e, graph, sizes))
        }),
        on(
            "nodes.fold",
            |a| a_node(a, is_box),
            |app| switch(app, "nodes.fold", is_box, |l| l.folded, |l, on| l.folded = on),
        ),
        on(
            "nodes.hide_unused",
            |a| a_node(a, can_tidy),
            |app| {
                switch(app, "nodes.hide_unused", can_tidy, is_partial, |l, on| {
                    l.tidy = on;
                    l.only = l.only.take().filter(|_| on);
                })
            },
        ),
        on(
            "nodes.picture",
            |a| not_in_render(a).and_then(|()| a_node(a, gives_something)),
            |app| switch(app, "nodes.picture", gives_something, |l| l.picture, |l, on| l.picture = on),
        ),
        on(
            "nodes.time",
            |a| not_in_render(a).and_then(|()| a_node(a, gives_something)),
            |app| switch(app, "nodes.time", gives_something, |l| l.time, |l, on| l.time = on),
        ),
        on("nodes.reset_width", can_reset_width, |app| app.set_node_width(None)),
        on("nodes.label_colour", |a| a_node(a, |k| k != kind::REROUTE), |app| ask(app, NodesRequest::PickColor)),
        on(
            "nodes.rename",
            |a| a_node(a, has_name),
            |app| {
                let first = app.picked_nodes().into_iter().find(|n| has_name(n.kind.as_str()));
                let named = first.map(|n| super::shape::named(app.store.project(), n));
                app.requests.extend(named.map(ViewRequest::Rename));
                Ok(())
            },
        ),
        on("nodes.frame_selected", a_graph, |app| ask(app, NodesRequest::FramePicked)),
        on("nodes.frame_all", a_graph, |app| ask(app, NodesRequest::FrameAll)),
        on("nodes.enter", can_enter, enter),
        on("nodes.toggle_side", a_graph, |app| {
            app.session.nodes.side_closed ^= true;
            Ok(())
        }),
    ]
}

/// He can add lines to it with a button.
pub(super) fn has_lines(kind: &str) -> bool {
    kind::is_source(kind) || matches!(kind, kind::MENU | kind::NAME | kind::FILE)
}

fn open(app: &App) -> Option<GraphId> {
    app.shown_graph().map(|s| s.graph)
}

fn ask(app: &mut App, what: NodesRequest) -> Result<(), EditError> {
    app.requests.push(ViewRequest::Nodes(app.session.nodes.panel(), what));
    Ok(())
}

// ---------- which nodes ----------

fn has_nodes(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    when(app.open_graph().is_some_and(|g| !g.nodes().is_empty()), "graph_is_empty")
}

fn is_box(kind: &str) -> bool {
    !matches!(kind, kind::FRAME | kind::REROUTE)
}

fn can_tidy(kind: &str) -> bool {
    is_box(kind) && kind != kind::OUT
}

fn gives_something(kind: &str) -> bool {
    can_tidy(kind)
}

/// It works something out, so it can be off or alone.
fn does_something(kind: &str) -> bool {
    can_tidy(kind) && kind != kind::IN
}

fn is_end_of_repeat(kind: &str) -> bool {
    matches!(kind, kind::REPEAT_IN | kind::REPEAT_OUT)
}

fn picked(app: &App, fits: impl Fn(&str) -> bool) -> Vec<ItemId> {
    app.picked_nodes().into_iter().filter(|n| fits(n.kind.as_str())).map(|n| n.id).collect()
}

// ---------- delete, copy ----------

/// The Output stays, and so does the last Inputs node.
fn can_delete(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    if let Some(line) = &app.session.nodes.over_line {
        return app.can_delete_line(line);
    }
    can_delete_picked(app)
}

fn can_delete_picked(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    let picked = app.picked_nodes();
    when(!picked.is_empty(), "no_node_selected")?;
    let count = |nodes: &[&Item]| nodes.iter().filter(|n| n.kind.as_str() == kind::IN).count();
    let all = app.open_graph().map(|g| g.nodes().iter().collect::<Vec<_>>()).unwrap_or_default();
    let others = picked.iter().any(|n| !matches!(n.kind.as_str(), kind::IN | kind::OUT));
    let views = count(&picked);
    when(others || views > 1 || views == 1 && count(&all) > 1, "not_for_this_node")
}

fn delete(app: &mut App, step: &'static str) -> Result<(), EditError> {
    let Some(graph) = open(app) else { return Ok(()) };
    let nodes = picked(app, |_| true).into_iter().collect();
    app.store.edit(step, app.place(), |e| e.delete_nodes(graph, &nodes))?;
    app.pick_nodes([]);
    Ok(())
}

fn can_copy(app: &App) -> Result<(), Reason> {
    a_node(app, |k| k != kind::OUT)
}

/// The picked nodes, both ends of a repeat, and what lies in a picked frame.
fn to_copy(app: &App) -> BTreeSet<ItemId> {
    let Some(board) = app.board() else { return BTreeSet::new() };
    let nodes = board.with_framed(&picked(app, |_| true).into_iter().collect());
    let nodes = Edit::with_mates(app.store.project(), board.graph.id, &nodes);
    nodes.into_iter().filter(|n| !board.graph.is_kind(*n, kind::OUT)).collect()
}

fn copy(app: &mut App) {
    let Some(graph) = open(app) else { return };
    let (project, nodes) = (Arc::clone(app.store.project()), to_copy(app));
    let named = |n: &ItemId| project.item(*n).map(|n| super::shape::named(&project, n));
    app.copied_names = Some(app.names_of(nodes.iter().filter_map(named)));
    app.session.nodes.copied = Some(CopiedNodes { project, graph, nodes });
}

fn can_paste(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    let project = app.store.project();
    let open = open(app);
    let has_room = |n: &&Item| app.open_graph().is_some_and(|g| g.may_hold(n.kind.as_str()));
    let fits = |c: &CopiedNodes| {
        let home = c.project.graph(c.graph);
        let mut nodes = home.into_iter().flat_map(|g| g.nodes()).filter(|n| c.nodes.contains(&n.id)).filter(has_room);
        // A group does not go into itself.
        nodes.any(|n| c.project.graph_of(n).zip(open).is_none_or(|(inner, open)| !project.graph_holds(inner, open)))
    };
    let copied = app.session.nodes.copied.as_ref().ok_or(Reason("nothing_copied"))?;
    when(fits(copied), "not_in_itself")
}

/// They follow the pointer.
fn pick_up(app: &mut App) -> Result<(), EditError> {
    let all: BTreeSet<ItemId> = picked(app, |_| true).into_iter().collect();
    let Some((board, at)) = app.board().zip(app.session.nodes.pointer) else { return Ok(()) };
    let nodes = board.with_framed(&all);
    let (graph, Some(anchor)) = (board.graph.id, all.first().copied()) else { return Ok(()) };
    let what = What::Moved { anchor, nodes };
    app.session.nodes.placing = Some(super::Placing { graph, what, pulled: None, from: at, number: None });
    Ok(())
}

fn can_move(app: &App) -> Result<(), Reason> {
    a_node(app, |_| true)?;
    when(app.session.nodes.pointer.is_some(), "not_over_nodes")
}

// ---------- on, off, alone, shown ----------

/// One of them is on: all go off.
fn mute(app: &mut App) -> Result<(), EditError> {
    let nodes = picked(app, does_something);
    let project = app.store.project();
    let on = !nodes.iter().any(|n| project.item(*n).is_some_and(|i| i.enabled));
    app.store.edit("step.switch_part", app.place(), |e| {
        nodes.iter().try_for_each(|n| {
            e.item(*n)?.enabled = on;
            Ok(())
        })
    })
}

/// Again on the same nodes ends it.
fn solo(app: &mut App) -> Result<(), EditError> {
    let nodes: BTreeSet<ItemId> = picked(app, does_something).into_iter().collect();
    let solo = &mut app.session.nodes.solo;
    *solo = if *solo == nodes { BTreeSet::new() } else { nodes };
    Ok(())
}

fn can_show(app: &App) -> Result<(), Reason> {
    not_in_render(app)?;
    a_node(app, gives_something)?;
    let first = app.picked_nodes().first().is_some_and(|n| gives_something(n.kind.as_str()));
    when(first, "not_for_this_node")?;
    when(app.shown_graph().is_some_and(|s| s.effect.is_some()), "no_layer_selected")
}

impl App {
    /// The viewer shows what comes out of this node; once more its next output, and after the last the graph again.
    pub fn look_at(&mut self, node: ItemId) {
        let Some((shown, project)) = self.shown_graph().zip(Some(self.store.project())) else { return };
        let Some(wiring) = project.wiring(shown.graph) else { return };
        let outs: Vec<ParamKey> = wiring.ports_out(node).into_iter().map(|p| p.key).collect();
        let spot = shown.spot(node);
        let now = self.session.nodes.looked_at.as_ref().filter(|(s, _)| *s == spot);
        let place = now.and_then(|(_, key)| outs.iter().position(|o| o == key));
        let next = outs.into_iter().nth(place.map_or(0, |p| p + 1));
        self.session.nodes.looked_at = next.map(|key| (spot, key));
    }

    /// The node the viewer shows, and the effect it is in, when that is still there.
    pub fn looked_at(&self) -> Option<(ItemId, Spot, ParamKey)> {
        let (spot, key) = self.session.nodes.looked_at.clone()?;
        let shown = self.shown_graph()?;
        let project = self.store.project();
        let graph = spot.path.iter().try_fold(shown.root, |g, n| project.graph_of(project.graph(g)?.node(*n)?))?;
        project.graph(graph)?.node(spot.node)?;
        Some((shown.effect?, spot, key))
    }

    /// The effect whose graph is open, and where to look for what this node gives first.
    pub fn output_of(&self, spot: &Spot) -> Option<(ItemId, ParamKey, NodeLook)> {
        let shown = self.shown_graph()?;
        let out = self.store.project().wiring(shown.graph)?.ports_out(spot.node).into_iter().next()?.key;
        Some((shown.effect?, out, self.open_graph()?.look(spot.node)))
    }

    /// All picked nodes that can have a width get this one, `None` = as wide as they were made.
    pub fn set_node_width(&mut self, width: Option<f64>) -> Result<(), EditError> {
        let Some(graph) = open(self) else { return Ok(()) };
        let nodes = picked(self, has_width);
        self.store.edit("nodes.reset_width", self.place(), |e| wide(e, graph, &nodes, width))
    }

    /// `None` = without a colour.
    pub fn color_nodes(&mut self, color: Option<&str>) -> Result<(), EditError> {
        let Some(graph) = open(self) else { return Ok(()) };
        let nodes = picked(self, |k| k != kind::REROUTE);
        self.store.edit("nodes.label_colour", self.place(), |e| {
            looks(e, graph, &nodes, |look| look.color = color.map(Into::into))
        })
    }
}

/// The usual width is not kept, so a node follows when that changes.
pub(super) fn wide(e: &mut Edit<'_>, graph: GraphId, nodes: &[ItemId], width: Option<f64>) -> Result<(), EditError> {
    for node in nodes {
        let usual = e.project().graph(graph).and_then(|g| g.node(*node)).map(|n| usual_width(n.kind.as_str()));
        looks(e, graph, &[*node], |look| look.width = width.filter(|w| Some(*w) != usual))?;
    }
    Ok(())
}

/// Nothing is kept about a node that looks as it was made.
fn looks(e: &mut Edit<'_>, graph: GraphId, nodes: &[ItemId], change: impl Fn(&mut NodeLook)) -> Result<(), EditError> {
    let home = e.graph(graph)?;
    for node in nodes {
        change(home.looks.entry(*node).or_default());
    }
    home.looks.retain(|_, look| *look != NodeLook::default());
    Ok(())
}

/// All get the same: on when one of them is off.
fn switch(
    app: &mut App,
    step: &'static str,
    fits: fn(&str) -> bool,
    is_on: fn(&NodeLook) -> bool,
    set: fn(&mut NodeLook, bool),
) -> Result<(), EditError> {
    let (Some(graph), nodes) = (app.open_graph().cloned(), picked(app, fits)) else { return Ok(()) };
    let on = !nodes.iter().all(|n| is_on(&graph.look(*n)));
    app.store.edit(step, app.place(), |e| looks(e, graph.id, &nodes, |look| set(look, on)))
}

fn can_reset_width(app: &App) -> Result<(), Reason> {
    a_node(app, has_width)?;
    let set = app.open_graph().is_some_and(|g| picked(app, has_width).iter().any(|n| g.look(*n).width.is_some()));
    when(set, "already_there")
}

// ---------- picking ----------

fn everything(graph: &Graph, _: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
    graph.nodes().iter().map(|n| n.id).collect()
}

/// Everything that hangs together with the picked ones.
fn linked(graph: &Graph, picked: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
    let mut all = picked.clone();
    loop {
        let one_end = graph.links.iter().filter(|l| all.contains(&l.from.node) != all.contains(&l.to.node));
        let new: Vec<_> = one_end.flat_map(|l| [l.from.node, l.to.node]).collect();
        if new.is_empty() {
            return all;
        }
        all.extend(new);
    }
}

type Grow = fn(&Graph, &BTreeSet<ItemId>) -> BTreeSet<ItemId>;

fn grown(app: &App, grow: Grow) -> (BTreeSet<ItemId>, BTreeSet<ItemId>) {
    let now: BTreeSet<ItemId> = picked(app, |_| true).into_iter().collect();
    let then = app.open_graph().map(|g| grow(g, &now)).unwrap_or_default();
    (now, then)
}

fn can_pick(app: &App, grow: Grow) -> Result<(), Reason> {
    a_graph(app)?;
    let (now, then) = grown(app, grow);
    when(now != then, "already_selected")
}

fn can_pick_linked(app: &App) -> Result<(), Reason> {
    a_node(app, |_| true)?;
    can_pick(app, linked)
}

fn pick(app: &mut App, grow: Grow) -> Result<(), EditError> {
    let (_, then) = grown(app, grow);
    app.pick_nodes(then);
    Ok(())
}

// ---------- wires ----------

/// From left to right: the first output that fits the first free socket of the next node.
fn new_links(app: &App) -> Vec<(Socket, Socket)> {
    let Some(Board { wiring, graph, .. }) = app.board() else { return Vec::new() };
    let mut nodes = picked(app, |k| k != kind::FRAME);
    nodes.sort_by(|a, b| graph.place(*a)[0].total_cmp(&graph.place(*b)[0]));
    let between = |a: ItemId, b: ItemId| {
        let outs = wiring.ports_out(a).into_iter().map(|p| Socket::new(a, p.key.as_str()));
        let free: Vec<(Socket, Flow)> =
            wiring.sockets_in(b).into_iter().filter(|(s, _)| wiring.link_to(s).is_none()).collect();
        outs.into_iter().find_map(|out| {
            let flow = wiring.flow_out(&out);
            let fits = free.iter().find(|(s, wanted)| flow.is_near(*wanted) && wiring.may_link(&out, s));
            fits.map(|(s, _)| (out.clone(), s.clone()))
        })
    };
    nodes.windows(2).filter_map(|pair| if let [a, b] = pair { between(*a, *b) } else { None }).collect()
}

fn can_link(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    when(picked(app, |k| k != kind::FRAME).len() > 1, "select_several")?;
    when(!new_links(app).is_empty(), "nothing_to_link")
}

fn in_a_chain(app: &App) -> Vec<ItemId> {
    let Some(board) = app.board() else { return Vec::new() };
    let fits = |k: &str| (does_something(k) || k == kind::REROUTE) && !is_end_of_repeat(k);
    picked(app, fits).into_iter().filter(|n| !board.is_free(*n)).collect()
}

fn can_pull_out(app: &App) -> Result<(), Reason> {
    a_node(app, |_| true)?;
    when(!in_a_chain(app).is_empty(), "not_in_a_chain")
}

/// Their neighbours are joined, and they lie under the chain.
fn pull_out(app: &mut App) -> Result<(), EditError> {
    let nodes = in_a_chain(app);
    let Some(board) = app.board() else { return Ok(()) };
    let graph = board.graph.id;
    let down: Vec<_> = nodes.iter().map(|n| (*n, board::grid_up(board.size(*n)[1] + 40.0))).collect();
    app.store.edit("nodes.pull_out", app.place(), |e| {
        down.iter().try_for_each(|(node, down)| {
            e.detach(graph, *node)?;
            board::shift(e, graph, [*node], [0.0, *down])
        })
    })
}

// ---------- in and out of groups ----------

fn picked_group(app: &App) -> Option<ItemId> {
    match app.picked_nodes().as_slice() {
        [one] if one.kind.as_str() == kind::GROUP => Some(one.id),
        _ => None,
    }
}

fn can_enter(app: &App) -> Result<(), Reason> {
    let inside = app.shown_graph().is_some_and(|s| s.is_inside());
    when(inside || picked_group(app).is_some() || app.layout.areas > 1, "only_panel")
}

/// Into the picked group, else out of the open one; else the panel gets large, as everywhere.
fn enter(app: &mut App) -> Result<(), EditError> {
    let depth = app.shown_graph().map_or(0, |s| s.path.len());
    match picked_group(app) {
        Some(group) => app.enter_group(group),
        None if depth > 0 => app.leave_group(depth - 1),
        None => app.requests.push(ViewRequest::Layout(LayoutRequest::Maximize)),
    }
    Ok(())
}
