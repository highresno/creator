//! Nodes: the commands, and what a panel with nodes needs to know that is not drawing. All sizes are in the canvas of
//! the graph; the panel only turns them into places on the screen.

mod adding;
mod assets;
pub mod board;
mod by_hand;
mod editing;
mod graphs;
mod groups;
pub mod library;
mod lists;
mod place;
pub mod shape;
mod view;
pub mod wire;
mod wired;

use crate::needs::when;
use crate::{App, Command, Reason};

pub use adding::first_graph;
pub use adding::{Offer, OfferFrom, OfferOf};
pub use board::Board;
pub use by_hand::{Cut, is_new, makes_loop, may_join};
pub use library::Library;
pub use lists::Line;
pub use place::{Hand, Hanging, Placing, Pulled, Way, What};
pub use view::{CopiedNodes, NodeViews, NodesView, ShownGraph};
pub use wired::Wired;
pub(crate) use wired::WiredValues;

/// What only the panel can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodesRequest {
    /// The list of everything that can be added.
    Palette,
    /// The same, to put in the place of the picked nodes.
    Swap,
    /// The list of what is in the library, to take something out.
    TakeFromLibrary,
    /// A label colour for the picked nodes.
    PickColor,
    FramePicked,
    FrameAll,
}

pub fn commands() -> Vec<Command> {
    let changing = [adding::commands(), editing::commands(), graphs::commands(), groups::commands(), wired::commands()];
    let changing = changing.into_iter().flatten().map(|command| {
        if LEAVE_IT_AS_IT_IS.contains(&command.id.as_str()) { command } else { command.when_also(not_linked) }
    });
    changing.chain(assets::commands()).collect()
}

/// These change nothing in the graph that is open, so they are for a linked one too.
const LEAVE_IT_AS_IT_IS: &[&str] = &[
    "nodes.copy",
    "nodes.delete_graph",
    "nodes.duplicate_graph",
    "nodes.enter",
    "nodes.frame_all",
    "nodes.frame_selected",
    "nodes.new_graph",
    "nodes.open_panel",
    "nodes.pin",
    "nodes.select_all",
    "nodes.select_linked",
    "nodes.show",
    "nodes.solo",
    "nodes.toggle_side",
];

/// What is open is his own to change, and not as the library has it.
fn not_linked(app: &App) -> Result<(), Reason> {
    let graph = app.shown_graph().map(|s| s.graph);
    when(graph.is_none_or(|g| !app.is_locked_graph(g)), "linked")
}

fn a_graph(app: &App) -> Result<(), Reason> {
    when(app.shown_graph().is_some(), "no_nodes")
}

/// For what is only about a graph on a layer.
fn not_in_render(app: &App) -> Result<(), Reason> {
    when(!app.session.nodes.in_render(), "not_in_render")
}

/// Is one of the picked nodes of a kind this works on?
fn a_node(app: &App, fits: impl Fn(&str) -> bool) -> Result<(), Reason> {
    a_graph(app)?;
    let picked = app.picked_nodes();
    when(!picked.is_empty(), "no_node_selected")?;
    when(picked.iter().any(|n| fits(n.kind.as_str())), "not_for_this_node")
}
