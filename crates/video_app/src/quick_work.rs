//! What he made in quick builds, while Experimental was not built on his PC yet. It comes to Experimental as projects of
//! their own in the folder `projects`, beside what he has there.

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
type Came = BTreeMap<String, (PathBuf, u32)>;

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
        let to = place_for(&projects.join(format!("{short}.{EXTENSION}")), came.get(short), project);
        if let Some(to) = to.filter(|_| !is_known) {
            fs::create_dir_all(&projects)?;
            app_format::save(project, &to).map_err(io::Error::other)?;
            let sign = sign_of(&to)?;
            came.insert(short.to_owned(), (to, sign));
        }
    }
    // The projects he has left there.
    let own: Vec<u32> = files(&projects).iter().filter_map(|f| sign_of(f).ok()).collect();
    for file in files(&from.join("projects")) {
        let (name, sign) = (file.file_name().unwrap_or_default(), sign_of(&file)?);
        let key = format!("{short}/{}", name.to_string_lossy());
        if own.contains(&sign) || came.get(&key).is_some_and(|(_, known)| *known == sign) {
            continue;
        }
        fs::create_dir_all(&projects)?;
        let to = free(&projects.join(name));
        fs::copy(&file, &to)?;
        came.insert(key, (to, sign));
    }
    Ok(())
}

/// `None` = it is there as it is. The file it became last time, unless he has gone on with that one here.
fn place_for(file: &Path, last: Option<&(PathBuf, u32)>, project: &Project) -> Option<PathBuf> {
    let Some((file, sign)) = last else { return Some(free(file)) };
    let is_as_it_came = sign_of(file).is_ok_and(|now| now == *sign);
    if !is_as_it_came {
        return Some(free(file));
    }
    let is_the_same = app_format::open(file).is_ok_and(|o| o.store.project().same_content(project));
    (!is_the_same).then(|| file.clone())
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path()));
    all.filter(|f| f.extension().is_some_and(|e| e == EXTENSION)).collect()
}

fn sign_of(file: &Path) -> io::Result<u32> {
    fs::read(file).map(|bytes| crc32fast::hash(&bytes))
}
