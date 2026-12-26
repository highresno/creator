//! Render: comps and files go into a graph, and each line of a source is a film for each Output folder it comes to. Which
//! films wait, which one is being made, and where each of them goes. The window makes them, one at a time, from the
//! project as it was when he asked.

mod films;
mod framing;
mod places;
mod taken;

pub use films::{Film, Films, Packing, packing};
pub use places::Planned;
pub(crate) use places::{FolderFor, Plans};
pub use taken::Taken;

use crate::keys::Panel;
use crate::needs::when;
use crate::nodes::Board;
use crate::{ActsOn, App, Command, ExportProgress, FileRequest, LayoutRequest, Need, Reason, ViewRequest};
use app_project::graph::{FilmId, IN, OUT, Socket, Spot, kind, shown_by};
use app_project::{Address, Edit, EditError, Graph, GraphId, ItemId, MediaKind, Name, Project, Thing, Value};
use app_time::{Fps, Frame};

/// From one node of a chain to the next, and from one chain down to the one below.
const APART: [f64; 2] = [288.0, 32.0];

pub fn commands() -> Vec<Command> {
    let on = |id: &str, need: Need, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, need, ActsOn::NotLayers, run)
    };
    vec![
        on("render.open_panel", Need::Check(|a| when(!a.layout.is_seen(Panel::Render), "already_shown")), |app| {
            show_panel(app);
            Ok(())
        }),
        on("render.new_setup", Need::Always, |app| {
            let comps: Vec<Thing> = app.comp().map(|c| Thing::Comp(c.id)).into_iter().collect();
            let (graph, made) = app.store.edit("render.new_setup", app.place(), |e| {
                let graph = new_setup(e, rate(e.project(), &comps))?;
                Ok((graph, add_chains(e, graph, &comps, [0.0; 2])?))
            })?;
            show(app, graph, made);
            Ok(())
        }),
        on("render.add_comp", Need::Check(has_something), send),
        on("render.start_picked", Need::Check(can_start_picked), |app| {
            app.start_films(&app.picked_films());
            Ok(())
        }),
        on("render.start_all", Need::Check(can_start_all), |app| {
            app.start_films(&app.films_in_use());
            Ok(())
        }),
        on("render.cancel", Need::Check(|a| when(can_stop(a), "not_exporting")), |app| {
            let picked = being_made(app);
            app.films.stop(|f| picked.is_empty() || !f.is_elsewhere() && picked.contains(&f.id));
            Ok(())
        }),
        on("render.choose_place", Need::Check(|a| when(!a.picked_films().is_empty(), "no_output_selected")), |app| {
            app.choose_folder_of(&app.picked_films());
            Ok(())
        }),
        on("render.share_frame", framing::NEEDS_OWN_FRAME, App::share_crop),
        on("render.show_file", Need::Check(|a| when(made_by_picked(a).is_some(), "no_film_yet")), |app| {
            app.file_requests.extend(made_by_picked(app).map(FileRequest::ShowFilm));
            Ok(())
        }),
    ]
}

fn show_panel(app: &mut App) {
    app.requests.push(ViewRequest::Layout(LayoutRequest::Show(Panel::Render)));
}

/// This graph in Render, with these nodes picked.
fn show(app: &mut App, graph: GraphId, nodes: Vec<ItemId>) {
    app.in_render(|app| {
        app.show_root(graph);
        app.pick_nodes(nodes);
    });
    show_panel(app);
}

fn new_setup(e: &mut Edit<'_>, fps: Fps) -> Result<GraphId, EditError> {
    let name = Name::next("render_setup", e.project().graphs().map(|g| &g.name));
    e.new_file_graph(name, fps)
}

fn rate(project: &Project, things: &[Thing]) -> Fps {
    let own = things.iter().find_map(|thing| match thing {
        Thing::Comp(id) => project.comp(*id).map(|c| c.fps),
        Thing::Media(id) => project.media_item(*id)?.facts.fps,
        _ => None,
    });
    own.unwrap_or(crate::add_cmds::USUAL.1)
}

// ---------- comps and files ----------

/// The kind of node this comes in through.
fn source_for(thing: &Thing) -> &'static str {
    if matches!(thing, Thing::Comp(_)) { kind::COMP } else { kind::MEDIA }
}

/// Lines for these in a source node. One that shows nothing yet is used first.
pub(crate) fn add_to_source(
    e: &mut Edit<'_>,
    graph: GraphId,
    source: ItemId,
    things: &[Thing],
) -> Result<(), EditError> {
    for thing in things {
        let home = e.project().graph(graph).ok_or(EditError::Missing("the graph"))?;
        let item = home.node(source).ok_or(EditError::Missing("the node"))?;
        let empty = home.list(source).iter().find(|l| shown_by(item, &l.key).is_none()).map(|l| l.key.clone());
        let line = match empty {
            Some(line) => line,
            None => e.add_line(graph, source, app_project::graph::Flow::Other, None)?,
        };
        let at = Address::new(Thing::Item(source), line.as_str());
        e.change_value(&at, Frame(0), &Value::Ref(Some(*thing)), false)?;
    }
    Ok(())
}

/// A source, an Encode and an Output folder in a chain: one for the comps and one for the files, from `at` and down.
/// Gives the Output folders.
fn add_chains(e: &mut Edit<'_>, graph: GraphId, things: &[Thing], at: [f64; 2]) -> Result<Vec<ItemId>, EditError> {
    let (mut made, [x, mut y]) = (Vec::new(), at);
    for source_kind in [kind::COMP, kind::MEDIA] {
        let own: Vec<Thing> = things.iter().filter(|t| source_for(t) == source_kind).copied().collect();
        if own.is_empty() && !(things.is_empty() && source_kind == kind::COMP) {
            continue;
        }
        let mut chain = Vec::new();
        for (n, kind) in [source_kind, kind::ENCODE, kind::FILE].into_iter().enumerate() {
            let node = e.add_node(graph, kind, [x + n as f64 * APART[0], y])?;
            if let Some(before) = chain.last() {
                e.link(graph, &Socket::new(*before, OUT), &Socket::new(node, IN))?;
            }
            chain.push(node);
        }
        if let Some(source) = chain.first() {
            add_to_source(e, graph, *source, &own)?;
        }
        made.extend(chain.last());
        let board = Board::new(e.project(), graph, &Default::default());
        y = board.and_then(|b| b.around(chain.iter().copied())).map_or(y, |[_, low]| low[1]) + APART[1];
    }
    Ok(made)
}

/// The comps and films he has picked in Media when he is there, else the open comp.
fn to_send(app: &App) -> Vec<Thing> {
    let project = app.store.project();
    let can = |thing: &Thing| match thing {
        Thing::Comp(_) => true,
        Thing::Media(id) => project.media_item(*id).is_some_and(|m| m.facts.kind == MediaKind::Video),
        _ => false,
    };
    let picked = if app.panel == Some(Panel::Media) { app.as_shown(app.picked_media()) } else { Vec::new() };
    if picked.is_empty() {
        return app.comp().map(|c| Thing::Comp(c.id)).into_iter().collect();
    }
    picked.into_iter().filter(can).collect()
}

fn has_something(app: &App) -> Result<(), Reason> {
    when(!to_send(app).is_empty(), "no_comp")
}

/// The source node in a graph that shows this already.
fn shows(graph: &Graph, thing: &Thing) -> Option<ItemId> {
    let mut sources = graph.nodes().iter().filter(|n| kind::is_source(n.kind.as_str()));
    let is_there = |n: &&app_project::Item| graph.list(n.id).iter().any(|l| shown_by(n, &l.key) == Some(*thing));
    sources.find(is_there).map(|n| n.id)
}

/// The setup he looks at. A group he has opened by itself is not one: then it is the first there is.
fn setup_at_hand(app: &App) -> Option<GraphId> {
    let project = app.store.project();
    let is_setup = |g: &GraphId| project.graph(*g).is_some_and(|g| g.makes_files && !g.is_group());
    let open = app.shown_in(Panel::Render).map(|s| s.root).filter(is_setup);
    open.or_else(|| project.graphs().map(|g| g.id).find(is_setup))
}

/// Into the setup that is open in Render, or a first one: as more lines of the source he has picked there, else of the
/// first of its kind, else as a chain of its own. What is there already is only picked.
fn send(app: &mut App) -> Result<(), EditError> {
    let things = to_send(app);
    let open = setup_at_hand(app);
    let home = open.and_then(|g| app.store.project().graph(g)).cloned();
    let there: Vec<ItemId> = home.iter().flat_map(|g| things.iter().filter_map(|t| shows(g, t))).collect();
    let is_new = |t: &Thing| home.as_ref().is_none_or(|g| shows(g, t).is_none());
    let new: Vec<Thing> = things.into_iter().filter(is_new).collect();
    if let (Some(graph), true) = (open, new.is_empty()) {
        show(app, graph, there);
        return Ok(());
    }
    let source = |kind: &str| {
        let all = || home.iter().flat_map(|g| g.nodes()).filter(|n| n.kind.as_str() == kind).map(|n| n.id);
        all().find(|n| app.session.parts.contains(n)).or_else(|| all().next())
    };
    let sources = [kind::COMP, kind::MEDIA].map(source);
    let sizes = app.session.nodes.of(Panel::Render).sizes.clone();
    let (graph, made) = app.store.edit("render.add_comp", app.place(), |e| {
        let graph = match open {
            Some(graph) => graph,
            None => new_setup(e, rate(e.project(), &new))?,
        };
        let mut made = Vec::new();
        for (kind, source) in [kind::COMP, kind::MEDIA].into_iter().zip(sources) {
            let own: Vec<Thing> = new.iter().filter(|t| source_for(t) == kind).copied().collect();
            match source {
                _ if own.is_empty() => {}
                Some(source) => {
                    add_to_source(e, graph, source, &own)?;
                    made.push(source);
                }
                None => {
                    let board = Board::new(e.project(), graph, &sizes);
                    let around = board.and_then(|b| b.around(b.graph.nodes().iter().map(|n| n.id)));
                    let below = around.map_or([0.0; 2], |[[left, _], [_, low]]| [left, low + APART[1]]);
                    made.extend(add_chains(e, graph, &own, below)?);
                }
            }
        }
        Ok((graph, made))
    })?;
    show(app, graph, made);
    Ok(())
}

// ---------- which films are meant ----------

fn can_start_picked(app: &App) -> Result<(), Reason> {
    let picked = app.picked_films();
    when(!picked.is_empty(), "no_output_selected")?;
    when(app.can_start_any(&picked), "no_output_ready")
}

fn can_start_all(app: &App) -> Result<(), Reason> {
    when(app.shown_in(Panel::Render).is_some(), "no_render")?;
    when(app.can_start_any(&app.films_in_use()), "no_output_ready")
}

/// The picked films that wait or are being made.
fn being_made(app: &App) -> Vec<FilmId> {
    let is_made = |f: &FilmId| app.films.of(f).is_some_and(|f| can_end(&f.progress));
    app.picked_films().into_iter().filter(is_made).collect()
}

fn can_end(progress: &ExportProgress) -> bool {
    progress.is_working() && *progress != ExportProgress::Stopping
}

fn can_stop(app: &App) -> bool {
    app.films.all().iter().any(|f| can_end(&f.progress))
}

fn made_by_picked(app: &App) -> Option<FilmId> {
    let is_done = |f: &FilmId| app.films.of(f).is_some_and(|f| matches!(f.progress, ExportProgress::Done(_)));
    app.picked_films().into_iter().find(is_done)
}

/// Is this film one of the node: it is its Output folder, or that lies in this group?
fn is_of(film: &FilmId, node: &Spot) -> bool {
    film.output == *node || {
        let way: Vec<ItemId> = node.path.iter().copied().chain([node.node]).collect();
        film.output.path.starts_with(&way)
    }
}

impl App {
    fn can_start_any(&self, films: &[FilmId]) -> bool {
        self.planned().iter().any(|p| films.contains(&p.film) && self.can_start_film(p))
    }

    /// The films of these nodes in the graph that is open in Render: those of an Output folder or of all that lie in a
    /// group. When there are none, those that come through one of them.
    fn films_at(&self, nodes: &[ItemId]) -> Vec<FilmId> {
        let Some(shown) = self.shown_in(Panel::Render) else { return Vec::new() };
        let spots: Vec<Spot> = nodes.iter().map(|n| shown.spot(*n)).collect();
        let plan = self.planned();
        let ends = plan.iter().filter(|p| spots.iter().any(|s| is_of(&p.film, s)));
        let ends: Vec<FilmId> = ends.map(|p| p.film.clone()).collect();
        if !ends.is_empty() {
            return ends;
        }
        let comes_through = |p: &&Planned| p.facts.as_ref().is_some_and(|f| f.way.iter().any(|s| spots.contains(s)));
        plan.iter().filter(comes_through).map(|p| p.film.clone()).collect()
    }

    /// Those of the picked nodes in Render.
    pub fn picked_films(&self) -> Vec<FilmId> {
        let Some(shown) = self.shown_in(Panel::Render) else { return Vec::new() };
        let nodes = self.store.project().graph(shown.graph).map_or(&[][..], |g| g.nodes());
        let picked = nodes.iter().map(|n| n.id).filter(|n| self.session.parts.contains(n));
        self.films_at(&picked.collect::<Vec<_>>())
    }

    /// The films of a node, whatever is picked.
    pub fn films_of(&self, node: ItemId) -> Vec<Planned> {
        let films = self.films_at(&[node]);
        self.planned().iter().filter(|p| films.contains(&p.film)).cloned().collect()
    }

    /// The films of this node, or of all that are picked when it is one of them: what a button on it is about.
    pub fn films_with(&self, node: ItemId) -> Vec<FilmId> {
        if self.session.parts.contains(&node) { self.picked_films() } else { self.films_at(&[node]) }
    }

    /// Those whose Output folders are not turned off.
    fn films_in_use(&self) -> Vec<FilmId> {
        self.planned().iter().filter(|p| p.is_on).map(|p| p.film.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use app_media::FilmKind;

    #[test]
    fn what_an_encode_offers_is_what_the_app_can_write() {
        use app_project::schema::{FILM_KINDS, FILM_RATES};
        assert_eq!(FILM_KINDS, FilmKind::ALL.map(FilmKind::code));
        let rates: Vec<String> = crate::frame_rates().map(|f| f.per_second().to_string()).collect();
        let known = |rate: &&str| *rate == "source" || rates.iter().any(|r| r.starts_with(*rate));
        assert!(FILM_RATES.iter().all(known), "{rates:?}");
    }
}
