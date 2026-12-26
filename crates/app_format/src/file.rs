use crate::boxed::{self, Piece};
use crate::upgrade::{FORMAT, upgrade};
use crate::{EXTENSION, FileError};
use app_project::{Project, Store};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// What an autosave and the work from last time know about themselves. Nothing of it stands in a project file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    /// The project file it belongs to, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_on: Option<PathBuf>,
    /// A sign of what was in that file when it was last read or written here. Another one now = someone else changed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_sign: Option<String>,
    /// Of what is being written there at this moment. Found there after a crash, it is his own work.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coming_sign: Option<String>,
    /// There is work here that the project file does not have.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_in_file: bool,
    /// Goes up each time something is written, so what is newest does not hang on a clock. 0 = from an older app.
    pub number: u64,
}

#[derive(Serialize)]
struct Written<'a> {
    format: u64,
    #[serde(flatten)]
    about: Option<&'a About>,
    /// The app that wrote it, to find out what went wrong with a file.
    app_version: &'static str,
    project: &'a Project,
}

#[derive(Deserialize)]
struct Head {
    format: u64,
    #[serde(flatten)]
    about: About,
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
    pub about: About,
}

pub fn write(project: &Project) -> Result<String, FileError> {
    write_whole_of(project, None)
}

pub(crate) fn write_work(project: &Project, about: &About) -> Result<String, FileError> {
    write_whole_of(project, Some(about))
}

fn write_whole_of(project: &Project, about: Option<&About>) -> Result<String, FileError> {
    let file = Written { format: FORMAT, about, app_version: env!("CARGO_PKG_VERSION"), project };
    serde_json::to_string_pretty(&file).map_err(|e| FileError::Unreadable(e.to_string()))
}

pub fn read(text: &str) -> Result<Opened, FileError> {
    let bad = |e: serde_json::Error| FileError::Unreadable(e.to_string());
    // Something this version has never heard of: a newer app wrote it. Opening it and saving would lose that.
    let newer = |e: serde_json::Error| {
        let unknown = e.to_string().starts_with("unknown ");
        if unknown { FileError::TooNew { what: e.to_string() } } else { bad(e) }
    };
    let Head { format, app_version, about, mut project } = serde_json::from_str(text).map_err(bad)?;
    upgrade(&mut project, format)?;
    let project: Project = serde_json::from_value(project).map_err(newer)?;
    let store = Store::open(project).map_err(FileError::Broken)?;
    Ok(Opened { store, format, app_version, about })
}

pub fn open(path: &Path) -> Result<Opened, FileError> {
    read(&text_of(path)?)
}

fn text_of(path: &Path) -> Result<String, FileError> {
    String::from_utf8(boxed::bytes_of(path)?).map_err(|e| FileError::Unreadable(e.to_string()))
}

/// Saves so that the file is always whole: written beside it, read back, and only then put in its place.
/// A file in an older format is kept as `name.format-1.create` first.
pub fn save(project: &Project, path: &Path) -> Result<(), FileError> {
    put(&write(project)?, path)
}

/// The same with what goes along with it. `before` = a file that has some of it already: it is taken from
/// there.
pub fn save_with(project: &Project, pieces: &[Piece], before: Option<&Path>, path: &Path) -> Result<(), FileError> {
    let text = write(project)?;
    if pieces.is_empty() {
        return put(&text, path);
    }
    read(&text)?;
    keep_old_format(path)?;
    write_whole_by(path, |file| boxed::write(file, &text, pieces, before), |beside| boxed::check(beside, &text))
}

/// The same for the work itself, with what is known about it.
pub fn save_work(project: &Project, about: &About, path: &Path) -> Result<(), FileError> {
    put(&write_work(project, about)?, path)
}

fn put(text: &str, path: &Path) -> Result<(), FileError> {
    read(text)?; // never replace a good file with one that can not be opened
    keep_old_format(path)?;
    write_whole(path, text)
}

/// All or nothing, also when the power goes or the disk is full. For every file of the app that is written over.
pub fn write_whole(path: &Path, what: impl AsRef<[u8]>) -> Result<(), FileError> {
    write_whole_by(path, |file| file.write_all(what.as_ref()), |_| Ok(()))
}

/// `is_good` looks at it before it takes the place of the old one.
fn write_whole_by(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    is_good: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), FileError> {
    let beside = with_ending(path, "saving");
    let written = File::create(&beside).and_then(|mut file| {
        write(&mut file)?;
        file.sync_all()
    });
    if let Err(why) = written.and_then(|()| is_good(&beside)).and_then(|()| fs::rename(&beside, path)) {
        // Half a file helps nobody and takes room on a disk that may be full.
        let _ = fs::remove_file(&beside);
        return Err(why.into());
    }
    Ok(())
}

fn keep_old_format(path: &Path) -> Result<(), FileError> {
    let Ok(text) = text_of(path) else { return Ok(()) };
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
