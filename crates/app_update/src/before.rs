//! His work as it was before each new version. A project the new one has saved may be more than the old one can read, so
//! the two always go back together.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FOLDER: &str = "before";
/// What is to be copied, written by the app and read by the one that puts the new version in place.
const LIST: &str = "his_work.json";
const KEPT: usize = 10;

/// One file, and what its copy is called.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Copied {
    from: PathBuf,
    name: String,
}

/// The app says what is his before it closes. `folder` = the one for updates.
pub(crate) fn tell(folder: &Path, files: &[PathBuf]) {
    let text = serde_json::to_string(files).unwrap_or_default();
    if let Err(why) = app_format::write_whole(&folder.join(LIST), &text) {
        log::error!("what should be copied before the update could not be written down: {why}");
    }
}

/// When the app has closed, and all is written. Gives where the copies are.
pub(crate) fn copy(folder: &Path) -> io::Result<PathBuf> {
    let list = folder.join(LIST);
    let files: Vec<PathBuf> = match fs::read_to_string(&list) {
        Ok(text) => serde_json::from_str(&text)?,
        Err(why) if why.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(why) => return Err(why),
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let to = folder.join(FOLDER).join(now.to_string());
    fs::create_dir_all(&to)?;
    let mut copied = Vec::new();
    for (n, from) in files.into_iter().enumerate().filter(|(_, f)| f.is_file()) {
        let name = format!("{n}-{}", from.file_name().unwrap_or_default().to_string_lossy());
        fs::copy(&from, to.join(&name))?;
        copied.push(Copied { from, name });
    }
    fs::write(to.join(LIST), serde_json::to_string_pretty(&copied)?)?;
    let _ = fs::remove_file(list);
    thin_out(&folder.join(FOLDER));
    Ok(to)
}

/// The old version is back: so is his work as that one left it. What the new one wrote is laid beside the copies.
pub(crate) fn put_back(copies: &Path) -> io::Result<()> {
    let copied: Vec<Copied> = serde_json::from_str(&fs::read_to_string(copies.join(LIST))?)?;
    let after = copies.join("after");
    for Copied { from, name } in copied {
        let old = fs::read(copies.join(&name))?;
        let new = fs::read(&from).ok();
        if new.as_ref() == Some(&old) {
            continue;
        }
        if let Some(new) = new {
            fs::create_dir_all(&after)?;
            fs::write(after.join(&name), new)?;
        }
        // Beside it and then moved: his file is never half written.
        let half = from.with_extension("before");
        fs::write(&half, old)?;
        fs::rename(&half, &from)?;
    }
    Ok(())
}

fn thin_out(folder: &Path) {
    let all = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = all.filter(|p| p.is_dir()).collect();
    all.sort();
    let old = all.len().saturating_sub(KEPT);
    for folder in &all[..old] {
        let _ = fs::remove_dir_all(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_work_comes_back_as_it_was_and_nothing_is_lost() {
        let folder = tempfile::tempdir().unwrap();
        let [film, view, gone] = ["film.create", "view.json", "gone"].map(|n| folder.path().join(n));
        fs::write(&film, "one").unwrap();
        fs::write(&view, "same").unwrap();
        tell(folder.path(), &[film.clone(), view.clone(), gone.clone()]);
        let copies = copy(folder.path()).unwrap();
        fs::write(&film, "from the new version").unwrap();
        put_back(&copies).unwrap();
        assert_eq!(fs::read_to_string(&film).unwrap(), "one");
        assert_eq!(fs::read_to_string(copies.join("after/0-film.create")).unwrap(), "from the new version");
        assert!(!copies.join("after/1-view.json").exists() && !gone.exists());
    }

    #[test]
    fn only_the_last_ones_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        for n in 1..=KEPT {
            fs::create_dir_all(folder.path().join(FOLDER).join(format!("{n:013}"))).unwrap();
        }
        let newest = copy(folder.path()).unwrap();
        assert_eq!(fs::read_dir(folder.path().join(FOLDER)).unwrap().count(), KEPT);
        assert!(newest.exists() && !folder.path().join(FOLDER).join(format!("{:013}", 1)).exists());
    }
}
