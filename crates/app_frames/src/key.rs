use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Which file it is, and which version of it. The folder does not count, so a film he has moved is still the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileMark {
    name: String,
    bytes: u64,
    /// As words: not everything that reads a file knows numbers this long.
    #[serde(with = "as_words")]
    changed: u128,
}

mod as_words {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(number: &u128, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(number)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<u128, D::Error> {
        String::deserialize(from)?.parse().map_err(D::Error::custom)
    }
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

    /// It has the same name and is as long: it may be the same film, copied or taken to another computer.
    pub fn may_be(&self, other: &Self) -> bool {
        self.name == other.name && self.bytes == other.bytes
    }
}

/// So many places are looked at in a film, and so much at each.
const LOOKS: (u64, u64) = (64, 1 << 16);
/// The same for each picture of a row of them.
const LOOKS_IN_ROW: (u64, u64) = (5, 1 << 12);

/// A sign of what is in a film, whatever its date is. Only some places in it are read: a whole film takes too long.
pub fn look_of(paths: &[impl AsRef<Path>]) -> io::Result<String> {
    let mut maker = KeyMaker::new("look", 1).whole(paths.len() as i64);
    let (places, size) = if paths.len() > 1 { LOOKS_IN_ROW } else { LOOKS };
    for path in paths {
        let mut file = match File::open(path) {
            Ok(file) => file,
            // A row of pictures may have holes.
            Err(why) if why.kind() == io::ErrorKind::NotFound && paths.len() > 1 => {
                maker = maker.whole(-1);
                continue;
            }
            Err(why) => return Err(why),
        };
        let bytes = file.metadata()?.len();
        maker = maker.whole(bytes as i64);
        let last = bytes.saturating_sub(size);
        for place in 0..places {
            file.seek(SeekFrom::Start(last / (places - 1) * place))?;
            let mut read = Vec::with_capacity(size as usize);
            file.by_ref().take(size).read_to_end(&mut read)?;
            maker = maker.whole(read.len() as i64).put(&read);
        }
    }
    Ok(maker.done())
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

    #[test]
    fn a_copy_of_a_film_is_known_by_what_is_in_it() {
        let folder = tempfile::tempdir().unwrap();
        let [film, copy, other] = ["a/film", "b/film", "c/film"].map(|name| folder.path().join(name));
        let mut inside: Vec<u8> = (0..3_000_000_u32).map(|n| (n / 7) as u8).collect();
        for path in [&film, &copy, &other] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        std::fs::write(&film, &inside).unwrap();
        std::fs::write(&copy, &inside).unwrap();
        inside[10] ^= 1;
        std::fs::write(&other, &inside).unwrap();
        let late = std::time::SystemTime::now() + std::time::Duration::from_secs(9);
        File::options().write(true).open(&copy).unwrap().set_modified(late).unwrap();
        let mark = |path| FileMark::of(path).unwrap();
        assert!(mark(&film) != mark(&copy) && mark(&film).may_be(&mark(&copy)));
        assert_eq!(look_of(&[&film]).unwrap(), look_of(&[&copy]).unwrap());
        assert_ne!(look_of(&[&film]).unwrap(), look_of(&[&other]).unwrap());
        assert_eq!(look_of(&[&film, &copy]).unwrap(), look_of(&[&copy, &film]).unwrap());
        assert!(look_of(&[folder.path().join("none")]).is_err());
        let text = serde_json::to_string(&mark(&film)).unwrap();
        assert_eq!(serde_json::from_str::<FileMark>(&text).unwrap(), mark(&film));
    }
}
