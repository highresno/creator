use sha2::{Digest, Sha256};
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Which file it is, and which version of it. The folder does not count, so a film he has moved is still the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileMark {
    name: String,
    bytes: u64,
    changed: u128,
}

impl FileMark {
    /// Asks the disk, so not on the thread of the window.
    pub fn of(path: &Path) -> io::Result<Self> {
        let about = std::fs::metadata(path)?;
        let changed = about.modified()?.duration_since(UNIX_EPOCH).map_or(0, |t| t.as_nanos());
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Ok(Self { name, bytes: about.len(), changed })
    }

    /// A film that is a row of pictures: another one when any of them is. Some may be missing, but not all.
    pub fn of_all(paths: &[impl AsRef<Path>]) -> io::Result<Self> {
        let mut all: Option<Self> = None;
        let mut why = io::Error::from(io::ErrorKind::NotFound);
        for path in paths {
            match (Self::of(path.as_ref()), &mut all) {
                (Ok(one), Some(all)) => {
                    all.bytes = all.bytes.wrapping_add(one.bytes);
                    all.changed = all.changed.wrapping_add(one.changed);
                }
                (Ok(one), none) => *none = Some(one),
                (Err(e), _) => why = e,
            }
        }
        all.ok_or(why)
    }
}

/// Makes the name of a shelf. The order counts, and nothing can be mistaken for something else.
pub struct KeyMaker(Sha256);

impl KeyMaker {
    /// `maker` is who makes the frames. Raise `version` when it makes them another way.
    pub fn new(maker: &str, version: u32) -> Self {
        Self(Sha256::new()).text(maker).whole(i64::from(version))
    }

    #[must_use]
    pub fn text(self, text: &str) -> Self {
        self.whole(text.len() as i64).put(text.as_bytes())
    }

    #[must_use]
    pub fn whole(self, number: i64) -> Self {
        self.put(&number.to_le_bytes())
    }

    /// The very same number, not one that is nearly it.
    #[must_use]
    pub fn number(self, number: f64) -> Self {
        // Both zeros are the same.
        self.put(&(number + 0.0).to_bits().to_le_bytes())
    }

    #[must_use]
    pub fn file(self, mark: &FileMark) -> Self {
        self.text(&mark.name).whole(mark.bytes as i64).put(&mark.changed.to_le_bytes())
    }

    /// Can be the name of a folder.
    pub fn done(self) -> String {
        self.0.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
    }

    fn put(mut self, bytes: &[u8]) -> Self {
        self.0.update(bytes);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_counts_and_so_does_the_order() {
        let key = |a: &str, b: &str, n: f64| KeyMaker::new("test", 1).text(a).text(b).number(n).done();
        let first = key("ab", "c", 0.0);
        assert_eq!(first, key("ab", "c", -0.0));
        assert_eq!(first.len(), 32);
        for other in [key("a", "bc", 0.0), key("c", "ab", 0.0), key("ab", "c", 1e-9)] {
            assert_ne!(first, other);
        }
        assert_ne!(KeyMaker::new("test", 1).done(), KeyMaker::new("test", 2).done());
    }

    #[test]
    fn a_file_that_was_changed_is_another_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("film");
        std::fs::write(&path, "one").unwrap();
        let first = FileMark::of(&path).unwrap();
        assert_eq!(first, FileMark::of(&path).unwrap());
        std::fs::write(&path, "three").unwrap();
        assert_ne!(first, FileMark::of(&path).unwrap());
        let (other, none) = (folder.path().join("other"), folder.path().join("none"));
        assert!(FileMark::of(&none).is_err());
        assert!(FileMark::of_all(&[&none]).is_err());
        std::fs::write(&other, "two").unwrap();
        let row = FileMark::of_all(&[&path, &none, &other]).unwrap();
        std::fs::write(&other, "four").unwrap();
        assert_ne!(row, FileMark::of_all(&[&path, &none, &other]).unwrap());
        assert_eq!(FileMark::of(&path).unwrap(), FileMark::of_all(&[&path]).unwrap());
    }
}
