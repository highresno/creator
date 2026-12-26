//! The films that wait and the one that is made, on the disk, so that they are gone on with when the app was stopped. Each
//! with the project as it was when he asked, one file for all films that were asked for together.

use app_commands::render::{Film, Films};
use app_commands::{ExportProgress, Notice};
use app_format::EXTENSION;
use app_project::graph::{FilmId, Spot};
use app_project::{ItemId, ParamKey, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::{fs, io};

/// In the folder of the app.
pub const QUEUE: &str = "film_queue";
const LIST: &str = "films.json";
/// A film the app has stopped in the middle of so many times is left out: it may be what stops it.
const TRIES: u32 = 2;

/// One film, as it stands on the disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Line {
    /// The number of the file with the project.
    project: u64,
    inside: Vec<ItemId>,
    output: ItemId,
    line: ParamKey,
    path: PathBuf,
    replace: bool,
    /// So many times the app has stopped while it was made.
    #[serde(default)]
    tries: u32,
    /// It is the one that is being made.
    #[serde(default)]
    begun: bool,
}

#[derive(Default)]
pub struct FilmQueue {
    /// `None` keeps nothing, for tests.
    folder: Option<PathBuf>,
    /// Those with a film in the line, and the numbers of their files.
    projects: Vec<(Arc<Project>, u64)>,
    tries: BTreeMap<PathBuf, u32>,
    /// What the disk has, or gets now.
    written: Vec<Line>,
    writing: Option<JoinHandle<()>>,
    /// He closes the app: a film that is half made has done nothing wrong.
    is_closing: bool,
}

impl FilmQueue {
    /// With what was left when the app stopped, and what he should know about it.
    pub fn open(folder: Option<&Path>) -> (Self, Vec<Film>, Vec<Notice>) {
        let mut queue = Self { folder: folder.map(|f| f.join(QUEUE)), ..Self::default() };
        let (mut films, mut told) = (Vec::new(), Vec::new());
        let Some(folder) = &queue.folder else { return (queue, films, told) };
        let Ok(text) = fs::read_to_string(folder.join(LIST)) else { return (queue, films, told) };
        let lines: Vec<Line> = serde_json::from_str(&text).unwrap_or_else(|why| {
            log::error!("the films that waited can not be read: {why}");
            Vec::new()
        });
        let mut opened: BTreeMap<u64, Option<Arc<Project>>> = BTreeMap::new();
        for line in &lines {
            let project = opened.entry(line.project).or_insert_with(|| {
                let file = file_of(folder, line.project);
                let opened = app_format::open(&file).inspect_err(|e| log::error!("{}: {e}", file.display()));
                opened.ok().map(|o| Arc::clone(o.store.project()))
            });
            let tries = line.tries + u32::from(line.begun);
            let Some(project) = project.clone().filter(|_| tries < TRIES) else {
                let name = app_commands::file_names::file_name(&line.path);
                told.push(Notice::new("message.film_given_up", name));
                continue;
            };
            queue.tries.insert(line.path.clone(), tries);
            let output = Spot { path: line.inside.clone().into(), node: line.output };
            let id = FilmId { output, line: line.line.clone() };
            films.push(Film::new(id, project, line.path.clone(), line.replace));
        }
        queue.projects = opened.into_iter().filter_map(|(number, project)| Some((project?, number))).collect();
        queue.written = lines;
        (queue, films, told)
    }

    /// Every frame. Writing happens on another thread.
    pub fn keep(&mut self, films: &Films) {
        if self.writing.as_ref().is_some_and(|w| !w.is_finished()) {
            return;
        }
        self.writing = None;
        let Some(folder) = self.folder.clone() else { return };
        let lines = self.lines(films);
        if lines == self.written {
            return;
        }
        let projects = self.projects.clone();
        self.written.clone_from(&lines);
        self.writing = Some(std::thread::spawn(move || {
            if let Err(why) = write(&folder, &lines, &projects) {
                log::error!("the films that wait could not be written down: {why}");
            }
        }));
    }

    /// What waits now is on the disk after this.
    pub fn close(&mut self, films: &Films) {
        self.is_closing = true;
        self.write_now(films);
    }

    fn write_now(&mut self, films: &Films) {
        for _ in 0..2 {
            if let Some(writing) = self.writing.take() {
                _ = writing.join();
            }
            self.keep(films);
        }
        if let Some(writing) = self.writing.take() {
            _ = writing.join();
        }
    }

    fn lines(&mut self, films: &Films) -> Vec<Line> {
        let left: Vec<&Film> =
            films.all().iter().filter(|f| f.progress.is_working() && f.progress != ExportProgress::Stopping).collect();
        self.projects.retain(|(project, _)| left.iter().any(|f| Arc::ptr_eq(&f.project, project)));
        self.tries.retain(|path, _| left.iter().any(|f| f.path == *path));
        let mut lines = Vec::new();
        for film in left {
            let known = self.projects.iter().find(|(p, _)| Arc::ptr_eq(p, &film.project)).map(|(_, n)| *n);
            let project = known.unwrap_or_else(|| {
                // Never the number of a file that is there: the disk may still have the old list.
                let taken = self.projects.iter().map(|(_, n)| *n).chain(self.written.iter().map(|l| l.project));
                let free = taken.max().map_or(1, |n| n + 1);
                self.projects.push((Arc::clone(&film.project), free));
                free
            });
            lines.push(Line {
                project,
                inside: film.id.output.path.to_vec(),
                output: film.id.output.node,
                line: film.id.line.clone(),
                path: film.path.clone(),
                replace: film.replace,
                tries: self.tries.get(&film.path).copied().unwrap_or_default(),
                begun: film.progress != ExportProgress::Waiting && !self.is_closing,
            });
        }
        lines
    }
}

fn file_of(folder: &Path, number: u64) -> PathBuf {
    folder.join(format!("{number}.{EXTENSION}"))
}

/// The projects first, so that the list never names one that is not there.
fn write(folder: &Path, lines: &[Line], projects: &[(Arc<Project>, u64)]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    for (project, number) in projects {
        let file = file_of(folder, *number);
        if !file.exists() {
            app_format::save(project, &file).map_err(io::Error::other)?;
        }
    }
    let (list, coming) = (folder.join(LIST), folder.join(format!("{LIST}.part")));
    fs::write(&coming, serde_json::to_vec(lines)?)?;
    fs::rename(&coming, &list)?;
    for file in fs::read_dir(folder)?.filter_map(|e| Some(e.ok()?.path())) {
        let number = file.file_stem().and_then(|n| n.to_str()).and_then(|n| n.parse::<u64>().ok());
        let is_ours = file.extension().is_some_and(|e| e == EXTENSION);
        if is_ours && number.is_some_and(|n| projects.iter().all(|(_, used)| *used != n)) {
            fs::remove_file(&file)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::AnyId;

    fn film(project: &Arc<Project>, name: &str) -> Film {
        let output = Spot { path: Arc::default(), node: ItemId::from_number(7) };
        Film::new(FilmId { output, line: ParamKey::new("1") }, Arc::clone(project), name.into(), false)
    }

    fn names(films: &[Film]) -> Vec<String> {
        films.iter().map(Film::file_name).collect()
    }

    #[test]
    fn what_waited_is_gone_on_with_and_what_stops_the_app_is_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let files = || fs::read_dir(folder.path().join(QUEUE)).unwrap().count();
        let (mut queue, left, _) = FilmQueue::open(Some(folder.path()));
        assert!(left.is_empty());
        let (project, mut films) = (Arc::default(), Films::default());
        films.go_on_with(vec![film(&project, "a.mov"), film(&project, "b.mov")]);
        films.begin(0);
        queue.write_now(&films);
        assert_eq!(files(), 2, "one project for both, and the list");

        // He closes the app himself.
        queue.close(&films);
        assert!(FilmQueue::open(Some(folder.path())).0.written.iter().all(|l| !l.begun));
        queue.is_closing = false;
        queue.write_now(&films);

        // The app stops while the first is made, and once more.
        let (mut queue, left, told) = FilmQueue::open(Some(folder.path()));
        assert_eq!((names(&left), told.len()), (vec!["a.mov".to_owned(), "b.mov".to_owned()], 0));
        assert!(Arc::ptr_eq(&left[0].project, &left[1].project));
        let mut films = Films::default();
        films.go_on_with(left);
        films.begin(0);
        queue.write_now(&films);
        let (mut queue, left, told) = FilmQueue::open(Some(folder.path()));
        assert_eq!((names(&left), told.len()), (vec!["b.mov".to_owned()], 1));

        queue.close(&Films::default());
        assert!(FilmQueue::open(Some(folder.path())).1.is_empty());
        assert_eq!(files(), 1, "only the empty list");
    }
}
