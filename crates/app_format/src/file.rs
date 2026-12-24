use crate::upgrade::{FORMAT, upgrade};
use crate::{EXTENSION, FileError};
use app_project::{Project, Store};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
struct Written<'a> {
    format: u64,
    /// In an autosave and in the work from last time: the project file it belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    work_on: Option<&'a Path>,
    /// The app that wrote it, to find out what went wrong with a file.
    app_version: &'static str,
    project: &'a Project,
}

#[derive(Deserialize)]
struct Head {
    format: u64,
    #[serde(default)]
    work_on: Option<PathBuf>,
    #[serde(default)]
    app_version: String,
    project: serde_json::Value,
}

/// A project read from a file.
#[derive(Debug)]
pub struct Opened {
    pub store: Store,
    /// The format the file had. Lower than `FORMAT` = it was upgraded on the way in.
    pub format: u64,
    pub app_version: String,
    /// Only in an autosave and in the work from last time: the project file it belongs to, if it has one.
    pub work_on: Option<PathBuf>,
}

pub fn write(project: &Project) -> Result<String, FileError> {
    write_work(project, None)
}

pub(crate) fn write_work(project: &Project, work_on: Option<&Path>) -> Result<String, FileError> {
    let file = Written { format: FORMAT, work_on, app_version: env!("CARGO_PKG_VERSION"), project };
    serde_json::to_string_pretty(&file).map_err(|e| FileError::Unreadable(e.to_string()))
}

pub fn read(text: &str) -> Result<Opened, FileError> {
    let bad = |e: serde_json::Error| FileError::Unreadable(e.to_string());
    // Something this version has never heard of: a newer app wrote it. Opening it and saving would lose that.
    let newer = |e: serde_json::Error| {
        let unknown = e.to_string().starts_with("unknown ");
        if unknown { FileError::TooNew { what: e.to_string() } } else { bad(e) }
    };
    let Head { format, app_version, work_on, mut project } = serde_json::from_str(text).map_err(bad)?;
    upgrade(&mut project, format)?;
    let project: Project = serde_json::from_value(project).map_err(newer)?;
    let store = Store::open(project).map_err(FileError::Broken)?;
    Ok(Opened { store, format, app_version, work_on })
}

pub fn open(path: &Path) -> Result<Opened, FileError> {
    read(&fs::read_to_string(path)?)
}

/// Saves so that the file is always whole: written beside it, read back, and only then put in its place.
/// A file in an older format is kept as `name.format-1.create` first.
pub fn save(project: &Project, path: &Path) -> Result<(), FileError> {
    save_work(project, None, path)
}

/// The same, and it remembers which project file the work belongs to.
pub fn save_work(project: &Project, work_on: Option<&Path>, path: &Path) -> Result<(), FileError> {
    let text = write_work(project, work_on)?;
    read(&text)?; // never replace a good file with one that can not be opened
    keep_old_format(path)?;
    write_whole(path, &text)
}

/// All or nothing, also when the power goes or the disk is full. For every file of the app that is written over.
pub fn write_whole(path: &Path, what: impl AsRef<[u8]>) -> Result<(), FileError> {
    let beside = with_ending(path, "saving");
    let written = File::create(&beside).and_then(|mut file| {
        file.write_all(what.as_ref())?;
        file.sync_all()
    });
    if let Err(why) = written.and_then(|()| fs::rename(&beside, path)) {
        // Half a file helps nobody and takes room on a disk that may be full.
        let _ = fs::remove_file(&beside);
        return Err(why.into());
    }
    Ok(())
}

fn keep_old_format(path: &Path) -> Result<(), FileError> {
    let Ok(text) = fs::read_to_string(path) else { return Ok(()) };
    let old = serde_json::from_str::<Head>(&text).map(|h| h.format);
    if let Ok(format) = old
        && format < FORMAT
    {
        let copy = with_ending(path, &format!("format-{format}.{EXTENSION}"));
        if !copy.exists() {
            fs::copy(path, copy)?;
        }
    }
    Ok(())
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    path.with_extension(ending)
}
