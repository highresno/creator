use crate::names::as_read;
use std::cmp::Ordering;
use std::fs::Metadata;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

/// One file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub is_folder: bool,
    pub bytes: u64,
    /// In seconds since 1970.
    pub changed: u64,
    /// The name in small letters, for sorting.
    key: String,
}

impl Item {
    pub fn new(path: PathBuf, name: String, about: &Metadata) -> Self {
        let changed = about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs());
        let is_folder = about.is_dir();
        let key = name.to_lowercase();
        Self { path, name, is_folder, bytes: if is_folder { 0 } else { about.len() }, changed, key }
    }

    /// The letters after the last point, small. Empty for a folder.
    pub fn ending(&self) -> &str {
        let after = self.key.rsplit_once('.').filter(|(name, _)| !name.is_empty());
        after.filter(|_| !self.is_folder).map_or("", |(_, ending)| ending)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Name,
    Changed,
    Kind,
    Size,
}

impl SortBy {
    pub const ALL: [Self; 4] = [Self::Name, Self::Changed, Self::Kind, Self::Size];

    pub fn code(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Changed => "changed",
            Self::Kind => "kind",
            Self::Size => "size",
        }
    }
}

/// Folders come first whichever way it goes. What is alike goes by its name.
pub fn sort(items: &mut [Arc<Item>], by: SortBy, down: bool) {
    let own = |a: &Item, b: &Item| match by {
        SortBy::Name => Ordering::Equal,
        SortBy::Changed => a.changed.cmp(&b.changed),
        SortBy::Kind => a.ending().cmp(b.ending()),
        SortBy::Size => a.bytes.cmp(&b.bytes),
    };
    items.sort_by(|a, b| {
        let turned = |order: Ordering| if down { order.reverse() } else { order };
        let name = as_read(&a.key, &b.key).then_with(|| a.path.cmp(&b.path));
        let name = if by == SortBy::Name { turned(name) } else { name };
        b.is_folder.cmp(&a.is_folder).then_with(|| turned(own(a, b))).then(name)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, is_folder: bool, bytes: u64) -> Arc<Item> {
        let (path, key) = (PathBuf::from(name), name.to_lowercase());
        Arc::new(Item { path, name: name.to_owned(), is_folder, bytes, changed: 0, key })
    }

    #[test]
    fn folders_are_first_both_ways() {
        let mut all =
            [item("b10.mov", false, 1), item("B2.mov", false, 3), item("Sound", true, 0), item("Art", true, 0)];
        let names = |all: &[Arc<Item>]| all.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        sort(&mut all, SortBy::Name, false);
        assert_eq!(names(&all), ["Art", "Sound", "B2.mov", "b10.mov"]);
        sort(&mut all, SortBy::Name, true);
        assert_eq!(names(&all), ["Sound", "Art", "b10.mov", "B2.mov"]);
        sort(&mut all, SortBy::Size, true);
        assert_eq!(names(&all), ["Art", "Sound", "B2.mov", "b10.mov"]);
    }

    #[test]
    fn the_ending_is_after_the_last_point() {
        assert_eq!(item("a.b.MOV", false, 0).ending(), "mov");
        assert_eq!(item(".hidden", false, 0).ending(), "");
        assert_eq!(item("folder.mov", true, 0).ending(), "");
    }
}
