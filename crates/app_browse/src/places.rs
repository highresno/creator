//! Lists of places, such as pins and the folders used last, and what becomes of a place when something is moved.

use std::path::{Component, Path, PathBuf};

/// Puts it first. It is there once, and the list is never longer than `most`.
pub fn add(list: &mut Vec<PathBuf>, path: &Path, most: usize) {
    list.retain(|p| !same(p, path));
    list.insert(0, path.to_path_buf());
    list.truncate(most);
}

/// The same place? Windows does not tell small letters from large ones.
pub fn same(a: &Path, b: &Path) -> bool {
    a == b || (a.components().count() == b.components().count() && below(a, b))
}

/// Is `path` this folder, or something in it?
pub fn below(path: &Path, folder: &Path) -> bool {
    rest(path, folder).is_some()
}

/// Where `path` is after these were moved, each `(from, to)`. `None` = where it was.
pub fn moved(path: &Path, moves: &[(PathBuf, PathBuf)]) -> Option<PathBuf> {
    let mut now = None;
    for (from, to) in moves {
        if let Some(rest) = rest(now.as_deref().unwrap_or(path), from) {
            let there = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
            now = Some(there);
        }
    }
    now
}

fn rest(path: &Path, folder: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    for wanted in folder.components() {
        let part = parts.next()?;
        if !is_same_part(part, wanted) {
            return None;
        }
    }
    Some(parts.as_path().to_path_buf())
}

fn is_same_part(a: Component<'_>, b: Component<'_>) -> bool {
    let small = |c: Component<'_>| c.as_os_str().to_string_lossy().to_lowercase();
    a == b || (cfg!(windows) && small(a) == small(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lies_in_a_moved_folder_goes_with_it() {
        let moves = [("/a/clips", "/b/clips"), ("/b/clips/x.mov", "/b/clips/y.mov")];
        let moves = moves.map(|(from, to)| (PathBuf::from(from), PathBuf::from(to)));
        let place = |p: &str| moved(Path::new(p), &moves).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(place("/a/clips/day/1.mov").as_deref(), Some("/b/clips/day/1.mov"));
        assert_eq!(place("/a/clips").as_deref(), Some("/b/clips"));
        assert_eq!(place("/a/clips/x.mov").as_deref(), Some("/b/clips/y.mov"), "one after the other");
        assert_eq!(place("/a/clips 2/x.mov"), None);
    }

    #[test]
    fn the_last_one_is_first_and_there_once() {
        let mut list = Vec::new();
        for path in ["/a", "/b", "/a", "/c", "/d"] {
            add(&mut list, Path::new(path), 3);
        }
        assert_eq!(list, ["/d", "/c", "/a"].map(PathBuf::from));
    }
}
