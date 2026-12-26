//! A project file that has more in it than the project: what took long to work out, so that it comes along to another
//! computer. It is then an ordinary zip file with the text in it, and nothing in it is packed: the text can still be read,
//! and be taken out by any program. A project with nothing to bring along is only the text, as before.
//!
//! What the pieces are is known to whoever makes them. All of them can be made again, so one that is missing or broken never
//! keeps a project from being opened or saved.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The name of the text. It never changes: his files have it.
const PROJECT: &str = "project.json";
/// How a zip file begins.
const SIGN: &[u8] = b"PK\x03\x04";

/// Something that goes along.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// With `/` between folders. It never changes either.
    pub name: String,
    pub from: Source,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Bytes(Vec<u8>),
    /// It may not be there.
    File(PathBuf),
}

type Archive = ZipArchive<BufReader<File>>;

/// `None` = it is only text, or something else.
fn open(path: &Path) -> io::Result<Option<Archive>> {
    let mut file = BufReader::new(File::open(path)?);
    let mut sign = Vec::new();
    file.by_ref().take(SIGN.len() as u64).read_to_end(&mut sign)?;
    if sign != SIGN {
        return Ok(None);
    }
    Ok(Some(ZipArchive::new(file)?))
}

/// More than the project lies in the file.
pub fn is_boxed(path: &Path) -> bool {
    open(path).is_ok_and(|archive| archive.is_some())
}

/// The text lies first in the box, so that it can be read also when the rest is gone. `None` = it is no box.
fn first_in(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut file = BufReader::new(File::open(path)?);
    let mut sign = Vec::new();
    file.by_ref().take(SIGN.len() as u64).read_to_end(&mut sign)?;
    if sign != SIGN {
        return Ok(None);
    }
    file.rewind()?;
    let first = zip::read::read_zipfile_from_stream(&mut file)?;
    let mut first = first.filter(|f| f.name().is_ok_and(|name| name == PROJECT)).ok_or(io::ErrorKind::InvalidData)?;
    let mut bytes = Vec::new();
    first.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// The text of the project, whether it lies in a box or not. What can not be read as one is given as it is.
pub fn bytes_of(path: &Path) -> io::Result<Vec<u8>> {
    let inside = first_in(path);
    match inside {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) => fs::read(path),
        Err(why) => {
            log::warn!("{}: {why}", path.display());
            fs::read(path)
        }
    }
}

/// Goes through what came along with a project. Nothing when there is nothing.
pub fn pieces_in(path: &Path, mut each: impl FnMut(&str, &mut dyn Read) -> io::Result<()>) -> io::Result<()> {
    let Some(mut archive) = open(path)? else { return Ok(()) };
    for n in 0..archive.len() {
        let mut piece = archive.by_index(n)?;
        let Ok(name) = piece.name().map(|name| name.into_owned()) else { continue };
        if name != PROJECT && piece.is_file() {
            each(&name, &mut piece)?;
        }
    }
    Ok(())
}

/// What everything that came along is called. Nothing when there is nothing.
pub fn names_in(path: &Path) -> HashSet<String> {
    let archive = open(path).ok().flatten();
    archive.iter().flat_map(|a| a.file_names()).filter_map(|name| Some(name.ok()?.into_owned())).collect()
}

/// The file has all of these that there are now.
pub fn has_all(path: &Path, pieces: &[Piece]) -> bool {
    let there = names_in(path);
    pieces.iter().all(|piece| {
        let is_missing = matches!(&piece.from, Source::File(file) if !file.is_file());
        there.contains(&piece.name) || is_missing
    })
}

pub(crate) fn write(file: &mut File, text: &str, pieces: &[Piece], before: Option<&Path>) -> io::Result<()> {
    let mut before = before.and_then(|path| open(path).ok().flatten());
    let mut to = ZipWriter::new(BufWriter::new(file));
    let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    to.start_file(PROJECT, plain)?;
    to.write_all(text.as_bytes())?;
    let mut done = BTreeSet::from([PROJECT]);
    for Piece { name, from } in pieces {
        if !done.insert(name) {
            continue;
        }
        let mut kept = || {
            let mut bytes = Vec::new();
            before.as_mut()?.by_name(name).ok()?.read_to_end(&mut bytes).ok().map(|_| bytes)
        };
        let bytes = match from {
            Source::Bytes(bytes) => Some(bytes.clone()),
            // What lies in a box has a sum, so there it is known to be whole. One that is nowhere is made again some time.
            Source::File(file) => kept().or_else(|| fs::read(file).ok()),
        };
        if let Some(bytes) = bytes {
            to.start_file(name.as_str(), plain)?;
            to.write_all(&bytes)?;
        }
    }
    to.finish()?.flush()
}

/// Never put a file in the place of a good one before it was read again.
pub(crate) fn check(path: &Path, text: &str) -> io::Result<()> {
    let there = open(path)?.is_some() && bytes_of(path)? == text.as_bytes();
    if there { Ok(()) } else { Err(io::Error::other("the project file was not what was written")) }
}
