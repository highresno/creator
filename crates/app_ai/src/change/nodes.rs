//! Graphs, their nodes, and the wires between them.

use super::{Done, Given, Work, said};
use crate::refs::written;
use app_project::graph::{Flow, Socket};
use app_project::{Address, Family, GraphId, ItemId, Name, Thing, Value, schema};
use app_time::{Fps, Frame};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddGraph {
    name: Option<String>,
    /// It makes films: comps and files go in, and each comes out as a file for each Output folder.
    #[serde(default)]
    makes_files: bool,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddNode {
    graph: String,
    kind: String,
    /// Where it lies, in pixels.
    #[serde(default)]
    position: [f64; 2],
    /// For kind "group": the graph it stands for.
    group: Option<String>,
    #[serde(default)]
    values: Given,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddLine {
    node: String,
    /// For a source of films: the comp or the file.
    shows: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connect {
    from: String,
    to: String,
    /// For one number of a pair: 0 = x, 1 = y.
    component: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disconnect {
    to: String,
    component: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expose {
    value: String,
    name: Option<String>,
}

impl Work<'_, '_> {
    fn graph(&self, typed: &str) -> Result<GraphId, String> {
        match self.thing(typed)? {
            Thing::Graph(id) => Ok(id),
            other => Err(format!("{} is not a graph", written(other))),
        }
    }

    /// `part:7/out`. The graph is the one the node lies in.
    fn socket(&self, typed: &str, component: Option<u8>) -> Result<(GraphId, Socket), String> {
        let (node, key) = typed.split_once('/').ok_or("write a socket as part:7/out")?;
        let node = self.part(node)?;
        let Some(Thing::Graph(graph)) = self.edit.project().holder(node) else {
            return Err(format!("{typed} is not on a node"));
        };
        Ok((graph, Socket { part: component, ..Socket::new(node, key) }))
    }

    /// What a node can be wired by.
    fn sockets(&self, graph: GraphId, node: ItemId) -> String {
        let project = self.edit.project();
        let Some(wiring) = project.wiring(graph) else { return String::new() };
        let ways = |ports: Vec<app_project::graph::Port>| {
            ports.iter().map(|p| p.key.as_str().to_owned()).collect::<Vec<_>>().join(", ")
        };
        let values: Vec<_> = project.specs(Thing::Item(node)).iter().map(|s| s.key.to_string()).collect();
        let (into, out) = (ways(wiring.ports_in(node)), ways(wiring.ports_out(node)));
        format!(
            "{} takes [{into}] and the values [{}], and gives [{out}]",
            written(Thing::Item(node)),
            values.join(", ")
        )
    }
}

impl AddGraph {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let project = work.edit.project();
        let fps = work.comp.and_then(|c| project.comp(c)).map_or(Fps::FPS_25, |c| c.fps);
        let kind = if self.makes_files { "render_setup" } else { "graph" };
        let name = Name::next(kind, project.graphs().map(|g| &g.name));
        let made = if self.makes_files { work.edit.new_file_graph(name, fps) } else { work.edit.new_graph(name, fps) };
        let made = made.map_err(said)?;
        if let Some(name) = &self.name {
            work.edit.rename(Thing::Graph(made), name).map_err(said)?;
        }
        work.made(self.called.as_ref(), Thing::Graph(made))
    }
}

impl AddNode {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let graph = work.graph(&self.graph)?;
        if ["repeat_in", "repeat_out"].contains(&&*self.kind) {
            return Err("the two ends of a repeat belong together: add kind \"repeat\"".to_owned());
        }
        let node = if self.kind == "repeat" {
            let made = work.edit.add_repeat(graph, Flow::Picture, self.position);
            let [first, last] = made.map_err(said)?;
            let end = self.called.as_ref().map(|name| format!("{name}_end"));
            work.made(end.as_ref(), Thing::Item(last))?;
            first
        } else if let Some(inner) = &self.group {
            let inner = work.graph(inner)?;
            work.edit.add_group_node(graph, inner, self.position).map_err(said)?
        } else {
            if schema::item(Family::Node, &self.kind).is_none() {
                let own = schema::items(Family::Node).iter().map(|i| i.key);
                let ends = ["repeat_in", "repeat_out"];
                let known = own.chain(schema::effect_nodes().map(|i| i.key)).filter(|k| !ends.contains(k));
                let known: Vec<_> = known.chain(["repeat"]).collect();
                return Err(format!("there is no node \"{}\". There is {}", self.kind, known.join(", ")));
            }
            work.edit.add_node(graph, &self.kind, self.position).map_err(said)?
        };
        work.set_all(Thing::Item(node), &self.values, None)?;
        work.made(self.called.as_ref(), Thing::Item(node))
    }
}

impl AddLine {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let node = work.part(&self.node)?;
        let Some(Thing::Graph(graph)) = work.edit.project().holder(node) else {
            return Err(format!("{} is not a node", self.node));
        };
        let key = work.edit.add_line(graph, node, Flow::Number, None).map_err(said)?;
        if let Some(shows) = &self.shows {
            let shown = Value::Ref(Some(work.thing(shows)?));
            let at = Address::new(Thing::Item(node), key.as_str());
            work.edit.change_value(&at, Frame(0), &shown, false).map_err(said)?;
        }
        work.notes.push(format!("the line is {}. {}", key.as_str(), work.sockets(graph, node)));
        Ok(())
    }
}

impl Connect {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let (graph, from) = work.socket(&self.from, None)?;
        let (other, to) = work.socket(&self.to, self.component)?;
        if graph != other {
            return Err("the two nodes are in different graphs".to_owned());
        }
        work.edit.link(graph, &from, &to).map_err(|why| {
            format!("{}. {}. {}", said(why), work.sockets(graph, from.node), work.sockets(graph, to.node))
        })
    }
}

impl Disconnect {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let (graph, to) = work.socket(&self.to, self.component)?;
        work.edit.unlink(graph, &to).map_err(said)
    }
}

impl Expose {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let (graph, to) = work.socket(&self.value, None)?;
        let key = work.edit.input_for(graph, &to).map_err(said)?;
        if let Some(name) = &self.name {
            let input = work.edit.input(graph, key.as_str()).map_err(said)?;
            input.name = input.name.renamed(name);
        }
        let source = work.edit.project().graph(graph).and_then(|g| g.nodes().iter().find(|n| n.kind.as_str() == "in"));
        let source = source.map(|n| n.id).ok_or("the graph has no node with its inputs")?;
        work.edit.link(graph, &Socket::new(source, key.as_str()), &to).map_err(said)?;
        work.notes.push(format!("{} has the input {} now", written(Thing::Graph(graph)), key.as_str()));
        Ok(())
    }
}
