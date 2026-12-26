//! Adding nodes: a command for each kind, and the list of everything that can be added or would fit on a wire.

use super::board::{fit_frame, grid};
use super::place::{Placing, Pulled, What, layer_picture};
use super::{NodesRequest, a_graph, a_node};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use app_project::graph::{Flow, GraphInput, IN, Socket, kind};
use app_project::schema::{self, ParamSpec};
use app_project::{Edit, EditError, Family, GraphId, ItemId, Name, Project, SwapTo, Thing, Value, ValueKind};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Every kind that is added by its name. The others have a command of their own, or come by themselves.
fn kinds() -> impl Iterator<Item = &'static str> {
    let own = [kind::IN, kind::OUT, kind::FRAME, kind::GROUP, kind::REPEAT_IN, kind::REPEAT_OUT];
    let nodes = schema::items(Family::Node).iter().filter(move |n| !own.contains(&n.key));
    nodes.chain(schema::effect_nodes()).map(|n| n.key)
}

pub(super) fn commands() -> Vec<Command> {
    let add = |id: String, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(a_graph), ActsOn::NotLayers, run)
    };
    let mut out: Vec<Command> = kinds()
        .map(|kind| {
            let run = move |app: &mut App| app.add_to_graph(What::Kind(kind.to_owned()), None);
            let need = if kind::is_for_files(kind) { a_file_graph } else { a_graph };
            Command::new(format!("nodes.add_{kind}"), Need::Check(need), ActsOn::NotLayers, run)
        })
        .collect();
    out.extend([
        Command::new("nodes.add_inputs", Need::Check(with_inputs), ActsOn::NotLayers, |app| {
            app.add_to_graph(What::Kind(kind::IN.into()), None)
        }),
        add("nodes.add_repeat".into(), |app| app.add_to_graph(What::Repeat, None)),
        add("nodes.add_frame".into(), add_frame),
        Command::new("nodes.add_layer_input", Need::Check(can_add_inputs), ActsOn::AllUsers, |app| {
            app.add_input(GraphInput::picture(Name::Word("name.layer".into())))
        }),
        Command::new("nodes.add_section", Need::Check(with_inputs), ActsOn::NotLayers, |app| {
            let (Some(graph), input) = (open(app), app.session.nodes.input.clone()) else { return Ok(()) };
            let place = app.place();
            app.store.edit("nodes.add_section", place, |e| {
                let input = input.filter(|i| e.project().graph(graph).is_some_and(|g| g.input(i.as_str()).is_some()));
                e.add_section(graph, input.as_ref().map(|i| i.as_str())).map(|_| ())
            })
        }),
        add("nodes.palette".into(), |app| {
            app.requests.push(ViewRequest::Nodes(app.session.nodes.panel(), NodesRequest::Palette));
            Ok(())
        }),
        Command::new("nodes.swap", Need::Check(|a| a_node(a, can_swap)), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::Nodes(app.session.nodes.panel(), NodesRequest::Swap));
            Ok(())
        }),
    ]);
    out
}

fn open(app: &App) -> Option<GraphId> {
    app.shown_graph().map(|s| s.graph)
}

fn a_file_graph(app: &App) -> Result<(), Reason> {
    when(app.session.nodes.in_render(), "only_in_render")?;
    a_graph(app)?;
    when(app.open_graph().is_some_and(|g| g.makes_files), "is_a_group")
}

/// What makes files gets something from outside only as a group.
fn with_inputs(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    when(app.open_graph().is_some_and(|g| !g.makes_files || g.is_group()), "not_in_a_group")
}

pub(super) fn can_add_inputs(app: &App) -> Result<(), Reason> {
    with_inputs(app)?;
    can_change_inputs(app)
}

/// Everybody who uses the graph gets the new value, so none of them may be locked.
pub(super) fn can_change_inputs(app: &App) -> Result<(), Reason> {
    a_graph(app)?;
    let project = app.store.project();
    let users = open(app).map(|g| project.users(g)).unwrap_or_default();
    let is_locked = |user: &ItemId| match project.holder(*user) {
        Some(Thing::Layer(id)) => {
            project.layer(id).zip(project.comp_of(Thing::Layer(id))).is_some_and(|(l, comp)| comp.is_locked(l))
        }
        _ => false,
    };
    when(!users.iter().any(is_locked), "locked")
}

/// Around the picked nodes, else an empty one where he is.
fn add_frame(app: &mut App) -> Result<(), EditError> {
    let Some(graph) = open(app) else { return Ok(()) };
    let picked = app.picked_nodes().into_iter().filter(|n| n.kind.as_str() != kind::FRAME);
    let picked: BTreeSet<ItemId> = picked.map(|n| n.id).collect();
    let (view, place) = (&app.session.nodes, app.place());
    let (at, sizes) = (view.pointer.unwrap_or(view.middle), view.sizes.clone());
    let frame = app.store.edit("nodes.add_frame", place, |e| {
        let frame = e.add_node(graph, kind::FRAME, at.map(grid))?;
        fit_frame(e, graph, frame, &picked, &sizes)?;
        Ok(frame)
    })?;
    app.pick_nodes([frame]);
    Ok(())
}

pub(super) fn can_swap(kind: &str) -> bool {
    kinds().any(|k| k == kind && k != kind::REROUTE) || kind == kind::GROUP
}

/// Something in the list: what it adds, and which of its sockets the wire he pulled would go on.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub what: What,
    pub pulled: Option<Pulled>,
    pub of: OfferOf,
    /// The socket, when there is a choice between several. Not when it just goes in as the picture.
    pub socket: Option<Name>,
    /// The socket the wire is most likely meant for. Each thing has one such offer; the rest are its other sockets.
    pub is_natural: bool,
    /// How far it is from what the wire wants, as `Flow::distance`. The nearest come first.
    pub distance: u8,
}

/// What to call it, and where it comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum OfferOf {
    Kind(&'static str),
    Repeat,
    Group(GraphId),
    /// By its number in the library: as it is there, or as his own to change.
    Library {
        number: Arc<str>,
        linked: bool,
    },
    NewGroup,
    Input(Name),
    NewInput,
    LayerPicture,
}

/// The end of a wire he let go over nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum OfferFrom {
    Output(Socket),
    Input(Socket),
}

/// A socket something would have, before it is there.
struct Free {
    socket: Socket,
    flow: Flow,
    name: Name,
}

impl App {
    /// A new input of the open graph, that is open in the list then.
    pub fn add_input(&mut self, input: GraphInput) -> Result<(), EditError> {
        let Some(graph) = open(self) else { return Ok(()) };
        self.no_user_is_locked()?;
        let key = self.store.edit("step.add_input", self.place(), |e| {
            let has_view =
                e.project().graph(graph).is_some_and(|g| g.nodes().iter().any(|n| n.kind.as_str() == kind::IN));
            if !has_view {
                e.add_node(graph, kind::IN, [0.0; 2])?;
            }
            e.add_input(graph, input)
        })?;
        self.session.nodes.input = Some(key);
        Ok(())
    }

    /// Everything that can be added now; for a wire only what fits on it, with an offer for each socket it fits.
    pub fn offers(&self, from: Option<&OfferFrom>) -> Vec<Offer> {
        let (Some(shown), project) = (self.shown_graph(), self.store.project()) else { return Vec::new() };
        let mut out = Vec::new();
        if let Some(OfferFrom::Input(to)) = from {
            out.extend(offered_inputs(project, shown.graph, to));
        }
        let plain = |what, of| Offer { what, pulled: None, of, socket: None, is_natural: true, distance: 0 };
        let mut new = vec![(What::Repeat, OfferOf::Repeat)];
        new.extend(kinds().map(|k| (What::Kind(k.to_owned()), OfferOf::Kind(k))));
        let Some(open) = project.graph(shown.graph) else { return Vec::new() };
        let groups = project.graphs().filter(|g| may_lie_in(g, open) && !project.graph_holds(g.id, shown.graph));
        new.extend(groups.map(|g| (What::Group(g.id), OfferOf::Group(g.id))));
        if open.makes_files {
            // What such a graph is made of comes first, in the order it stands in a chain.
            const CHAIN: [&str; 6] = [kind::COMP, kind::MEDIA, kind::CROP, kind::ENCODE, kind::NAME, kind::FILE];
            new.sort_by_key(|(what, _)| match what {
                What::Kind(kind) => CHAIN.iter().position(|k| k == kind).unwrap_or(CHAIN.len()),
                _ => CHAIN.len(),
            });
        }
        let has_room = |what: &What| !matches!(what, What::Kind(kind) if !open.may_hold(kind));
        let Some(from) = from else {
            new.push((What::Kind(kind::IN.into()), OfferOf::Kind(kind::IN)));
            new.push((What::Kind(kind::FRAME.into()), OfferOf::Kind(kind::FRAME)));
            new.push((What::NewGroup, OfferOf::NewGroup));
            new.extend(self.offered_kept(open));
            return new.into_iter().filter(|(what, _)| has_room(what)).map(|(what, of)| plain(what, of)).collect();
        };
        if matches!(from, OfferFrom::Input(_)) && !open.is_group() && !open.makes_files {
            new.push((layer_picture(), OfferOf::LayerPicture));
        }
        for (what, of) in new.into_iter().filter(|(what, _)| has_room(what)) {
            out.extend(self.on_wire(shown.graph, from, &what, &of));
        }
        // What fits best comes first; the rest stays in its order.
        out.sort_by_key(|o| o.distance);
        out
    }

    /// From the library, for this graph: linked, when it is not here that way already, and as a copy of his own.
    fn offered_kept(&self, open: &app_project::Graph) -> Vec<(What, OfferOf)> {
        let project = self.store.project();
        let fits = |kept: &super::library::Kept| kept.home().is_some_and(|g| may_lie_in(g, open));
        let kept = self.library.iter().filter(|(_, kept)| fits(kept));
        let ways = kept.flat_map(|(number, kept)| {
            [true, false].map(|linked| {
                let (link, number) = (kept.link(number, linked), Arc::clone(number));
                let what = What::Brought { project: Arc::clone(&kept.project), graph: kept.graph, link };
                (what, OfferOf::Library { number, linked })
            })
        });
        let is_here = |of: &OfferOf| matches!(of, OfferOf::Library { number, linked: true } if self.library.is_linked_in(project, number));
        ways.filter(|(_, of)| !is_here(of)).collect()
    }

    /// The sockets of something that is not there yet: it is tried on the side.
    fn on_wire(&self, graph: GraphId, from: &OfferFrom, what: &What, of: &OfferOf) -> Vec<Offer> {
        let placing = Placing { graph, what: what.clone(), pulled: None, from: [0.0; 2], number: None };
        let tried = self.store.would(|e| {
            let (first, last) = placing.try_on(e)?;
            let project = e.project();
            let wiring = project.wiring(graph).ok_or(EditError::Missing("the graph"))?;
            Ok(match from {
                OfferFrom::Output(from) => {
                    let flow = wiring.flow_out(from);
                    let ways = free_inputs(project, graph, first).into_iter();
                    ways.filter(|w| flow.fits(w.flow)).map(|w| (flow.distance(w.flow), w)).collect()
                }
                OfferFrom::Input(to) => {
                    let wanted = wiring.flow_in(to);
                    let only = wiring.graph.look(last).only;
                    let ports = wiring.ports_out(last).into_iter();
                    let ports = ports.filter(|p| only.as_ref().is_none_or(|o| *o == p.key));
                    let ways =
                        ports.map(|p| Free { socket: Socket::new(last, p.key.as_str()), flow: p.flow, name: p.name });
                    ways.filter(|w| w.flow.fits(wanted)).map(|w| (w.flow.distance(wanted), w)).collect()
                }
            })
        });
        let ways: Vec<(u8, Free)> = tried.unwrap_or_default();
        let several = ways.len() > 1;
        // `min_by_key` gives the first of those that are as near.
        let natural = ways.iter().enumerate().min_by_key(|(_, (distance, _))| *distance).map(|(i, _)| i);
        let offer = |(i, (distance, way)): (usize, (u8, Free))| {
            let is_natural = natural == Some(i);
            let is_plain = is_natural && way.socket.key.as_str() == IN;
            let on = Some((way.socket.key, way.socket.part));
            let pulled = match from {
                OfferFrom::Output(from) => Pulled::From(from.clone(), on),
                OfferFrom::Input(to) => Pulled::To(to.clone(), on),
            };
            let socket = (several && !is_plain).then_some(way.name);
            Offer { what: what.clone(), pulled: Some(pulled), of: of.clone(), socket, is_natural, distance }
        };
        ways.into_iter().enumerate().map(offer).collect()
    }

    /// The picked nodes become this; wires and values that fit stay.
    pub fn swap_nodes(&mut self, to: &SwapTo) -> Result<(), EditError> {
        let Some(graph) = open(self) else { return Ok(()) };
        let picked = self.picked_nodes().into_iter().filter(|n| can_swap(n.kind.as_str()));
        let picked: Vec<ItemId> = picked.map(|n| n.id).collect();
        self.store
            .edit("nodes.swap", self.place(), |e| picked.iter().try_for_each(|node| e.swap_node(graph, *node, to)))
    }

    /// What the picked nodes can become.
    pub fn swap_offers(&self) -> Vec<(OfferOf, SwapTo)> {
        let (Some(graph), project) = (open(self), self.store.project()) else { return Vec::new() };
        let Some(open) = project.graph(graph) else { return Vec::new() };
        let kinds = kinds()
            .filter(|k| *k != kind::REROUTE && open.may_hold(k))
            .map(|k| (OfferOf::Kind(k), SwapTo::Kind(k.to_owned())));
        let groups = project.graphs().filter(|g| may_lie_in(g, open) && !project.graph_holds(g.id, graph));
        kinds.chain(groups.map(|g| (OfferOf::Group(g.id), SwapTo::Group(g.id)))).collect()
    }
}

/// Can a graph be a node in this one? What makes files only where files are made, and only as a group.
fn may_lie_in(graph: &app_project::Graph, open: &app_project::Graph) -> bool {
    !graph.makes_files || open.makes_files && graph.is_group()
}

/// The inputs of the graph for a socket: a new one, or one that is there.
fn offered_inputs(project: &Project, graph: GraphId, to: &Socket) -> Vec<Offer> {
    let Some(wiring) = project.wiring(graph) else { return Vec::new() };
    if wiring.graph.is_kind(to.node, kind::REROUTE) {
        return Vec::new();
    }
    let wanted = wiring.flow_in(to);
    let offer = |what, of, distance| {
        let pulled = Some(Pulled::To(to.clone(), None));
        Offer { what, pulled, of, socket: None, is_natural: true, distance }
    };
    let new = offer(What::NewInput, OfferOf::NewInput, 0);
    let fits = wiring.graph.inputs.iter().filter(|i| i.flow().fits(wanted));
    let old =
        fits.map(|i| offer(What::Input(i.key.clone()), OfferOf::Input(i.name.clone()), i.flow().distance(wanted)));
    std::iter::once(new).chain(old).collect()
}

/// The ways into a node, by the name of the socket.
fn free_inputs(project: &Project, graph: GraphId, node: ItemId) -> Vec<Free> {
    let Some(wiring) = project.wiring(graph) else { return Vec::new() };
    let ports = wiring.ports_in(node).into_iter();
    let ports = ports.map(|p| Free { socket: Socket::new(node, p.key.as_str()), flow: p.flow, name: p.name });
    let value = |spec: std::borrow::Cow<'static, ParamSpec>| {
        let name = spec.name.clone().unwrap_or_else(|| Name::Word(format!("param.{}", spec.key).into()));
        let part = (spec.kind() == ValueKind::Pair).then_some(0);
        Free { socket: Socket { part, ..Socket::new(node, &spec.key) }, flow: Flow::of(&spec), name }
    };
    let values = project.rows(Thing::Item(node)).into_iter().map(value).filter(|f| f.flow != Flow::Other);
    ports.chain(values).collect()
}

/// An effect that has no graph yet gets the first there is in the project. When there are others he chooses.
pub fn first_graph(e: &mut Edit<'_>, effects: &[ItemId], fps: app_time::Fps) -> Result<(), EditError> {
    if e.project().graphs().any(|g| !g.is_group() && !g.makes_files) {
        return Ok(());
    }
    let graph = super::graphs::new_graph(e, fps)?;
    effects.iter().try_for_each(|effect| use_graph(e, *effect, graph))
}

pub(super) fn use_graph(e: &mut Edit<'_>, effect: ItemId, graph: GraphId) -> Result<(), EditError> {
    let at = app_project::Address::new(Thing::Item(effect), schema::GRAPH);
    e.change_value(&at, app_time::Frame(0), &Value::Ref(Some(Thing::Graph(graph))), false)
}
