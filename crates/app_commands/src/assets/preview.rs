//! What an asset looks like: a comp shows itself, and what is done to pictures is shown on one that is always the same.

use super::library::{AssetKind, Kept};
use crate::add_cmds::USUAL;
use crate::nodes::board::chain_after;
use crate::nodes::shape::Sizes;
use crate::nodes::use_graph;
use app_project::graph::kind::IN;
use app_project::schema::GRAPH_EFFECT;
use app_project::{
    Address, CompId, Edit, EditError, Family, GraphId, LayerId, LayerKind, Name, Place, Project, Span, Store, Thing,
    Value,
};
use app_time::Frame;
use std::sync::Arc;

const SIZE: [f64; 2] = [1920.0, 1080.0];
/// From dark to light behind the squares, so that a change in the light shows too.
const GREYS: [f64; 6] = [0.04, 0.16, 0.3, 0.45, 0.66, 0.93];
/// Colour, middle in parts of the picture, side and turn. They lie over each other, so edges of all kinds are there.
const SQUARES: [([f64; 3], [f64; 2], f64, f64); 5] = [
    ([0.86, 0.2, 0.24], [0.18, 0.36], 460.0, 12.0),
    ([0.96, 0.68, 0.18], [0.36, 0.66], 420.0, 38.0),
    ([0.2, 0.7, 0.44], [0.53, 0.33], 400.0, -9.0),
    ([0.17, 0.49, 0.91], [0.7, 0.64], 480.0, 24.0),
    ([0.6, 0.26, 0.82], [0.87, 0.32], 360.0, 45.0),
];

impl Kept {
    /// Something to draw it from. `None` = it has no picture of its own: it makes files, or only numbers.
    pub fn preview(&self) -> Option<(Arc<Project>, CompId)> {
        let graph = match self.thing {
            Thing::Comp(comp) => return Some((Arc::clone(&self.project), comp)),
            Thing::Graph(graph) => graph,
            _ => return None,
        };
        let is_group = match self.kind() {
            AssetKind::Effect => false,
            AssetKind::Group => true,
            _ => return None,
        };
        let mut store = Store::open(Project::clone(&self.project)).ok()?;
        let made = store.edit("step.asset_preview", Place::default(), |e| on_a_picture(e, graph, is_group));
        Some((Arc::clone(store.project()), made.ok()??))
    }
}

fn on_a_picture(e: &mut Edit<'_>, graph: GraphId, is_group: bool) -> Result<Option<CompId>, EditError> {
    let graph = if is_group {
        let Some(outer) = around(e, graph)? else { return Ok(None) };
        outer
    } else {
        graph
    };
    let (picture, shown) = (new_comp(e), new_comp(e));
    let [wide, high] = SIZE;
    let part = wide / GREYS.len() as f64;
    for (i, grey) in GREYS.into_iter().enumerate() {
        solid(e, picture, [grey; 3], [part, high], [(i as f64 + 0.5) * part, high / 2.0], 0.0)?;
    }
    for (color, [x, y], side, turn) in SQUARES {
        solid(e, picture, color, [side; 2], [x * wide, y * high], turn)?;
    }
    let layer = add(e, shown, LayerKind::Comp { comp: picture })?;
    let effect = e.add_item(Thing::Layer(layer), Family::Effect, GRAPH_EFFECT)?;
    use_graph(e, effect, graph)?;
    Ok(Some(shown))
}

/// Nodes with nothing but this group in them. `None` when no picture goes through it.
fn around(e: &mut Edit<'_>, group: GraphId) -> Result<Option<GraphId>, EditError> {
    let outer = e.new_graph(Name::Source, USUAL.1)?;
    let start = e.graph(outer)?.nodes().iter().find(|n| n.kind.as_str() == IN).map(|n| n.id);
    let node = e.add_group_node(outer, group, [0.0; 2])?;
    let Some(start) = start else { return Ok(None) };
    Ok(chain_after(e, outer, start, node, &Sizes::default())?.then_some(outer))
}

fn new_comp(e: &mut Edit<'_>) -> CompId {
    e.add_comp(Name::Source, SIZE.map(|n| n as u32), USUAL.1, Frame(100))
}

fn add(e: &mut Edit<'_>, comp: CompId, kind: LayerKind) -> Result<LayerId, EditError> {
    let track = e.add_track(comp, None)?;
    e.add_layer(comp, track, Span { start: Frame(0), end: Frame(100) }, kind, Name::Source)
}

fn solid(
    e: &mut Edit<'_>,
    comp: CompId,
    [r, g, b]: [f64; 3],
    size: [f64; 2],
    at: [f64; 2],
    turn: f64,
) -> Result<(), EditError> {
    let layer = add(e, comp, LayerKind::Solid)?;
    let values = [
        ("solid_size", Value::Pair(size)),
        ("solid_color", Value::Color([r, g, b, 1.0])),
        ("anchor", Value::Pair(size.map(|n| n / 2.0))),
        ("position", Value::Pair(at)),
        ("rotation", Value::Number(turn)),
    ];
    values.iter().try_for_each(|(key, value)| e.change_value(&Address::layer(layer, key), Frame(0), value, false))
}
