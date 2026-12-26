//! What he made in quick builds, while Experimental was not built on his PC yet. It comes to Experimental as projects of
//! their own in the folder `projects`, beside what he has there.

use crate::his_file::sign_of;
use crate::work_file::newest_work;
use app_commands::file_names::free;
use app_format::EXTENSION;
use app_project::Project;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What has come already: from where, the file it became, and a sign of what was in it then.
const CAME: &str = "quick_work.json";
type Came = BTreeMap<String, (PathBuf, String)>;

/// `folder` = the app's own. Every folder beside it whose name begins with `quick` is one of a quick build. Nothing there is
/// changed, and what has come before is only taken again when he has done more to it. `true` = something came.
pub fn bring_quick_work(folder: &Path, quick: &str) -> bool {
    let file = folder.join(CAME);
    let mut came: Came = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let before = came.clone();
    let beside = folder.parent().and_then(|p| fs::read_dir(p).ok()).into_iter().flatten().flatten();
    for other in beside {
        let name = other.file_name().to_string_lossy().into_owned();
        let Some(short) = name.strip_prefix(quick) else { continue };
        if let Err(why) = bring(folder, &other.path(), short, &mut came) {
            log::error!("the work in {name} did not come along: {why}");
        }
    }
    if came == before {
        return false;
    }
    let text = serde_json::to_string_pretty(&came).unwrap_or_default();
    if let Err(why) = app_format::write_whole(&file, &text) {
        log::error!("what came from the quick builds could not be written down: {why}");
    }
    true
}

fn bring(folder: &Path, from: &Path, short: &str, came: &mut Came) -> io::Result<()> {
    let projects = folder.join("projects");
    // What he has open there. The same as here = he has done nothing with it.
    if let Some(work) = newest_work(from) {
        let project = work.store.project();
        let is_known = [newest_work(folder).as_ref().map(|w| &w.store), Some(&app_project::Store::default())]
            .into_iter()
            .flatten()
            .any(|own| own.project().same_content(project));
        if !is_known {
            bring_open(&projects, short, project, came)?;
        }
    }
    // The projects he has left there.
    let own: Vec<String> = files(&projects).iter().filter_map(|f| sign_of(f)).collect();
    for file in files(&from.join("projects")) {
        let (name, Some(sign)) = (file.file_name().unwrap_or_default(), sign_of(&file)) else { continue };
        let key = format!("{short}/{}", name.to_string_lossy());
        if is_older(&file, from) || own.contains(&sign) || came.get(&key).is_some_and(|(_, known)| *known == sign) {
            continue;
        }
        fs::create_dir_all(&projects)?;
        let to = free(&projects.join(name));
        fs::copy(&file, &to)?;
        came.insert(key, (to, sign));
    }
    Ok(())
}

/// The project he has open there. It becomes the same file as last time, unless he has gone on with that one here.
fn bring_open(projects: &Path, short: &str, project: &Project, came: &mut Came) -> io::Result<()> {
    fs::create_dir_all(projects)?;
    // Written first: the sign of what is written tells whether he has done anything since it came.
    let half = projects.join("quick_work.saving");
    app_format::save(project, &half).map_err(io::Error::other)?;
    let sign = sign_of(&half).unwrap_or_default();
    let last = came.get(short);
    if last.is_some_and(|(_, known)| *known == sign) {
        return fs::remove_file(&half);
    }
    let as_it_came = last.filter(|(file, known)| sign_of(file).as_ref() == Some(known)).map(|(file, _)| file.clone());
    let to = as_it_came.unwrap_or_else(|| free(&projects.join(format!("{short}.{EXTENSION}"))));
    fs::rename(&half, &to)?;
    came.insert(short.to_owned(), (to, sign));
    Ok(())
}

/// It was there when the quick build began, as a copy of what Experimental had. Windows keeps the time of a file it copies.
fn is_older(file: &Path, quick: &Path) -> bool {
    let changed = fs::metadata(file).and_then(|m| m.modified()).ok();
    let begun = fs::metadata(quick).and_then(|m| m.created()).ok();
    changed.zip(begun).is_some_and(|(changed, begun)| changed < begun)
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
    all.filter(|f| f.extension().is_some_and(|e| e == EXTENSION)).collect()
}
