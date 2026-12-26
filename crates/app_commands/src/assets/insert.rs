//! Out of the library and into the project: what each kind becomes where he puts it.

use super::folders::some_picked;
use super::library::{AssetKind, Kept};
use crate::keys::Panel;
use crate::needs::when;
use crate::nodes::{CopiedNodes, Hand, Placing, What};
use crate::value_rows::RowGroup;
use crate::{ActsOn, App, Command, LayoutRequest, Need, Reason, ViewRequest};
use app_project::graph::{AssetLink, kind};
use app_project::schema::GRAPH_EFFECT;
use app_project::{EditError, Family, LayerId, Thing};
use std::sync::Arc;

pub(super) fn commands() -> Vec<Command> {
    vec![Command::new("asset.insert", Need::Check(can_insert), ActsOn::AllSelected, |app| {
        let picked = app.picked_assets();
        app.insert_assets(&picked)
    })]
}

fn can_insert(app: &App) -> Result<(), Reason> {
    some_picked(app)?;
    app.picked_assets().iter().try_for_each(|n| app.may_insert(n))
}

impl App {
    /// The asset and how he takes it now: linked, or as his own.
    pub(crate) fn taken_out(&self, number: &str) -> Option<(Kept, AssetLink)> {
        let (number, kept) = self.library.entry(number)?;
        Some((kept.clone(), kept.link(number, self.session.assets.view.linked)))
    }

    /// Can it be put in where he is now? With nodes under the pointer what is for nodes; else the open comp, its picked
    /// layers, or the nodes that are open.
    pub fn may_insert(&self, number: &str) -> Result<(), Reason> {
        let kind = self.library.get(number).ok_or(Reason("not_in_library"))?.kind();
        match kind {
            AssetKind::Comp => match self.panel {
                Some(Panel::Nodes) => Err(Reason("not_in_nodes")),
                Some(Panel::Media | Panel::Render) => Ok(()),
                _ => when(self.session.comp.is_none_or(|c| !self.is_locked_comp(c)), "linked"),
            },
            AssetKind::Effect if self.panel == Some(Panel::Nodes) && self.shown_graph().is_some() => {
                self.open_nodes(Panel::Nodes)
            }
            AssetKind::Effect => {
                when(!self.selected().is_empty(), "no_layer_selected")?;
                when(!self.targets().is_empty(), "locked")?;
                when(!self.with_picture().is_empty(), "no_picture")
            }
            AssetKind::Group => self.open_nodes(Panel::Nodes),
            AssetKind::Workflow => self.open_nodes(Panel::Render),
            AssetKind::Setup => Ok(()),
        }
    }

    fn open_nodes(&self, panel: Panel) -> Result<(), Reason> {
        let shown = self.shown_in(panel).ok_or(Reason("no_nodes"))?;
        when(!self.is_locked_graph(shown.graph), "linked")
    }

    /// Puts them in where he is.
    pub fn insert_assets(&mut self, numbers: &[Arc<str>]) -> Result<(), EditError> {
        let is_comp = |n: &&Arc<str>| self.library.get(n).is_some_and(|k| k.kind() == AssetKind::Comp);
        let (comps, others): (Vec<Arc<str>>, Vec<Arc<str>>) = {
            let (a, b): (Vec<_>, Vec<_>) = numbers.iter().partition(is_comp);
            (a.into_iter().cloned().collect(), b.into_iter().cloned().collect())
        };
        if !comps.is_empty() {
            match (self.panel, self.session.comp) {
                (Some(Panel::Render), _) => self.add_asset_sources(&comps, None)?,
                (Some(Panel::Media), _) | (_, None) => _ = self.bring_assets(&comps)?,
                _ => {
                    let on_top = self.assets_on_top(&comps);
                    self.land_media(&on_top)?;
                }
            }
        }
        for number in &others {
            let kind = self.library.get(number).map(Kept::kind);
            let in_nodes = self.panel == Some(Panel::Nodes) && self.shown_graph().is_some();
            match kind {
                Some(AssetKind::Effect) if !in_nodes => self.effect_assets_on(None, std::slice::from_ref(number))?,
                Some(AssetKind::Workflow) => self.in_render(|app| app.add_asset_node(number, None))?,
                _ => self.add_asset_node(number, None)?,
            }
        }
        Ok(())
    }

    /// Into the project and nothing more: comps come among the media, and one alone is opened when none is.
    pub fn bring_assets(&mut self, numbers: &[Arc<str>]) -> Result<Vec<Thing>, EditError> {
        let taken: Vec<_> = numbers.iter().filter_map(|n| self.taken_out(n)).collect();
        let made = self.store.edit("asset.insert", self.place(), |e| {
            taken.into_iter().map(|(k, link)| e.bring_asset(&k.project, k.thing, link)).collect::<Result<Vec<_>, _>>()
        })?;
        self.used_assets(numbers);
        let comps: Vec<Thing> = made.iter().copied().filter(|t| matches!(t, Thing::Comp(_))).collect();
        if let (None, Some(Thing::Comp(comp))) = (self.session.comp, comps.first()) {
            self.open_comp(*comp);
        }
        if !comps.is_empty() {
            self.session.media.pick(comps);
        }
        Ok(made)
    }

    /// The layers an effect goes on when it is let go on this one: all that are picked when it is one of them. `None` =
    /// all that are picked.
    pub fn takes_effect(&self, layer: Option<LayerId>) -> Vec<LayerId> {
        let is_picked = layer.is_none_or(|l| self.session.picked.contains(&l));
        if is_picked {
            return self.with_picture();
        }
        let Some((layer, comp)) = layer.zip(self.comp()) else { return Vec::new() };
        let fits = !self.is_locked_comp(comp.id)
            && comp.layer(layer).is_some_and(|l| l.kind.has_picture() && !comp.is_locked(l));
        fits.then_some(layer).into_iter().collect()
    }

    /// The comps among these.
    pub fn comps_among(&self, numbers: &[Arc<str>]) -> Vec<Arc<str>> {
        let is_comp = |n: &&Arc<str>| self.library.get(n).is_some_and(|k| k.kind() == AssetKind::Comp);
        numbers.iter().filter(is_comp).cloned().collect()
    }

    /// Those among these that go on a layer.
    pub fn for_layers(&self, numbers: &[Arc<str>]) -> Vec<Arc<str>> {
        let is_one = |n: &&Arc<str>| self.library.get(n).is_some_and(|k| k.kind() == AssetKind::Effect);
        numbers.iter().filter(is_one).cloned().collect()
    }

    pub fn effect_assets_on(&mut self, layer: Option<LayerId>, numbers: &[Arc<str>]) -> Result<(), EditError> {
        let layers = self.takes_effect(layer);
        let numbers = self.for_layers(numbers);
        if layers.is_empty() || numbers.is_empty() {
            return Ok(());
        }
        let taken: Vec<_> = numbers.iter().filter_map(|n| self.taken_out(n)).collect();
        let new = self.store.edit("asset.insert", self.place(), |e| {
            let mut new = Vec::new();
            for (kept, link) in taken {
                let Thing::Graph(graph) = e.bring_asset(&kept.project, kept.thing, link)? else { continue };
                for layer in &layers {
                    let effect = e.add_item(Thing::Layer(*layer), Family::Effect, GRAPH_EFFECT)?;
                    crate::nodes::use_graph(e, effect, graph)?;
                    new.push((*layer, effect));
                }
            }
            Ok(new)
        })?;
        new.iter().for_each(|(layer, item)| self.open_group(*layer, RowGroup::Part(*item), false));
        self.pick_new(layers);
        self.session.parts = new.into_iter().map(|(_, item)| item).collect();
        self.used_assets(&numbers);
        Ok(())
    }

    /// Those among these that can go into the nodes at hand.
    pub fn for_open_nodes(&self, numbers: &[Arc<str>]) -> Vec<Arc<str>> {
        let in_render = self.session.nodes.in_render();
        let is_free = self.open_graph().is_some_and(|g| !self.is_locked_graph(g.id));
        let fits = |n: &&Arc<str>| {
            let kind = self.library.get(n).map(Kept::kind);
            match kind {
                Some(AssetKind::Effect) => is_free && !in_render,
                Some(AssetKind::Group) => is_free,
                Some(AssetKind::Workflow | AssetKind::Comp) => is_free && in_render,
                Some(AssetKind::Setup) => in_render,
                None => false,
            }
        };
        numbers.iter().filter(fits).cloned().collect()
    }

    /// Let go over the canvas of the nodes at hand.
    pub fn drop_assets_in_nodes(&mut self, numbers: &[Arc<str>], at: [f64; 2]) -> Result<(), EditError> {
        let fits = self.for_open_nodes(numbers);
        let is_comp = |n: &Arc<str>| self.library.get(n).is_some_and(|k| k.kind() == AssetKind::Comp);
        let (comps, others): (Vec<_>, Vec<_>) = fits.into_iter().partition(is_comp);
        if !comps.is_empty() {
            self.add_asset_sources(&comps, Some(at))?;
        }
        others.iter().try_for_each(|n| self.add_asset_node(n, Some(at)))
    }

    /// Comps as something to make films of.
    fn add_asset_sources(&mut self, comps: &[Arc<str>], at: Option<[f64; 2]>) -> Result<(), EditError> {
        let Some(graph) = self.shown_in(Panel::Render).map(|s| s.graph) else { return Ok(()) };
        let at = at.unwrap_or(self.session.nodes.of(Panel::Render).middle).map(crate::nodes::board::grid);
        let taken: Vec<_> = comps.iter().filter_map(|n| self.taken_out(n)).collect();
        let node = self.store.edit("asset.insert", self.place(), |e| {
            let brought = taken.into_iter().map(|(k, link)| e.bring_asset(&k.project, k.thing, link));
            let brought: Vec<Thing> = brought.collect::<Result<_, _>>()?;
            let node = e.add_node(graph, kind::COMP, at)?;
            crate::render::add_to_source(e, graph, node, &brought)?;
            Ok(node)
        })?;
        self.used_assets(comps);
        self.pick_nodes([node]);
        Ok(())
    }

    /// A group as a node, the nodes of an effect as they are, or a whole setup on its own. `at` = he let go there; else
    /// it goes where a new node goes.
    pub(crate) fn add_asset_node(&mut self, number: &Arc<str>, at: Option<[f64; 2]>) -> Result<(), EditError> {
        let Some((kept, link)) = self.taken_out(number) else { return Ok(()) };
        let Thing::Graph(graph) = kept.thing else { return Ok(()) };
        self.used_assets(std::slice::from_ref(number));
        let what = match kept.kind() {
            AssetKind::Setup => {
                let made = self
                    .store
                    .edit("asset.insert", self.place(), |e| e.bring_asset(&kept.project, kept.thing, link))?;
                self.open_asset(made);
                return Ok(());
            }
            AssetKind::Effect => {
                let nodes = kept.project.graph(graph).into_iter().flat_map(|g| g.nodes().iter());
                let nodes = nodes.filter(|n| !matches!(n.kind.as_str(), kind::IN | kind::OUT)).map(|n| n.id).collect();
                What::Pasted(CopiedNodes { project: Arc::clone(&kept.project), graph, nodes })
            }
            _ => What::Brought { project: Arc::clone(&kept.project), graph, link },
        };
        match (at, self.shown_graph()) {
            (Some(at), Some(shown)) => {
                self.begin_placing(Placing { graph: shown.graph, what, pulled: None, from: at, number: None })?;
                self.put_down(Hand::at(at))?;
            }
            _ => self.add_to_graph(what, None)?,
        }
        let panel = self.session.nodes.panel();
        if !self.layout.is_seen(panel) {
            self.requests.push(ViewRequest::Layout(LayoutRequest::Show(panel)));
        }
        Ok(())
    }
}
