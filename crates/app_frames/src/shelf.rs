use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Its time says when the shelf was last used.
const USED: &str = "used";
/// What is being written has this at the end, and is not seen.
const PART: &str = "part";

/// A folder of shelves. It holds nothing else, and several programs may use it at once.
#[derive(Debug, Clone)]
pub struct FrameStore {
    folder: PathBuf,
    most_bytes: Option<u64>,
}

impl FrameStore {
    /// `most_bytes`: `None` = nothing here ever goes by itself.
    pub fn new(folder: impl Into<PathBuf>, most_bytes: Option<u64>) -> Self {
        Self { folder: folder.into(), most_bytes }
    }

    /// `key` is from a [`KeyMaker`](crate::KeyMaker).
    pub fn shelf(&self, key: &str) -> Shelf {
        Shelf { folder: self.folder.join(key) }
    }

    /// Lets the oldest go until the rest fits. Those in `kept` stay. Asks the disk about everything, so do it rarely.
    /// Says if there is room for more: those that stay may be too many.
    pub fn tidy(&self, kept: &HashSet<String>) -> io::Result<bool> {
        let Some(most) = self.most_bytes else { return Ok(true) };
        let mut shelves = Vec::new();
        let mut all = 0;
        for entry in in_folder(&self.folder)? {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let bytes: u64 = in_folder(&path)?.iter().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
            let used = fs::metadata(path.join(USED)).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            all += bytes;
            shelves.push((used, bytes, path));
        }
        shelves.sort();
        for (_, bytes, path) in shelves {
            if all <= most {
                break;
            }
            if path.file_name().is_some_and(|name| kept.contains(&*name.to_string_lossy())) {
                continue;
            }
            // Something in it may be open. Then it goes the next time.
            match fs::remove_dir_all(&path) {
                Ok(()) => all -= bytes,
                Err(why) => log::info!("{} stays: {why}", path.display()),
            }
        }
        Ok(all <= most)
    }

    /// Takes away what somebody was writing when the program ended. Only when nobody writes here now.
    pub fn clear_parts(&self) -> io::Result<()> {
        for shelf in in_folder(&self.folder)?.iter().filter(|e| e.path().is_dir()) {
            for file in in_folder(&shelf.path())? {
                if file.path().extension().is_some_and(|e| e == PART) {
                    fs::remove_file(file.path())?;
                }
            }
        }
        Ok(())
    }
}

/// Everything that was made in one way. A frame is counted in the file's own rate, and `kind` tells several things about
/// the same frame apart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shelf {
    folder: PathBuf,
}

impl Shelf {
    fn path(&self, frame: i64, kind: &str) -> PathBuf {
        self.folder.join(format!("{frame}.{kind}"))
    }

    /// Where a film of many frames, the first of them this one, is written by somebody else. It is there whole or not at
    /// all too: write it beside its place, under a name that ends with `.part`.
    pub fn place(&self, frame: i64, kind: &str) -> io::Result<PathBuf> {
        if !self.folder.is_dir() {
            fs::create_dir_all(&self.folder)?;
            self.used();
        }
        Ok(self.path(frame, kind))
    }

    pub fn has(&self, frame: i64, kind: &str) -> bool {
        self.path(frame, kind).is_file()
    }

    /// `None` = it is not there.
    pub fn read(&self, frame: i64, kind: &str) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path(frame, kind)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// It is there whole or not at all, also when the power goes.
    pub fn write(&self, frame: i64, kind: &str, bytes: &[u8]) -> io::Result<()> {
        self.put(frame, kind, bytes, true)
    }

    /// A copy of something that is safe elsewhere. Quicker, but it may be broken if the power goes just after.
    pub fn write_copy(&self, frame: i64, kind: &str, bytes: &[u8]) -> io::Result<()> {
        self.put(frame, kind, bytes, false)
    }

    fn put(&self, frame: i64, kind: &str, bytes: &[u8], is_sure: bool) -> io::Result<()> {
        let (path, part) = (self.place(frame, kind)?, self.path(frame, &format!("{kind}.{PART}")));
        let mut file = fs::File::create(&part)?;
        file.write_all(bytes)?;
        if is_sure {
            file.sync_data()?;
        }
        drop(file);
        fs::rename(part, path)
    }

    /// The file itself, whether it is there or not. For whoever copies it as it is.
    pub fn file(&self, frame: i64, kind: &str) -> PathBuf {
        self.path(frame, kind)
    }

    pub fn remove(&self, frame: i64, kind: &str) {
        let _ = fs::remove_file(self.path(frame, kind));
    }

    /// The frames there are of this kind.
    pub fn frames(&self, kind: &str) -> io::Result<BTreeSet<i64>> {
        let number = |entry: &fs::DirEntry| {
            let name = entry.file_name();
            let (frame, of) = name.to_str()?.split_once('.')?;
            if of == kind { frame.parse().ok() } else { None }
        };
        Ok(in_folder(&self.folder)?.iter().filter_map(number).collect())
    }

    /// Someone uses it now, so it is not among the first to go.
    pub fn used(&self) {
        // Windows gives an empty file that is made empty again no new time, so there is something in it.
        if self.folder.is_dir()
            && let Err(why) = fs::write(self.folder.join(USED), USED)
        {
            log::info!("{}: {why}", self.folder.display());
        }
    }
}

/// Nothing when the folder is not there yet.
fn in_folder(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::read_dir(folder) {
        Ok(entries) => entries.collect(),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(why) => Err(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn what_is_put_on_a_shelf_can_be_found_again() {
        let folder = tempfile::tempdir().unwrap();
        let store = FrameStore::new(folder.path().join("frames"), Some(1000));
        let shelf = store.shelf("a");
        assert_eq!((shelf.read(3, "edge").unwrap(), shelf.has(3, "edge")), (None, false));
        assert!(shelf.frames("edge").unwrap().is_empty());
        shelf.write(3, "edge", b"three").unwrap();
        shelf.write(-1, "edge", b"before").unwrap();
        shelf.write(3, "found", b"other").unwrap();
        fs::write(folder.path().join("frames/a/9.edge.part"), "half").unwrap();
        assert_eq!(shelf.read(3, "edge").unwrap().as_deref(), Some(&b"three"[..]));
        assert_eq!(Vec::from_iter(shelf.frames("edge").unwrap()), [-1, 3]);
        shelf.remove(3, "edge");
        assert!(!shelf.has(3, "edge") && shelf.has(3, "found"));
        assert!(!store.shelf("b").has(3, "found"));
    }

    #[test]
    fn the_one_that_was_used_longest_ago_goes_first() {
        let folder = tempfile::tempdir().unwrap();
        let store = FrameStore::new(folder.path(), Some(250));
        for (n, name) in ["first", "second", "third", "fourth"].into_iter().enumerate() {
            let shelf = store.shelf(name);
            shelf.write(0, "edge", &[0; 100]).unwrap();
            shelf.used();
            let time = SystemTime::now() - Duration::from_secs(100 - n as u64);
            fs::File::options()
                .write(true)
                .open(folder.path().join(name).join(USED))
                .unwrap()
                .set_modified(time)
                .unwrap();
        }
        store.shelf("second").used();
        assert!(store.tidy(&HashSet::from(["first".to_owned()])).unwrap());
        let all = ["first", "second"].map(str::to_owned);
        let small = FrameStore::new(folder.path(), Some(150));
        assert!(!small.tidy(&HashSet::from(all)).unwrap(), "both are used, and there is no room for more");
        let part = folder.path().join("first/8.edge.part");
        fs::write(&part, "half").unwrap();
        store.clear_parts().unwrap();
        assert!(!part.exists());
        let left = |name| store.shelf(name).has(0, "edge");
        assert_eq!([left("first"), left("second"), left("third"), left("fourth")], [true, true, false, false]);
        FrameStore::new(folder.path(), None).tidy(&HashSet::new()).unwrap();
        assert!(left("first"));
    }
}
