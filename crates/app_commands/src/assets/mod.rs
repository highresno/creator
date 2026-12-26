//! What goes between a project and his library: kept as something new or over what is there, linked or his own, and newer
//! versions, that only ever come in when he asks.

mod folders;
mod insert;
pub mod library;
mod preview;
mod saving;
mod view;

use crate::keys::Panel;
use crate::needs::when;
use crate::{ActsOn, App, Command, LayoutRequest, Need, Reason, ViewRequest};
use app_project::graph::kind;
use app_project::schema::GRAPH_EFFECT;
use app_project::{CompId, Edit, EditError, GraphId, LayerId, LayerKind, Thing};
use std::collections::BTreeSet;
use std::sync::Arc;

pub use library::{AssetFolder, AssetKind, Kept, Library};
pub use saving::SaveAs;
pub use view::{AssetPlace, AssetsSession, AssetsView};

pub fn commands() -> Vec<Command> {
    let on = |id: &str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    let mut all = vec![
        Command::new("asset.save", Need::Check(can_save), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::SaveAsset(None));
            Ok(())
        }),
        Command::new("asset.make_own", Need::Check(can_make_own), ActsOn::AllUsers, App::make_own_asked),
        Command::new("asset.update", Need::Check(can_update), ActsOn::AllUsers, |app| {
            let old = app.outdated_among(&linked_ones(app));
            app.update_linked("asset.update", &old)
        }),
        Command::new("asset.update_all", Need::Check(can_update_all), ActsOn::AllUsers, |app| {
            let old = app.outdated();
            app.update_linked("asset.update_all", &old)
        }),
        on("asset.edit", can_edit, |app| {
            let Some(number) = to_edit(app) else { return Ok(()) };
            app.edit_asset(&number)
        }),
        on(
            "asset.open_panel",
            |app| when(!app.layout.is_seen(Panel::Assets), "already_shown"),
            |app| {
                app.requests.push(ViewRequest::Layout(LayoutRequest::Show(Panel::Assets)));
                Ok(())
            },
        ),
        on(
            "asset.linked",
            |_| Ok(()),
            |app| {
                app.session.assets.view.linked ^= true;
                Ok(())
            },
        ),
    ];
    all.extend(insert::commands());
    all.extend(folders::commands());
    all
}

/// The graphs of the picked groups, else the one that is open.
pub(crate) fn graphs_meant(app: &App) -> Vec<GraphId> {
    let project = app.store.project();
    let picked = app.picked_nodes().into_iter().filter(|n| n.kind.as_str() == kind::GROUP);
    let mut graphs: Vec<GraphId> = picked.filter_map(|n| project.graph_of(n)).collect();
    if graphs.is_empty() {
        graphs.extend(app.shown_graph().map(|s| s.graph));
    }
    graphs.sort_unstable();
    graphs.dedup();
    graphs
}

/// What he is on, in the panel he is in: groups and graphs, picked comps, or what the picked layers show and use.
fn meant(app: &App) -> Vec<Thing> {
    let project = app.store.project();
    let mut out: Vec<Thing> = match app.panel {
        Some(Panel::Nodes | Panel::Render) => graphs_meant(app).into_iter().map(Thing::Graph).collect(),
        Some(Panel::Media) => app.picked_media().into_iter().filter(|t| matches!(t, Thing::Comp(_))).collect(),
        _ => {
            let effects = app.target_parts(app_project::Family::Effect).into_iter();
            let effects = effects.filter(|i| i.kind.as_str() == GRAPH_EFFECT).filter_map(|i| project.graph_of(i));
            let shown = app.selected().into_iter().filter_map(|l| l.shown_comp());
            effects.map(Thing::Graph).chain(shown.map(Thing::Comp)).collect()
        }
    };
    if out.is_empty() && app.selected().is_empty() && !matches!(app.panel, Some(Panel::Media)) {
        out.extend(app.session.comp.map(Thing::Comp));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The linked assets among these, or those they lie in.
fn linked_among(app: &App, things: &[Thing]) -> Vec<Thing> {
    let project = app.store.project();
    let linked = project.assets().filter(|(_, link)| link.linked).map(|(t, _)| t);
    linked.filter(|asset| project.comes_with(*asset).iter().any(|t| things.contains(t))).collect()
}

fn linked_ones(app: &App) -> Vec<Thing> {
    linked_among(app, &meant(app))
}

fn can_save(app: &App) -> Result<(), Reason> {
    app.to_save().map(|_| ())
}

fn can_make_own(app: &App) -> Result<(), Reason> {
    when(!meant(app).is_empty(), "nothing_from_library")?;
    when(!linked_ones(app).is_empty(), "not_from_library")
}

fn can_update(app: &App) -> Result<(), Reason> {
    can_make_own(app)?;
    when(!app.outdated_among(&linked_ones(app)).is_empty(), "is_newest")
}

fn can_update_all(app: &App) -> Result<(), Reason> {
    when(!app.outdated().is_empty(), "is_newest")
}

/// The picked asset in Assets, else what he is on, if that is from the library.
fn to_edit(app: &App) -> Option<Arc<str>> {
    if app.panel == Some(Panel::Assets) {
        return app.picked_assets().first().cloned();
    }
    let project = app.store.project();
    let link = linked_ones(app).into_iter().find_map(|t| project.asset_of(t))?;
    app.library.entry(&link.number).map(|(n, _)| Arc::clone(n))
}

fn can_edit(app: &App) -> Result<(), Reason> {
    when(to_edit(app).is_some(), "not_from_library")
}

impl App {
    /// It is as the library has it, or lies in something that is.
    pub fn is_locked_graph(&self, graph: GraphId) -> bool {
        self.is_locked_thing(Thing::Graph(graph))
    }

    /// The library has a newer version of this one, that is linked.
    pub fn has_newer(&self, thing: Thing) -> bool {
        self.library.newer(self.store.project(), thing).is_some()
    }

    fn outdated_among(&self, things: &[Thing]) -> Vec<Thing> {
        things.iter().copied().filter(|t| self.has_newer(*t)).collect()
    }

    /// All in the project that the library has a newer version of.
    pub fn outdated(&self) -> Vec<Thing> {
        let all: Vec<Thing> = self.store.project().assets().map(|(t, _)| t).collect();
        self.outdated_among(&all)
    }

    /// He goes on with this one himself: it is his own from now on, also what it lies in.
    pub fn make_own(&mut self, thing: Thing) -> Result<(), EditError> {
        let all = linked_among(self, &[thing]);
        self.store.edit("asset.make_own", self.place(), |e| all.iter().try_for_each(|t| e.link_asset(*t, false)))
    }

    /// The picked layers get a comp of their own when others show the linked one too. Everything else becomes his own
    /// where it is.
    fn make_own_asked(&mut self) -> Result<(), EditError> {
        let all = linked_ones(self);
        let is_on_layers = !matches!(self.panel, Some(Panel::Nodes | Panel::Render | Panel::Media));
        let targets = if is_on_layers { self.targets() } else { Vec::new() };
        self.store.edit("asset.make_own", self.place(), |e| {
            for thing in &all {
                let own: Vec<LayerId> = match thing {
                    Thing::Comp(comp) => showing(e, *comp).into_iter().filter(|l| targets.contains(l)).collect(),
                    _ => Vec::new(),
                };
                match thing {
                    Thing::Comp(comp) if !own.is_empty() && own.len() < showing(e, *comp).len() => {
                        copy_for(e, *comp, &own)?;
                    }
                    _ => e.link_asset(*thing, false)?,
                }
            }
            Ok(())
        })
    }

    /// The newest version of these, in one step. His values on them stay.
    pub fn update_linked(&mut self, step: &'static str, things: &[Thing]) -> Result<(), EditError> {
        let library = self.library.clone();
        self.store.edit(step, self.place(), |e: &mut Edit<'_>| {
            for thing in things {
                // One that lay in another that has just become new may be gone.
                if let Some((number, kept)) = library.newer(e.project(), *thing) {
                    e.update_asset(*thing, &kept.project, kept.thing, kept.link(number, true))?;
                }
            }
            Ok(())
        })
    }

    /// The newest version as his own, open to change. Kept again it is the next version, for all who are linked.
    pub fn edit_asset(&mut self, number: &str) -> Result<(), EditError> {
        let Some((number, kept)) = self.library.entry(number) else { return Ok(()) };
        let (link, kept) = (kept.link(number, false), kept.clone());
        let there = self.store.project().assets().find(|(_, l)| **l == link).map(|(t, _)| t);
        let thing = match there {
            Some(thing) => thing,
            None => self.store.edit("asset.edit", self.place(), |e| e.bring_asset(&kept.project, kept.thing, link))?,
        };
        self.session.assets.edited.insert(thing);
        self.open_asset(thing);
        Ok(())
    }

    /// Goes to it, in the panel it belongs to.
    pub(crate) fn open_asset(&mut self, thing: Thing) {
        match thing {
            Thing::Comp(comp) => self.open_comp(comp),
            Thing::Graph(graph) => {
                let makes_files = self.store.project().graph(graph).is_some_and(|g| g.makes_files);
                let panel = if makes_files { Panel::Render } else { Panel::Nodes };
                self.show_graph_alone(graph, panel);
                if !self.layout.is_seen(panel) {
                    self.requests.push(ViewRequest::Layout(LayoutRequest::Show(panel)));
                }
            }
            _ => {}
        }
    }
}

fn showing(e: &Edit<'_>, comp: CompId) -> Vec<LayerId> {
    let layers = e.project().comps().flat_map(|c| c.layers());
    layers.filter(|l| l.shown_comp() == Some(comp)).map(|l| l.id).collect()
}

fn copy_for(e: &mut Edit<'_>, comp: CompId, layers: &[LayerId]) -> Result<(), EditError> {
    let from = e.project().clone();
    let link = from.comp(comp).and_then(|c| c.asset.clone());
    let new = e.bring(&from, Thing::Comp(comp))?;
    *e.asset(new)? = link.map(|l| app_project::graph::AssetLink { linked: false, ..l });
    let Thing::Comp(comp) = new else { return Err(EditError::Missing("the comp")) };
    layers.iter().try_for_each(|l| e.change_source(*l, LayerKind::Comp { comp }))
}

/// All that these are, once each.
pub(crate) fn once(things: impl IntoIterator<Item = Thing>) -> Vec<Thing> {
    things.into_iter().collect::<BTreeSet<_>>().into_iter().collect()
}
