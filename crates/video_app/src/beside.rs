//! A project folder that was moved, or came from another computer: files that are not where they were are looked for at
//! the same place seen from the project file.

use app_project::{Project, Store};
use std::path::{Path, PathBuf};

/// So many folders up from the project the files may lie, as `film/projects/a.create` and `film/clips/b.mov`.
const UP: usize = 3;

/// The project with the files where they are now. The store as it was when all are there, or none is found.
pub fn found_again(store: Store, project_file: &Path) -> Store {
    let Some(folder) = project_file.parent() else { return store };
    let is_there = |path: &Path| app_media::files_of(path).first().is_some_and(|f| f.exists());
    let mut project = Project::clone(store.project());
    let moved = project.move_files(|path| {
        let path = Path::new(path);
        if is_there(path) {
            return None;
        }
        let there = places(path, folder).into_iter().find(|p| is_there(p))?;
        log::info!("{} is now {}", path.display(), there.display());
        Some(there.to_string_lossy().into_owned())
    });
    if moved { Store::open(project).unwrap_or(store) } else { store }
}

/// Where the file may be, the likeliest first: as much as possible of its old path from the folder of the project, then
/// from those above it. Above it its name alone is not enough.
fn places(path: &Path, folder: &Path) -> Vec<PathBuf> {
    let whole = path.to_string_lossy();
    // The path may be from another system.
    let parts: Vec<_> = whole.split(['/', '\\']).filter(|p| !p.is_empty() && !p.ends_with(':')).collect();
    let mut out = Vec::new();
    for (above, base) in folder.ancestors().enumerate().take(UP + 1) {
        let least = if above == 0 { 1 } else { 2 };
        let ends = (least..=parts.len()).rev().filter_map(|n| parts.get(parts.len() - n..));
        out.extend(ends.map(|end| end.iter().fold(base.to_owned(), |path, part| path.join(part))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::places;
    use crate::work_file::WorkFile;
    use app_project::{MediaFacts, MediaKind, Place, Store};
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_same_place_seen_from_the_project_comes_first() {
        let all = places(Path::new("D:\\old\\film\\clips\\a.mov"), Path::new("/new/film/projects"));
        let place = |p: &str| all.iter().position(|a| a == Path::new(p));
        assert!(place("/new/film/projects/clips/a.mov") < place("/new/film/projects/a.mov"));
        assert!(place("/new/film/clips/a.mov").is_some());
        assert!(place("/new/film/a.mov").is_none(), "a name alone may be another film");
    }

    #[test]
    fn files_that_were_moved_with_the_project_are_found() {
        let folder = std::env::temp_dir().join(format!("video_app_moved_{}", std::process::id()));
        let (old, new) = (folder.join("old"), folder.join("new"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(old.join("clips")).unwrap();
        fs::write(old.join("clips/a.mov"), "a film").unwrap();
        let (mut work, mut store) = WorkFile::open(&folder.join("app"));
        let facts = MediaFacts { kind: MediaKind::Video, size: [10, 10], fps: None, seconds: 1.0, has_sound: false };
        for path in [old.join("clips/a.mov"), PathBuf::from("/gone/b.mov")] {
            let (path, facts) = (path.to_string_lossy().into_owned(), facts.clone());
            store.edit("media", Place::default(), |e| Ok(e.add_media("a", &path, facts))).unwrap();
        }
        work.save_as(store.project(), &old.join("p.create")).unwrap();
        work.start_new(store.project()).unwrap();
        fs::rename(&old, &new).unwrap();
        let store = work.go_to(Store::default().project(), &new.join("p.create")).unwrap();
        let paths: Vec<_> = store.project().media().map(|m| PathBuf::from(&m.path)).collect();
        assert_eq!(paths, [new.join("clips/a.mov"), PathBuf::from("/gone/b.mov")]);
        assert_eq!(store.steps(), 0, "nothing for him to take back");
    }
}
