//! Films. One is never written over another, and he can stop it in the app as if he had begun it himself.

use crate::Refusal;
use crate::refs::{Names, written};
use crate::values::rounded;
use app_commands::{App, ExportChoice, ExportProgress, FilmKind};
use app_project::graph::FilmId;
use app_project::{CompId, Thing};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Args {
    #[serde(rename = "do")]
    what: String,
    comp: Option<String>,
    /// Output folder nodes, instead of a comp.
    outputs: Option<Vec<String>>,
    format: Option<String>,
    transparent: Option<bool>,
    /// In percent of the comp.
    size: Option<u32>,
    name: Option<String>,
    folder: Option<PathBuf>,
}

/// `comp` = the one the AI is in.
pub fn export(app: &mut App, args: &Json, comp: Option<CompId>) -> Result<Json, Refusal> {
    let asked = Args::deserialize(args).map_err(|why| why.to_string())?;
    match asked.what.as_str() {
        "start" => start(app, &asked, comp),
        "state" => Ok(state(app)),
        "stop" => {
            app.stop_films();
            Ok(state(app))
        }
        other => Err(format!("do is start, state or stop, not {other}")),
    }
}

fn start(app: &mut App, asked: &Args, comp: Option<CompId>) -> Result<Json, Refusal> {
    let names = Names::default();
    if let Some(outputs) = &asked.outputs {
        let all = every_film(app);
        let mut films: Vec<FilmId> = Vec::new();
        for output in outputs {
            let node = names.thing(app.store.project(), output)?;
            let own = all.iter().filter(|f| node == Thing::Item(f.output.node) && is_ready(app, f));
            let before = films.len();
            films.extend(own.cloned());
            if films.len() == before {
                return Err(format!(
                    "{output} is not an Output folder that a comp or a file comes to through an Encode, or its films \
                     are being made already"
                ));
            }
        }
        app.start_new_films(&films);
        return Ok(state(app));
    }
    let comp = match asked.comp.as_ref().map(|c| names.thing(app.store.project(), c)).transpose()? {
        Some(Thing::Comp(id)) => id,
        Some(other) => return Err(format!("{} is not a comp", written(other))),
        None => comp.ok_or("say which comp")?,
    };
    if app.export.is_working() {
        return Err("a film of a comp is being made already. Wait for it: ask with do state".to_owned());
    }
    let mut choice = app.export.choice.clone();
    if let Some(format) = &asked.format {
        let known = || FilmKind::ALL.map(FilmKind::code).join(", ");
        choice.set_kind(FilmKind::from_code(format).ok_or_else(|| format!("format is one of {}", known()))?);
    }
    choice.alpha = asked.transparent.unwrap_or(choice.alpha);
    // His own choice of size is for his next film, so one that is not asked for a size is whole.
    let size = asked.size.unwrap_or(100);
    let divide = ExportChoice::DIVIDES.into_iter().find(|d| 100 / d == size);
    choice.set_divide(divide.ok_or("size is 100, 50 or 25")?);
    if let Some(folder) = &asked.folder {
        if !folder.is_dir() {
            return Err(format!("there is no folder {}", folder.display()));
        }
        choice.folder = Some(folder.clone());
    }
    if choice.folder.is_none() {
        return Err("he has not chosen a folder for his films yet. Ask him, and say it in folder".to_owned());
    }
    app.start_film_of(comp, asked.name.as_deref(), choice);
    Ok(state(app))
}

/// Those of all setups, each comp and file on its way to each Output folder.
fn every_film(app: &App) -> Vec<FilmId> {
    let project = app.store.project();
    project.graphs().filter(|g| g.makes_files && !g.is_group()).flat_map(|g| project.films(g.id)).collect()
}

fn is_ready(app: &App, film: &FilmId) -> bool {
    app.store.project().film_facts(film).is_some_and(|f| f.range.start < f.range.end)
        && !app.films.of(film).is_some_and(|f| f.progress.is_working())
}

fn state(app: &App) -> Json {
    let of_comp = app.export.comp.filter(|_| app.export.progress != ExportProgress::None).map(|comp| {
        let mut film = progress(&app.export.progress);
        film["comp"] = json!(written(Thing::Comp(comp)));
        film["file"] = json!(app.export.path);
        film
    });
    let of_outputs = app.films.all().iter().map(|f| {
        let mut film = progress(&f.progress);
        film["output"] = json!(written(Thing::Item(f.id.output.node)));
        film["file"] = json!(f.path);
        film
    });
    let films: Vec<Json> = of_comp.into_iter().chain(of_outputs).collect();
    let outputs: BTreeSet<_> = every_film(app).iter().map(|f| written(Thing::Item(f.output.node))).collect();
    let formats = FilmKind::ALL.map(FilmKind::code);
    let choice: &ExportChoice = &app.export.choice;
    json!({ "films": films, "outputs": outputs, "formats": formats, "his_folder": choice.folder })
}

fn progress(now: &ExportProgress) -> Json {
    match now {
        ExportProgress::None => json!({ "state": "not begun" }),
        ExportProgress::Waiting => json!({ "state": "waiting" }),
        ExportProgress::Working { done, all, left } => {
            json!({ "state": "working", "frames_done": done, "frames": all, "seconds_left": left.map(rounded) })
        }
        ExportProgress::Checking { done, all } => json!({ "state": "checking", "frames_checked": done, "frames": all }),
        ExportProgress::Stopping => json!({ "state": "stopping" }),
        ExportProgress::Done(path) => json!({ "state": "done", "file": path }),
        ExportProgress::Failed(why, about) => {
            json!({ "state": "failed", "why": app_labels::text(why), "about": about })
        }
    }
}
