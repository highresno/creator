//! What each film is called and where it goes, and the list of all of them before any is made.

use super::films::Film;
use super::packing;
use crate::file_names::as_file_name;
use crate::keys::Panel;
use crate::{App, ExportProgress, FileRequest};
use app_project::graph::{FilmFacts, FilmId, Flat, NameFacts, Source, Spot};
use app_project::{Address, EditError, GraphId, ParamKey, Project, Thing, Value};
use app_time::Frame;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// So many versions are tried.
const VERSIONS: u32 = 100_000;

/// A film of the graph that is open in Render, before it is made.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub film: FilmId,
    /// The Output folder is on, and the groups around it.
    pub is_on: bool,
    /// `None` = no Encode on its way, or nothing comes in.
    pub facts: Option<FilmFacts>,
    /// Where it goes. Empty when it can not be made.
    pub path: PathBuf,
    /// The folders below the one he has chosen, and its name.
    pub shown: PathBuf,
    /// The film that is there goes.
    pub replace: bool,
    /// The number a Version rule puts in.
    pub version: u32,
}

/// What the folder he chooses now is for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FolderFor {
    Values(Vec<Address>),
    /// What this input of the open graph starts with.
    Default(ParamKey),
}

impl Default for FolderFor {
    fn default() -> Self {
        Self::Values(Vec::new())
    }
}

/// A place for a film.
struct Found {
    path: PathBuf,
    replace: bool,
    version: u32,
}

/// What the list was worked out from.
type From = (u64, Option<GraphId>, app_project::graph::Clock, u64, Option<PathBuf>);

/// The last list. It is asked for many times in each picture.
#[derive(Default)]
pub(crate) struct Plans(Option<(From, Rc<Vec<Planned>>)>);

/// Where a film goes, for each version of it.
struct Route<'a> {
    flat: Flat<'a>,
    film: &'a FilmId,
    facts: &'a FilmFacts,
    original: String,
    workflow: String,
    folder: PathBuf,
    ending: &'static str,
}

/// What a comp is called, or a file without its ending.
fn original(project: &Project, thing: Thing) -> String {
    let name = app_labels::thing(project, thing);
    let Thing::Media(id) = thing else { return name };
    let ending = project.media_item(id).and_then(|m| Path::new(&m.path).extension()).map(|e| e.to_string_lossy());
    let cut = ending.and_then(|e| {
        let (stem, end) = name.rsplit_once('.')?;
        (end.eq_ignore_ascii_case(&e) && !stem.is_empty()).then(|| stem.to_owned())
    });
    cut.unwrap_or(name)
}

/// What the graph is called that this node lies in.
fn home_of(project: &Project, spot: &Spot) -> String {
    let home = project.holder(spot.node).filter(|h| matches!(h, Thing::Graph(_)));
    home.map(|h| app_labels::thing(project, h)).unwrap_or_default()
}

impl<'a> Route<'a> {
    fn new(app: &'a App, film: &'a FilmId, facts: &'a FilmFacts) -> Option<Self> {
        let project = &**app.store.project();
        let flat = Flat::of_film(project, film)?;
        let chosen = match flat.setting(&film.output, "file_folder") {
            Some(Value::Text(words)) if !words.is_empty() => Some(PathBuf::from(&*words)),
            _ => None,
        };
        Some(Self {
            original: original(project, facts.lead.thing()),
            workflow: home_of(project, &film.output),
            folder: chosen.or_else(|| app.export.choice.folder.clone()).unwrap_or_default(),
            ending: packing(project, film)?.1.kind.ending(),
            flat,
            film,
            facts,
        })
    }

    fn names(&self, app: &App, version: u32) -> NameFacts<'_> {
        let (original, workflow) = (self.original.as_str(), self.workflow.as_str());
        NameFacts { film: self.facts, original, workflow, clock: app.clock, version }
    }

    /// Below the folder he has chosen.
    fn shown(&self, app: &App, version: u32) -> PathBuf {
        let facts = self.names(app, version);
        let name = self.flat.name_after(&self.facts.way, &facts);
        let folders = self.flat.folders_of(&self.film.output, &facts, &name);
        let folders: PathBuf = folders.iter().map(|f| as_file_name(f)).collect();
        folders.join(format!("{}.{}", as_file_name(&name), self.ending))
    }

    /// The place, and whether a film that is there may go. `is_taken` = by a file; `is_asked` = by another film that is
    /// still to be made, and that one never goes.
    fn find(
        &self,
        app: &App,
        may_replace: bool,
        is_taken: &dyn Fn(&Path) -> bool,
        is_asked: &dyn Fn(&Path) -> bool,
    ) -> Found {
        let place = |version| self.folder.join(self.shown(app, version));
        let replaces = may_replace && &*self.flat.code(&self.film.output, "if_file_exists") == "replace";
        let first = place(1);
        if self.flat.counts_versions(&self.film.output, &self.facts.way) {
            // His own rule counts, so the lowest number that is free is the one.
            let mut last = first.clone();
            for version in 1..VERSIONS {
                let path = if version == 1 { first.clone() } else { place(version) };
                if version > 1 && path == last {
                    // The number is cut away again by a rule after it.
                    break;
                }
                if !is_taken(&path) && !is_asked(&path) {
                    let goes = replaces && version > 1 && !is_asked(&last);
                    let newest = Found { path: last, replace: true, version: version - 1 };
                    return if goes { newest } else { Found { path, replace: false, version } };
                }
                last = path;
            }
        }
        if replaces && !is_asked(&first) {
            return Found { path: first, replace: true, version: 1 };
        }
        Found { path: new_version(&first, |p| is_taken(p) || is_asked(p)), replace: false, version: 1 }
    }
}

/// `Intro.mov`, then `Intro_v002.mov`, `Intro_v003.mov`: the first after this one that nobody has.
fn new_version(path: &Path, is_taken: impl Fn(&Path) -> bool) -> PathBuf {
    if !is_taken(path) {
        return path.to_path_buf();
    }
    let words = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ending) = (words(path.file_stem()), words(path.extension()));
    let version = stem.rsplit_once("_v").and_then(|(name, number)| {
        let is_number = number.len() >= 3 && number.bytes().all(|b| b.is_ascii_digit());
        Some((name.to_owned(), number.parse::<u32>().ok().filter(|_| is_number)?))
    });
    let (name, now) = version.unwrap_or((stem, 1));
    let later = (now.saturating_add(1)..).map(|n| path.with_file_name(format!("{name}_v{n:03}.{ending}")));
    later.into_iter().find(|p| !is_taken(p)).unwrap_or_default()
}

impl App {
    /// Where these go, one after the other, so that no two get the same place.
    fn plan(&self, films: &[FilmId], may_replace: bool, is_taken: &dyn Fn(&Path) -> bool) -> Vec<Planned> {
        let project = self.store.project();
        let working = self.films.all().iter().filter(|f| f.progress.is_working());
        // Windows does not mind how a name is written.
        let small = |p: &Path| p.to_string_lossy().to_lowercase();
        let mut asked: BTreeSet<String> = working.map(|f| small(&f.path)).collect();
        let plan = films.iter().map(|film| {
            let facts = project.film_facts(film);
            let route = facts.as_ref().and_then(|facts| Route::new(self, film, facts));
            let found = route.map(|r| {
                let found = r.find(self, may_replace, is_taken, &|p| asked.contains(&small(p)));
                (found.path.strip_prefix(&r.folder).unwrap_or(&found.path).to_path_buf(), found)
            });
            let nowhere = || (PathBuf::new(), Found { path: PathBuf::new(), replace: false, version: 1 });
            let (shown, Found { path, replace, version }) = found.unwrap_or_else(nowhere);
            let is_on = project.is_output_on(&film.output);
            if is_on {
                asked.insert(small(&path));
            }
            Planned { film: film.clone(), is_on, facts, path, shown, replace, version }
        });
        plan.collect()
    }

    /// Every film of the graph that is open in Render, from the top down.
    pub fn planned(&self) -> Rc<Vec<Planned>> {
        let root = self.shown_in(Panel::Render).map(|s| s.root);
        let asked = self.films.all().iter().filter(|f| f.progress.is_working()).count() as u64;
        // Both only ever make the list new.
        let turn = self.taken.turn.wrapping_mul(1 << 16).wrapping_add(asked);
        let now = (self.store.revision(), root, self.clock, turn, self.export.choice.folder.clone());
        if let Some((_, plan)) = self.plans.borrow().0.as_ref().filter(|(from, _)| *from == now) {
            return Rc::clone(plan);
        }
        let films = root.map(|root| self.store.project().films(root)).unwrap_or_default();
        let plan = Rc::new(self.plan(&films, true, &|p| self.taken.has(p)));
        self.plans.borrow_mut().0 = Some((now, Rc::clone(&plan)));
        plan
    }

    /// Each frame that the list is on the screen: is a film there already?
    pub fn look_at_places(&mut self) {
        let plan = self.planned();
        let folders: BTreeSet<&Path> = plan.iter().filter_map(|p| p.path.parent()).collect();
        self.taken.look(folders);
    }

    /// Something comes out of it, and it is not under way already.
    pub fn can_start_film(&self, film: &Planned) -> bool {
        film.facts.as_ref().is_some_and(|f| f.range.start < f.range.end)
            && !self.films.of(&film.film).is_some_and(|f| f.progress.is_working())
    }

    /// What he should know about a film that is not being made: why the last one failed, or why there can be none.
    pub fn film_trouble(&self, film: &Planned) -> Option<String> {
        let label = |code| Some(app_labels::text(code).to_owned());
        match &film.facts {
            None => return label("error.export.no_encode"),
            Some(facts) if facts.range.start >= facts.range.end => return label("error.export.no_frames"),
            Some(_) => {}
        }
        match &self.films.of(&film.film)?.progress {
            ExportProgress::Failed(why, about) => Some(crate::Notice::new(why, about.as_str()).text()),
            _ => None,
        }
    }

    /// Puts them in the line, in this order.
    pub fn start_films(&mut self, films: &[FilmId]) {
        self.ask_for_films(films, true);
    }

    /// The same for another than him: never in the place of a film that is there, whatever the nodes say.
    pub fn start_new_films(&mut self, films: &[FilmId]) {
        self.ask_for_films(films, false);
    }

    fn ask_for_films(&mut self, films: &[FilmId], may_replace: bool) {
        let is_ready = |film: &&FilmId| {
            let facts = self.store.project().film_facts(film);
            let is_under_way = self.films.of(film).is_some_and(|f| f.progress.is_working());
            facts.is_some_and(|f| f.range.start < f.range.end) && !is_under_way
        };
        let ready: Vec<FilmId> = films.iter().filter(is_ready).cloned().collect();
        let project = self.store.without_held();
        for film in self.plan(&ready, may_replace, &|p| p.exists()) {
            self.films.ask(Film::new(film.film, Arc::clone(&project), film.path, film.replace));
        }
    }

    /// The cross beside a film in the list.
    pub fn stop_film(&mut self, place: usize) {
        let Some(film) = self.films.get(place).map(|f| (f.id.clone(), f.elsewhere)) else { return };
        self.films.stop(|f| f.id == film.0 && f.elsewhere == film.1);
    }

    /// Where the folder of an Output is kept: on itself, or on the group that has it as a value of its own.
    fn folder_of(&self, output: &Spot, line: &FilmId) -> Option<Address> {
        let flat = Flat::of_film(self.store.project(), line)?;
        let own = Address::new(Thing::Item(output.node), "file_folder");
        Some(match Flat::into(&flat, output, &output.socket("file_folder")) {
            Some(Source::Input { owner, key }) => Address { owner, param: key },
            Some(_) => return None,
            None => own,
        })
    }

    /// He chooses a folder for these films in the window for files. They share it.
    pub(super) fn choose_folder_of(&mut self, films: &[FilmId]) {
        let at: BTreeSet<Address> = films.iter().filter_map(|f| self.folder_of(&f.output, f)).collect();
        self.choose_folder(at.into_iter().collect());
    }

    /// He chooses a folder for these values, then it goes to [`App::put_folder`].
    pub fn choose_folder(&mut self, at: Vec<Address>) {
        if !at.is_empty() {
            self.folder_for = FolderFor::Values(at);
            self.file_requests.push(FileRequest::ChooseFolder);
        }
    }

    /// He chooses the folder that new users of the open graph begin with for this input.
    pub fn choose_default_folder(&mut self, input: ParamKey) {
        self.folder_for = FolderFor::Default(input);
        self.file_requests.push(FileRequest::ChooseFolder);
    }

    /// The folder that is there now, for the window to open in.
    pub fn folder_now(&self) -> Option<PathBuf> {
        let value = match &self.folder_for {
            FolderFor::Values(all) => all.first().and_then(|at| self.store.project().value(at, Frame(0))),
            FolderFor::Default(key) => self.open_graph()?.input(key.as_str()).map(|i| i.default.clone()),
        };
        let own = if let Some(Value::Text(words)) = value { Some(PathBuf::from(&*words)) } else { None };
        own.filter(|f| f.is_absolute()).or_else(|| self.export.choice.folder.clone())
    }

    pub fn put_folder(&mut self, folder: &Path) -> Result<(), EditError> {
        let words = Value::Text(folder.to_string_lossy().into());
        let all = match std::mem::take(&mut self.folder_for) {
            FolderFor::Values(all) => all,
            FolderFor::Default(key) => return self.change_input(&key, |i| i.default = words),
        };
        self.store.edit("render.choose_place", self.place(), |e| {
            all.iter().try_for_each(|at| e.change_value(at, Frame(0), &words, false))
        })
    }

    /// What the film is called when it has come through this node. `None` = none comes through it.
    pub fn name_at(&self, node: &Spot) -> Option<String> {
        let plan = self.planned();
        plan.iter().find_map(|planned| {
            let facts = planned.facts.as_ref()?;
            let at = facts.way.iter().position(|s| s == node)?;
            let route = Route::new(self, &planned.film, facts)?;
            Some(route.flat.name_after(facts.way.get(at..)?, &route.names(self, planned.version)))
        })
    }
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
        assert_eq!(after("a/Intro.mp4", &["a/Intro.mp4"]), Path::new("a/Intro_v002.mp4"));
        assert_eq!(after("a/Intro.mov", &["a/Intro.mov", "a/Intro_v002.mov"]), Path::new("a/Intro_v003.mov"));
        assert_eq!(after("Intro_v007.mov", &["Intro_v007.mov"]), Path::new("Intro_v008.mov"));
        assert_eq!(
            after("My_v2.mov", &["My_v2.mov"]),
            Path::new("My_v2_v002.mov"),
            "his own way of counting is left alone"
        );
    }
}
