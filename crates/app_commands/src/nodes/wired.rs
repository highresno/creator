//! What the values on nodes are with what is wired to them, for the graph on screen.

use super::view::ShownGraph;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_project::graph::{Flat, Flow, Numbers, Pictures, Socket, Source, kind};
use app_project::{Address, Moment, ParamKey, Thing, Value};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// About the value on a node that the pointer is on.
pub(super) fn commands() -> Vec<Command> {
    vec![
        Command::new("nodes.expose", Need::Check(can_expose), ActsOn::AllUsers, |app| {
            let Some((graph, sockets)) = pointed(app) else { return Ok(()) };
            let free: Vec<_> = sockets.into_iter().filter(|(_, wired)| !wired).map(|(s, _)| s).collect();
            app.store.edit("nodes.expose", app.place(), |e| {
                for to in &free {
                    let key = e.input_for(graph, to)?;
                    let is_view = |n: &&app_project::Item| n.kind.as_str() == kind::IN;
                    let home = e.project().graph(graph);
                    let views: Vec<_> =
                        home.into_iter().flat_map(|g| g.nodes()).filter(is_view).map(|n| n.id).collect();
                    let is_whole =
                        |n: &app_project::ItemId| home.is_some_and(|g| !super::shape::is_partial(&g.look(*n)));
                    let place = home.map_or([0.0; 2], |g| g.place(to.node));
                    let view = match views.iter().copied().find(is_whole).or(views.first().copied()) {
                        Some(view) => view,
                        None => e.add_node(graph, kind::IN, [place[0] - 256.0, place[1]])?,
                    };
                    e.link(graph, &Socket::new(view, key.as_str()), to)?;
                }
                Ok(())
            })
        }),
        Command::new("nodes.unlink", Need::Check(can_unlink), ActsOn::NotLayers, |app| {
            let Some((graph, sockets)) = pointed(app) else { return Ok(()) };
            app.store.edit("nodes.unlink", app.place(), |e| {
                sockets.iter().filter(|(_, wired)| *wired).try_for_each(|(to, _)| e.unlink(graph, to))
            })
        }),
    ]
}

/// The sockets of the value under the pointer, and whether each has a wire. Only one of them when he points at one
/// number of a pair.
fn pointed(app: &App) -> Option<(app_project::GraphId, Vec<(Socket, bool)>)> {
    let at = app.session.pointed.value.as_ref()?;
    let part = app.session.pointed.component;
    let Thing::Item(node) = at.owner else { return None };
    let Some(Thing::Graph(graph)) = app.store.project().holder(node) else { return None };
    let wiring = app.store.project().wiring(graph)?;
    let sockets = wiring.sockets_in(node).into_iter().map(|(s, _)| s);
    let sockets = sockets.filter(|s| s.key == at.param && (part.is_none() || s.part.is_none() || s.part == part));
    Some((graph, sockets.map(|s| (s.clone(), wiring.link_to(&s).is_some())).collect()))
}

fn on_a_node(app: &App) -> Result<Vec<(Socket, bool)>, Reason> {
    let sockets = pointed(app).map(|(_, s)| s).filter(|s| !s.is_empty());
    sockets.ok_or(Reason("not_on_a_node"))
}

fn can_expose(app: &App) -> Result<(), Reason> {
    let sockets = on_a_node(app)?;
    when(sockets.iter().any(|(_, wired)| !wired), "is_linked")?;
    super::adding::can_add_inputs(app)
}

fn can_unlink(app: &App) -> Result<(), Reason> {
    when(on_a_node(app)?.iter().any(|(_, wired)| *wired), "not_linked")
}

/// A value that wires decide.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wired {
    /// Its first and its second number. Both for a value that is one thing.
    pub parts: [bool; 2],
    /// `None` = it is not known without the pictures, or without a layer.
    pub value: Option<Value>,
    /// A picture decides it for each pixel: there is no one number.
    pub pixels: bool,
}

type All = Rc<BTreeMap<Address, Wired>>;
/// What they were worked out from.
type From = (u64, Option<Moment>, ShownGraph);

/// The last ones, of each panel with nodes.
#[derive(Default)]
pub(crate) struct WiredValues([Option<(From, All)>; 2]);

/// Only the engine has the pictures. A number that needs one is not known here.
struct Asked(Cell<bool>);

impl Pictures for Asked {
    fn average(&self, _: &Source) -> Option<[f64; 3]> {
        self.0.set(true);
        None
    }
}

impl App {
    /// `None` = nothing is wired to it, or it is no node on screen.
    pub fn wired(&self, at: &Address) -> Option<Wired> {
        let Thing::Item(_) = at.owner else { return None };
        self.wired_values()?.get(at).cloned()
    }

    fn wired_values(&self) -> Option<All> {
        let now = (self.store.revision(), self.now(), self.shown_graph()?);
        let mut all_kept = self.wired.borrow_mut();
        let [of_layers, of_files] = &mut all_kept.0;
        let kept = if self.session.nodes.in_render() { of_files } else { of_layers };
        if let Some((_, all)) = kept.as_ref().filter(|(from, _)| *from == now) {
            return Some(Rc::clone(all));
        }
        let all = Rc::new(self.work_out(&now.2));
        *kept = Some((now, Rc::clone(&all)));
        Some(all)
    }

    fn work_out(&self, shown: &ShownGraph) -> BTreeMap<Address, Wired> {
        let project = self.store.project();
        let Some(wiring) = project.wiring(shown.graph) else { return BTreeMap::new() };
        let mut all: BTreeMap<Address, Wired> = BTreeMap::new();
        for link in &wiring.graph.links {
            let node = link.to.node;
            let is_value =
                |key: &ParamKey| wiring.graph.node(node).is_some_and(|n| n.params.get(key.as_str()).is_some());
            if !is_value(&link.to.key) {
                continue;
            }
            let wired = all.entry(Address { owner: Thing::Item(node), param: link.to.key.clone() }).or_default();
            match link.to.part {
                None => wired.parts = [true; 2],
                Some(part) => _ = wired.parts.get_mut(usize::from(part)).map(|p| *p = true),
            }
            let whole = Socket { part: None, ..link.to.clone() };
            wired.pixels |= wiring.flow_out(&link.from) == Flow::Picture && wiring.follows_pixels(&whole);
        }
        self.fill_in(shown, &mut all);
        all
    }

    fn fill_in(&self, shown: &ShownGraph, all: &mut BTreeMap<Address, Wired>) {
        let (Some(effect), Some(moment)) = (shown.effect, self.now()) else { return };
        let Some(flat) = Flat::new(self.store.project(), effect, &BTreeSet::new()) else { return };
        let eval = self.session.active.map_or_else(|| self.eval(), |layer| self.eval().used_by(layer));
        let numbers = Numbers::new(&flat, &eval, moment);
        for (at, wired) in all.iter_mut() {
            let Thing::Item(node) = at.owner else { continue };
            let asked = Asked(Cell::new(false));
            let value = numbers.value(&shown.spot(node), at.param.as_str(), &asked);
            wired.value = value.filter(|_| !asked.0.get());
        }
    }
}
