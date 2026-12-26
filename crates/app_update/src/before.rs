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
#[derive(Debug, Serialize, Deserialize)]
struct Copied {
    from: PathBuf,
    name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Copies {
    files: Vec<Copied>,
    /// What the new version puts here goes away again with it.
    folders: Vec<PathBuf>,
}

/// The app says what is his before it closes: files, and folders with files in them. `folder` = the one for updates.
pub(crate) fn tell(folder: &Path, his_work: &[PathBuf]) {
    let text = serde_json::to_string(his_work).unwrap_or_default();
    if let Err(why) = app_format::write_whole(&folder.join(LIST), &text) {
        log::error!("what should be copied before the update could not be written down: {why}");
    }
}

/// When the app has closed, and all is written. Gives where the copies are.
pub(crate) fn copy(folder: &Path) -> io::Result<PathBuf> {
    let list = folder.join(LIST);
    let his_work: Vec<PathBuf> = match fs::read_to_string(&list) {
        Ok(text) => serde_json::from_str(&text)?,
        Err(why) if why.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(why) => return Err(why),
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let to = folder.join(FOLDER).join(now.to_string());
    fs::create_dir_all(&to)?;
    let (folders, files): (Vec<_>, Vec<_>) = his_work.into_iter().filter(|p| p.exists()).partition(|p| p.is_dir());
    let mut copies = Copies { files: Vec::new(), folders };
    let inside: Vec<PathBuf> = copies.folders.iter().flat_map(|f| files_in(f)).collect();
    for (n, from) in files.into_iter().chain(inside).enumerate() {
        let name = format!("{n}-{}", from.file_name().unwrap_or_default().to_string_lossy());
        // Of a project only the text, without what goes along with it: also the version before knows how to read that.
        if from.extension().is_some_and(|e| e == app_format::EXTENSION) {
            fs::write(to.join(&name), app_format::bytes_of(&from)?)?;
        } else {
            fs::copy(&from, to.join(&name))?;
        }
        copies.files.push(Copied { from, name });
    }
    fs::write(to.join(LIST), serde_json::to_string_pretty(&copies)?)?;
    let _ = fs::remove_file(list);
    thin_out(&folder.join(FOLDER));
    Ok(to)
}

/// The old version is back: so is his work as that one left it. What the new one wrote is laid beside the copies. One file
/// that can not be put back does not hold up the others.
pub(crate) fn put_back(from: &Path) -> io::Result<()> {
    let copies: Copies = serde_json::from_str(&fs::read_to_string(from.join(LIST))?)?;
    let after = from.join("after");
    fs::create_dir_all(&after)?;
    let mut failed = Ok(());
    for file in copies.folders.iter().flat_map(|f| files_in(f)) {
        if !copies.files.iter().any(|c| c.from == file) {
            let name = file.file_name().unwrap_or_default();
            failed = failed.and(fs::copy(&file, after.join(name)).and_then(|_| fs::remove_file(&file)));
        }
    }
    for Copied { from: file, name } in &copies.files {
        failed = failed.and(put_file_back(&from.join(name), file, &after.join(name)));
    }
    failed
}

fn put_file_back(copy: &Path, file: &Path, after: &Path) -> io::Result<()> {
    let (old, new) = (fs::read(copy)?, fs::read(file).ok());
    if new.as_ref() == Some(&old) {
        return Ok(());
    }
    if let Some(new) = new {
        fs::write(after, new)?;
    }
    app_format::write_whole(file, old).map_err(io::Error::other)
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()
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
        let library = folder.path().join("library");
        fs::create_dir_all(&library).unwrap();
        fs::write(library.join("a"), "his").unwrap();
        tell(folder.path(), &[film.clone(), view.clone(), gone.clone(), library.clone()]);
        let copies = copy(folder.path()).unwrap();
        fs::write(&film, "from the new version").unwrap();
        fs::write(library.join("a"), "changed").unwrap();
        fs::write(library.join("b"), "added").unwrap();
        put_back(&copies).unwrap();
        assert_eq!(fs::read_to_string(library.join("a")).unwrap(), "his");
        assert!(!library.join("b").exists() && copies.join("after/b").exists());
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
