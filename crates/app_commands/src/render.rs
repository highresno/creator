//! Render: comps go into a graph, and each Output node of it is a film. Which films wait, which one is being made, and
//! where each of them goes. The window makes them, one at a time, from the project as it was when he asked.

use crate::export::FILM;
use crate::file_names::{as_file_name, file_name};
use crate::keys::Panel;
use crate::needs::when;
use crate::nodes::Board;
use crate::{ActsOn, App, Command, ExportProgress, FileRequest, LayoutRequest, Need, Reason, ViewRequest};
use app_media::{FilmColor, FilmKind};
use app_project::graph::{IN, OUT, Socket, kind};
use app_project::{
    Address, CompId, Edit, EditError, Graph, GraphId, ItemId, Name, ParamSet, Project, Prop, Thing, Value,
};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// From a comp to the Output beside it, and from one pair down to the next.
const APART: [f64; 2] = [288.0, 32.0];

/// One film he has asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Film {
    pub output: ItemId,
    /// As it was when he asked: what he does meanwhile is not in the film.
    pub project: Arc<Project>,
    pub path: PathBuf,
    /// The film that is there may go. He has chosen that on the Output.
    pub replace: bool,
    pub progress: ExportProgress,
    /// He has opened another project since.
    elsewhere: bool,
}

/// What an Output says about how its film is packed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Packing {
    pub comp: CompId,
    pub kind: FilmKind,
    pub alpha: bool,
    pub color: FilmColor,
    pub sound: bool,
}

impl Film {
    pub fn packing(&self) -> Option<Packing> {
        packing(&self.project, self.output)
    }

    pub fn file_name(&self) -> String {
        file_name(&self.path)
    }
}

/// `None` = no comp is wired to it.
pub fn packing(project: &Project, output: ItemId) -> Option<Packing> {
    let comp = project.film_facts(output)?.lead;
    let params = &project.item(output)?.params;
    let kind = FilmKind::from_code(choice(params, "film_kind")).unwrap_or(FilmKind::Prores422Hq);
    Some(Packing {
        comp,
        kind,
        alpha: kind.can_have_alpha() && is_on(params, "film_alpha"),
        // What is not one of these is left to the app, and that is never HDR.
        color: FilmColor::from_profile(choice(params, "color_profile")).unwrap_or_default(),
        sound: is_on(params, "film_sound"),
    })
}

fn choice<'a>(params: &'a ParamSet, key: &str) -> &'a str {
    match params.get(key).map(|p| &p.base) {
        Some(Value::Choice(code)) => code,
        _ => "",
    }
}

fn is_on(params: &ParamSet, key: &str) -> bool {
    matches!(params.get(key).map(|p| &p.base), Some(Value::Bool(true)))
}

fn written<'a>(params: &'a ParamSet, key: &str) -> Option<&'a str> {
    match params.get(key).map(|p| &p.base) {
        Some(Value::Text(words)) => Some(&**words).filter(|w| !w.is_empty()),
        _ => None,
    }
}

/// The films he has asked for, in the order they are made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Films {
    all: Vec<Film>,
}

impl Films {
    pub fn all(&self) -> &[Film] {
        &self.all
    }

    /// The last one this Output made or will make.
    pub fn of(&self, output: ItemId) -> Option<&Film> {
        self.all.iter().find(|f| f.output == output && !f.elsewhere)
    }

    /// Is there anything left to do?
    pub fn is_working(&self) -> bool {
        self.all.iter().any(|f| f.progress.is_working())
    }

    /// The place of the one that is next.
    pub fn next(&self) -> Option<usize> {
        self.all.iter().position(|f| f.progress == ExportProgress::Waiting)
    }

    pub fn get(&self, place: usize) -> Option<&Film> {
        self.all.get(place)
    }

    /// The one that is being made. There is never more than one.
    pub fn making(&mut self) -> Option<&mut Film> {
        let is_made = |f: &&mut Film| f.progress.is_working() && f.progress != ExportProgress::Waiting;
        self.all.iter_mut().find(is_made)
    }

    pub fn begin(&mut self, place: usize) {
        if let Some(film) = self.all.get_mut(place) {
            film.progress = ExportProgress::Working { done: 0, all: 0, left: None };
        }
    }

    fn ask(&mut self, film: Film) {
        self.all.retain(|f| f.elsewhere || f.output != film.output);
        self.all.push(film);
    }

    /// One that waits is gone at once; the one being made stops as soon as it can.
    fn stop(&mut self, is_meant: impl Fn(&Film) -> bool) {
        self.all.retain(|f| f.progress != ExportProgress::Waiting || !is_meant(f));
        for film in self.all.iter_mut().filter(|f| f.progress.is_working() && is_meant(f)) {
            film.progress = ExportProgress::Stopping;
        }
    }

    pub(crate) fn stop_all(&mut self) {
        self.stop(|_| true);
    }

    /// He opens another project. What he asked for is still made; the rest is forgotten.
    pub(crate) fn leave_project(&mut self) {
        self.all.retain(|f| f.progress.is_working());
        self.all.iter_mut().for_each(|f| f.elsewhere = true);
    }
}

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
            let comps: Vec<CompId> = app.comp().map(|c| c.id).into_iter().collect();
            let (graph, made) = app.store.edit("render.new_setup", app.place(), |e| {
                let graph = new_setup(e, rate(e.project(), &comps))?;
                Ok((graph, add_films(e, graph, &comps, [0.0; 2])?))
            })?;
            show(app, graph, made);
            Ok(())
        }),
        on("render.add_comp", Need::Check(has_a_comp), send_comps),
        on("render.start_picked", Need::Check(can_start_picked), |app| {
            app.start_films(&app.picked_outputs());
            Ok(())
        }),
        on("render.start_all", Need::Check(can_start_all), |app| {
            app.start_films(&app.outputs_in_use());
            Ok(())
        }),
        on("render.cancel", Need::Check(|a| when(can_stop(a), "not_exporting")), |app| {
            let picked = being_made(app);
            app.films.stop(|f| picked.is_empty() || !f.elsewhere && picked.contains(&f.output));
            Ok(())
        }),
        on("render.choose_place", Need::Check(|a| when(!a.picked_outputs().is_empty(), "no_output_selected")), |app| {
            let outputs = app.picked_outputs();
            app.file_requests.extend(outputs.first().map(|o| FileRequest::ChooseFilmPlace(*o)));
            Ok(())
        }),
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

fn rate(project: &Project, comps: &[CompId]) -> Fps {
    comps.first().and_then(|c| project.comp(*c)).map_or(crate::add_cmds::USUAL.1, |c| c.fps)
}

/// A comp and an Output for each, wired together, from `at` and down. Gives the Outputs.
fn add_films(e: &mut Edit<'_>, graph: GraphId, comps: &[CompId], at: [f64; 2]) -> Result<Vec<ItemId>, EditError> {
    let (mut made, [x, mut y]) = (Vec::new(), at);
    for comp in comps {
        let source = e.add_node(graph, kind::COMP, [x, y])?;
        let value = Prop::fixed(Value::Ref(Some(Thing::Comp(*comp))));
        e.item(source)?.params.insert("comp", value);
        let output = e.add_node(graph, kind::FILE, [x + APART[0], y])?;
        e.link(graph, &Socket::new(source, OUT), &Socket::new(output, IN))?;
        made.push(output);
        let board = Board::new(e.project(), graph, &Default::default());
        y = board.and_then(|b| b.around([source, output])).map_or(y, |[_, low]| low[1]) + APART[1];
    }
    Ok(made)
}

// ---------- comps ----------

/// Those he has picked in Media when he is there, else the open one.
fn comps_to_send(app: &App) -> Vec<CompId> {
    let comp = |thing| if let Thing::Comp(id) = thing { Some(id) } else { None };
    let picked = if app.panel == Some(Panel::Media) { app.as_shown(app.picked_media()) } else { Vec::new() };
    let picked: Vec<CompId> = picked.into_iter().filter_map(comp).collect();
    if picked.is_empty() { app.comp().map(|c| c.id).into_iter().collect() } else { picked }
}

fn has_a_comp(app: &App) -> Result<(), Reason> {
    when(!comps_to_send(app).is_empty(), "no_comp")
}

/// Into the setup that is open in Render, or a first one. A comp that is there already is only picked.
fn send_comps(app: &mut App) -> Result<(), EditError> {
    let comps = comps_to_send(app);
    let open = app.shown_in(Panel::Render).map(|s| s.root);
    let home = open.and_then(|g| app.store.project().graph(g)).cloned();
    let shows = |graph: &Graph, comp: CompId| {
        let is_it = |p: &Prop| p.base == Value::Ref(Some(Thing::Comp(comp)));
        let mut nodes = graph.nodes().iter().filter(|n| n.kind.as_str() == kind::COMP);
        nodes.find(|n| n.params.get("comp").is_some_and(is_it)).map(|n| n.id)
    };
    let there: Vec<ItemId> = home.iter().flat_map(|g| comps.iter().filter_map(|c| shows(g, *c))).collect();
    let new: Vec<CompId> = comps.into_iter().filter(|c| home.as_ref().is_none_or(|g| shows(g, *c).is_none())).collect();
    let sizes = app.session.nodes.of(Panel::Render).sizes.clone();
    let below = home.as_ref().and_then(|g| {
        let [[left, _], [_, low]] =
            Board::new(app.store.project(), g.id, &sizes)?.around(g.nodes().iter().map(|n| n.id))?;
        Some([left, low + APART[1]])
    });
    let (graph, made) = if let (Some(graph), true) = (open, new.is_empty()) {
        (graph, there)
    } else {
        app.store.edit("render.add_comp", app.place(), |e| {
            let graph = match open {
                Some(graph) => graph,
                None => new_setup(e, rate(e.project(), &new))?,
            };
            Ok((graph, add_films(e, graph, &new, below.unwrap_or_default())?))
        })?
    };
    show(app, graph, made);
    Ok(())
}

// ---------- films ----------

fn can_start_picked(app: &App) -> Result<(), Reason> {
    let picked = app.picked_outputs();
    when(!picked.is_empty(), "no_output_selected")?;
    when(picked.iter().any(|o| app.can_start_film(*o)), "no_output_ready")
}

fn can_start_all(app: &App) -> Result<(), Reason> {
    when(app.shown_in(Panel::Render).is_some(), "no_render")?;
    when(app.outputs_in_use().iter().any(|o| app.can_start_film(*o)), "no_output_ready")
}

/// The picked Outputs whose films wait or are being made.
fn being_made(app: &App) -> Vec<ItemId> {
    let is_made = |o: &ItemId| app.films.of(*o).is_some_and(|f| can_end(&f.progress));
    app.picked_outputs().into_iter().filter(is_made).collect()
}

fn can_end(progress: &ExportProgress) -> bool {
    progress.is_working() && *progress != ExportProgress::Stopping
}

fn can_stop(app: &App) -> bool {
    app.films.all().iter().any(|f| can_end(&f.progress))
}

fn made_by_picked(app: &App) -> Option<ItemId> {
    let is_done = |o: &ItemId| app.films.of(*o).is_some_and(|f| matches!(f.progress, ExportProgress::Done(_)));
    app.picked_outputs().into_iter().find(is_done)
}

impl App {
    /// The picked Outputs of the graph that is open in Render.
    pub fn picked_outputs(&self) -> Vec<ItemId> {
        self.outputs().into_iter().filter(|o| self.session.parts.contains(o)).collect()
    }

    /// The Outputs of that graph, from the top down.
    pub fn outputs(&self) -> Vec<ItemId> {
        let shown = self.shown_in(Panel::Render);
        shown.map(|s| self.store.project().film_outputs(s.root)).unwrap_or_default()
    }

    /// Those that are not turned off.
    fn outputs_in_use(&self) -> Vec<ItemId> {
        let is_on = |o: &ItemId| self.store.project().item(*o).is_some_and(|i| i.enabled);
        self.outputs().into_iter().filter(is_on).collect()
    }

    /// This one, or all that are picked when it is one of them: what a button on an Output is about.
    pub fn outputs_with(&self, output: ItemId) -> Vec<ItemId> {
        let picked = self.picked_outputs();
        if picked.contains(&output) { picked } else { vec![output] }
    }

    /// A comp is wired to it, and it is not under way already.
    pub fn can_start_film(&self, output: ItemId) -> bool {
        self.store.project().film_facts(output).is_some_and(|f| f.range.start < f.range.end)
            && !self.films.of(output).is_some_and(|f| f.progress.is_working())
    }

    /// What he should know about the film of an Output that is not being made: why the last one failed, or why there
    /// can be none.
    pub fn film_trouble(&self, output: ItemId) -> Option<String> {
        let facts = self.store.project().film_facts(output)?;
        if facts.range.start >= facts.range.end {
            return Some(app_labels::text("error.export.no_frames").to_owned());
        }
        match &self.films.of(output)?.progress {
            ExportProgress::Failed(why, about) => Some(crate::Notice::new(why, about.as_str()).text()),
            _ => None,
        }
    }

    /// Puts them in the line, in this order.
    pub fn start_films(&mut self, outputs: &[ItemId]) {
        self.ask_for_films(outputs, true);
    }

    /// The same for another than him: never in the place of a film that is there, whatever the Outputs say.
    pub fn start_new_films(&mut self, outputs: &[ItemId]) {
        self.ask_for_films(outputs, false);
    }

    fn ask_for_films(&mut self, outputs: &[ItemId], may_replace: bool) {
        let ready: Vec<ItemId> = outputs.iter().copied().filter(|o| self.can_start_film(*o)).collect();
        for output in ready {
            let Some((wanted, mut replace)) = self.film_place(output) else { continue };
            let asked: BTreeSet<PathBuf> =
                self.films.all().iter().filter(|f| f.progress.is_working()).map(|f| f.path.clone()).collect();
            // Two of them never write over each other, whatever they say about older films.
            replace &= may_replace && !asked.contains(&wanted);
            let path = if replace { wanted } else { new_version(&wanted, |p| p.exists() || asked.contains(p)) };
            let project = self.store.without_held();
            let progress = ExportProgress::Waiting;
            self.films.ask(Film { output, project, path, replace, progress, elsewhere: false });
        }
    }

    /// The cross beside a film in the list.
    pub fn stop_film(&mut self, place: usize) {
        let Some(film) = self.films.get(place).map(|f| (f.output, f.elsewhere)) else { return };
        self.films.stop(|f| (f.output, f.elsewhere) == film);
    }

    /// The file an Output is about, before a new version is made of it, and whether an older one may go.
    pub fn film_place(&self, output: ItemId) -> Option<(PathBuf, bool)> {
        let project = self.store.project();
        let item = project.item(output)?;
        let name = written(&item.params, "file_name").map(str::to_owned).or_else(|| {
            let comp = app_labels::thing(project, Thing::Comp(project.film_facts(output)?.lead));
            // A name he gave the node tells its film from the others of the same comp.
            let own = item.name.as_ref().map(|n| app_labels::name(n, None));
            Some(own.map_or(comp.clone(), |own| format!("{comp} {own}")))
        })?;
        let folder = written(&item.params, "file_folder").map(PathBuf::from);
        let folder = folder.or_else(|| self.export.choice.folder.clone()).unwrap_or_default();
        let path = folder.join(format!("{}.{FILM}", as_file_name(&name)));
        Some((path, choice(&item.params, "if_file_exists") == "replace"))
    }

    /// He has chosen a place in the system's window. When several Outputs are meant they share the folder, and only one
    /// can have the name.
    pub fn put_film_in(&mut self, output: ItemId, path: &Path) -> Result<(), EditError> {
        let outputs = self.outputs_with(output);
        let words = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
        let (folder, name) = (words(path.parent().map(Path::as_os_str)), words(path.file_stem()));
        self.store.edit("render.choose_place", self.place(), |e| {
            for output in &outputs {
                let mut put = |key: &str, words: &str| {
                    let at = Address::new(Thing::Item(*output), key);
                    e.change_value(&at, Frame(0), &Value::Text(words.into()), false)
                };
                put("file_folder", &folder)?;
                if outputs.len() == 1 {
                    put("file_name", &name)?;
                }
            }
            Ok(())
        })
    }
}

/// `Intro.mov`, then `Intro_v002.mov`, `Intro_v003.mov`: the first after this one that nobody has.
fn new_version(path: &Path, is_taken: impl Fn(&Path) -> bool) -> PathBuf {
    if !is_taken(path) {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let version = stem.rsplit_once("_v").and_then(|(name, number)| {
        let is_number = number.len() >= 3 && number.bytes().all(|b| b.is_ascii_digit());
        Some((name.to_owned(), number.parse::<u32>().ok().filter(|_| is_number)?))
    });
    let (name, now) = version.unwrap_or((stem, 1));
    let later = (now.saturating_add(1)..).map(|n| path.with_file_name(format!("{name}_v{n:03}.{FILM}")));
    later.into_iter().find(|p| !is_taken(p)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_version_counts_on_from_the_last_and_never_takes_one_that_is_there() {
        let after = |path: &str, there: &[&str]| {
            let is_taken = |p: &Path| there.iter().any(|t| Path::new(t) == p);
            new_version(Path::new(path), is_taken)
        };
        assert_eq!(after("a/Intro.mov", &[]), Path::new("a/Intro.mov"));
        assert_eq!(after("a/Intro.mov", &["a/Intro.mov"]), Path::new("a/Intro_v002.mov"));
        assert_eq!(after("a/Intro.mov", &["a/Intro.mov", "a/Intro_v002.mov"]), Path::new("a/Intro_v003.mov"));
        assert_eq!(after("Intro_v007.mov", &["Intro_v007.mov"]), Path::new("Intro_v008.mov"));
        assert_eq!(
            after("My_v2.mov", &["My_v2.mov"]),
            Path::new("My_v2_v002.mov"),
            "his own way of counting is left alone"
        );
    }

    #[test]
    fn what_an_output_offers_is_what_the_app_can_write() {
        use app_project::schema::{FILM_KINDS, FILM_RATES};
        assert_eq!(FILM_KINDS, FilmKind::ALL.map(FilmKind::code));
        let rates: Vec<String> = crate::frame_rates().map(|f| f.per_second().to_string()).collect();
        let known = |rate: &&str| *rate == "source" || rates.iter().any(|r| r.starts_with(*rate));
        assert!(FILM_RATES.iter().all(known), "{rates:?}");
    }
}
