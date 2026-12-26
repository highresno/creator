//! The films he has asked for: which wait, which one is being made, and how each is packed.

use crate::ExportProgress;
use crate::file_names::file_name;
use app_media::{FilmColor, FilmKind, Squeeze};
use app_project::graph::{FilmFacts, FilmId, Flat};
use app_project::{Project, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// One film he has asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Film {
    pub id: FilmId,
    /// As it was when he asked: what he does meanwhile is not in the film.
    pub project: Arc<Project>,
    pub path: PathBuf,
    /// The film that is there may go. He has chosen that on the Output folder.
    pub replace: bool,
    pub progress: ExportProgress,
    /// He has opened another project since.
    pub(super) elsewhere: bool,
}

impl Film {
    pub fn new(id: FilmId, project: Arc<Project>, path: PathBuf, replace: bool) -> Self {
        Self { id, project, path, replace, progress: ExportProgress::Waiting, elsewhere: false }
    }

    /// The project to make it from, where every file in a Media node is a comp.
    pub fn to_make(&self) -> Arc<Project> {
        self.project.with_files_as_comps().map_or_else(|| Arc::clone(&self.project), Arc::new)
    }

    pub fn file_name(&self) -> String {
        file_name(&self.path)
    }

    pub fn is_elsewhere(&self) -> bool {
        self.elsewhere
    }
}

/// What an Encode node says about how its film is packed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Packing {
    pub kind: FilmKind,
    pub alpha: bool,
    pub color: FilmColor,
    pub sound: bool,
    pub squeeze: Squeeze,
    pub deep: bool,
}

/// `None` = there is nothing to make a film of.
pub fn packing(project: &Project, film: &FilmId) -> Option<(FilmFacts, Packing)> {
    let (facts, flat) = (project.film_facts(film)?, Flat::of_film(project, film)?);
    let spot = &facts.encode;
    let number = |key| flat.setting(spot, key).as_ref().and_then(Value::number).unwrap_or_default();
    let kind = FilmKind::from_code(&facts.kind).unwrap_or(FilmKind::Prores422Hq);
    let squeeze = if &*flat.code(spot, "bitrate_mode") == "fixed" {
        Squeeze::Bits((number("bitrate") * 1e6).max(1.0) as u64)
    } else {
        Squeeze::Quality(number("film_quality").clamp(0.0, 100.0) as u8)
    };
    let packing = Packing {
        kind,
        alpha: kind.can_have_alpha() && flat.is_on(spot, "film_alpha"),
        // What is not one of these is left to the app, and that is never HDR.
        color: FilmColor::from_profile(&flat.code(spot, "color_profile")).unwrap_or_default(),
        sound: flat.is_on(spot, "film_sound"),
        squeeze,
        deep: &*flat.code(spot, "film_depth") != "8",
    };
    Some((facts, packing))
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

    /// The last time this film of the open project was asked for.
    pub fn of(&self, film: &FilmId) -> Option<&Film> {
        self.all.iter().find(|f| f.id == *film && !f.elsewhere)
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

    pub(super) fn ask(&mut self, film: Film) {
        self.all.retain(|f| f.elsewhere || f.id != film.id);
        self.all.push(film);
    }

    /// Those that were left when the app stopped the last time. They belong to no open project.
    pub fn go_on_with(&mut self, films: Vec<Film>) {
        self.all.splice(0..0, films.into_iter().map(|f| Film { elsewhere: true, ..f }));
    }

    /// One that waits is gone at once; the one being made stops as soon as it can.
    pub(super) fn stop(&mut self, is_meant: impl Fn(&Film) -> bool) {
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
