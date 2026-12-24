//! Numbered pictures that together are one film: `shot_[0001-0120].png` stands for `shot_0001.png` to `shot_0120.png`.
//! That name is the path of the film everywhere in the app; only this file knows what it stands for.

use crate::decode::{PictureStream, Shown};
use crate::error::MediaError;
use crate::source::Moment;
use crate::still::read_still;
use app_time::Fps;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sequence {
    folder: PathBuf,
    before: String,
    after: String,
    /// Numbers have at least so many digits, with zeros in front.
    digits: usize,
    first: u64,
    last: u64,
}

/// The number in a name: the last digits before the end that says what kind of file it is.
struct Numbered<'a> {
    before: &'a str,
    digits: &'a str,
    after: &'a str,
}

fn numbered(name: &str) -> Option<Numbered<'_>> {
    let end = name.rfind('.')?;
    let (stem, after) = name.split_at(end);
    let start = stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (before, digits) = stem.split_at(start);
    (!digits.is_empty()).then_some(Numbered { before, digits, after })
}

impl Sequence {
    /// `None`: an ordinary file, also when it only happens to have such a name.
    pub fn of(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        let (before, rest) = name.rsplit_once('[')?;
        let (range, after) = rest.split_once(']')?;
        let (first, last) = range.split_once('-')?;
        let number = |text: &str| text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse().ok()).flatten();
        let sequence = Self {
            folder: path.parent()?.to_owned(),
            before: before.to_owned(),
            after: after.to_owned(),
            digits: first.len(),
            first: number(first)?,
            last: number(last)?,
        };
        (sequence.first <= sequence.last && !path.is_file()).then_some(sequence)
    }

    pub fn path(&self) -> PathBuf {
        let (first, last, digits) = (self.first, self.last, self.digits);
        self.folder.join(format!("{}[{first:0digits$}-{last:0digits$}]{}", self.before, self.after))
    }

    pub fn frames(&self) -> i64 {
        i64::try_from(self.last - self.first).unwrap_or(i64::MAX - 1) + 1
    }

    /// The picture of a frame, counted from 0.
    pub fn picture(&self, frame: i64) -> PathBuf {
        let number = self.first.saturating_add(u64::try_from(frame).unwrap_or(0)).min(self.last);
        self.folder.join(format!("{}{number:0width$}{}", self.before, self.after, width = self.digits))
    }

    pub fn pictures(&self) -> impl Iterator<Item = PathBuf> {
        (0..self.frames()).map(|n| self.picture(n))
    }

    fn holds(&self, path: &Path) -> bool {
        let found = path.file_name().and_then(|n| numbered(n.to_str()?));
        let number = found.filter(|n| n.before == self.before && n.after == self.after);
        let number = number.and_then(|n| n.digits.parse::<u64>().ok()).filter(|n| (self.first..=self.last).contains(n));
        number.is_some_and(|n| self.picture(i64::try_from(n - self.first).unwrap_or(0)) == path)
    }
}

/// The films in a heap of files: two or more of one name with numbers that follow each other. The rest is left out.
pub fn sequences_in<'a>(files: impl IntoIterator<Item = &'a Path>) -> Vec<PathBuf> {
    /// Folder, what is before the number and what is after it.
    type Name<'a> = (&'a Path, &'a str, &'a str);
    /// With how many digits it is written.
    type Number = (u64, usize);
    let mut alike: BTreeMap<Name<'_>, Vec<Number>> = BTreeMap::new();
    for path in files {
        let parts = path.parent().zip(path.file_name().and_then(|n| numbered(n.to_str()?)));
        if let Some((folder, name)) = parts
            && let Ok(number) = name.digits.parse()
        {
            alike.entry((folder, name.before, name.after)).or_default().push((number, name.digits.len()));
        }
    }
    let mut out = Vec::new();
    for ((folder, before, after), mut numbers) in alike {
        numbers.sort_unstable();
        numbers.dedup();
        let mut found: Vec<Sequence> = Vec::new();
        for (number, digits) in numbers {
            match found.last_mut() {
                // `9` is followed by `10`, `09` by `10` and `099` by `100`, but `009` is not followed by `10`.
                Some(run)
                    if run.last + 1 == number && format!("{number:0width$}", width = run.digits).len() == digits =>
                {
                    run.last = number;
                }
                _ => found.push(Sequence {
                    folder: folder.to_owned(),
                    before: before.to_owned(),
                    after: after.to_owned(),
                    digits,
                    first: number,
                    last: number,
                }),
            }
        }
        out.extend(found.iter().filter(|run| run.frames() > 1).map(Sequence::path));
    }
    out
}

/// The film this picture is one of, as it is on the disk now. `None` when nothing follows on it.
pub fn sequence_around(picture: &Path) -> Option<PathBuf> {
    let files: Vec<PathBuf> = std::fs::read_dir(picture.parent()?).ok()?.flatten().map(|e| e.path()).collect();
    let all = sequences_in(files.iter().map(PathBuf::as_path));
    all.into_iter().find(|path| Sequence::of(path).is_some_and(|s| s.holds(picture)))
}

/// Is this the name of numbered pictures that together are one film?
pub fn is_sequence(path: &Path) -> bool {
    Sequence::of(path).is_some()
}

/// Is this one of the pictures of that film?
pub fn is_in_sequence(picture: &Path, sequence: &Path) -> bool {
    Sequence::of(sequence).is_some_and(|s| s.holds(picture))
}

/// The files on the disk that a path in the project stands for: itself, or all pictures of the film.
pub fn files_of(path: &Path) -> Vec<PathBuf> {
    Sequence::of(path).map_or_else(|| vec![path.to_owned()], |s| s.pictures().collect())
}

/// Reads the pictures one after the other.
pub(crate) struct SequenceStream {
    sequence: Sequence,
    fps: Fps,
    next: i64,
    /// All have the size of the first.
    size: Option<[u32; 2]>,
}

impl SequenceStream {
    pub fn new(sequence: Sequence, fps: Fps) -> Self {
        Self { sequence, fps, next: 0, size: None }
    }

    fn moment(&self, frame: i64) -> Moment {
        Moment((frame as f64 / self.fps.per_second() * Moment::SECOND as f64).round() as i64)
    }
}

impl PictureStream for SequenceStream {
    fn next(&mut self) -> Result<Option<Shown>, MediaError> {
        if self.next >= self.sequence.frames() {
            return Ok(None);
        }
        let (frame, path) = (self.next, self.sequence.picture(self.next));
        self.next += 1;
        let picture = read_still(&path)?;
        let size = *self.size.get_or_insert(picture.size());
        if size != picture.size() {
            return Err(MediaError::Damaged(format!("{}: another size than the others", path.display())));
        }
        Ok(Some(Shown { at: self.moment(frame), until: self.moment(frame + 1), picture }))
    }

    fn jump(&mut self, at: Moment) -> Result<(), MediaError> {
        self.next = ((at.seconds() * self.fps.per_second()).ceil() as i64).clamp(0, self.sequence.frames());
        Ok(())
    }

    fn is_intra(&self) -> bool {
        true
    }

    /// Each picture is a file of its own, and says so itself when it is broken.
    fn be_strict(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(names: &[&str]) -> Vec<String> {
        let paths: Vec<PathBuf> = names.iter().map(|n| Path::new("/shots").join(n)).collect();
        let all = sequences_in(paths.iter().map(PathBuf::as_path));
        all.iter().map(|p| p.strip_prefix("/shots").unwrap().display().to_string()).collect()
    }

    #[test]
    fn numbers_that_follow_each_other_are_one_film() {
        assert_eq!(found(&["a_0003.png", "a_0001.png", "a_0002.png", "b.png"]), ["a_[0001-0003].png"]);
        assert_eq!(found(&["a8.exr", "a9.exr", "a10.exr"]), ["a[8-10].exr"]);
        assert_eq!(found(&["a098.exr", "a099.exr", "a100.exr"]), ["a[098-100].exr"]);
        assert_eq!(found(&["v2 1.tif", "v2 2.tif", "v2 5.tif", "v2 6.tif"]), ["v2 [1-2].tif", "v2 [5-6].tif"]);
        assert!(found(&["a1.png", "a3.png", "a2.jpg", "009.png", "10.png"]).is_empty());
    }

    #[test]
    fn the_name_says_which_pictures_and_no_others() {
        let path = Path::new("/shots/a[1] [098-101].png");
        let sequence = Sequence::of(path).unwrap();
        assert_eq!((sequence.path().as_path(), sequence.frames()), (path, 4));
        assert_eq!(sequence.picture(2), Path::new("/shots/a[1] 100.png"));
        assert!(is_in_sequence(Path::new("/shots/a[1] 099.png"), path));
        for other in ["/shots/a[1] 102.png", "/shots/a[1] 99.png", "/else/a[1] 099.png", "/shots/a[1] 099.jpg"] {
            assert!(!is_in_sequence(Path::new(other), path), "{other}");
        }
        for no in ["/shots/a.png", "/shots/a[1].png", "/shots/a[2-1].png", "/shots/a[-3].png", "/shots/a[x-3].png"] {
            assert!(!is_sequence(Path::new(no)), "{no}");
        }
    }
}
