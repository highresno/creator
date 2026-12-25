//! Files on their way into the project: into bins, never twice, and the others that are missing when one is found.

use crate::files::now;
use crate::{App, FilesFor, Notice};
use app_media::Found;
use app_project::{BinId, Edit, EditError, MediaFacts, MediaId, NewMedia, Thing};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A film he has found again. It waits for the others, so that all of them are one step.
#[derive(Debug)]
pub(crate) struct Relinking {
    media: MediaId,
    file: NewMedia,
    /// Where each of the others may be now, the likeliest first.
    others: Vec<(MediaId, Vec<PathBuf>)>,
}

impl App {
    /// With the folders each file lay in, from the one he let go and down: those become bins.
    pub(crate) fn import_files(
        &mut self,
        bin: Option<BinId>,
        files: Vec<(NewMedia, Vec<String>)>,
    ) -> Result<(), EditError> {
        let project = self.store.project();
        let bin = bin.filter(|b| project.bin(*b).is_some());
        let mut known: BTreeMap<String, Option<MediaId>> =
            project.media().filter(|m| m.scene.is_none()).map(|m| (m.path.clone(), Some(m.id))).collect();
        let (mut new, mut old) = (Vec::new(), Vec::new());
        for (file, folders) in files {
            match known.get(&file.path) {
                Some(there) => old.extend(*there),
                None => {
                    known.insert(file.path.clone(), None);
                    new.push((file, folders));
                }
            }
        }
        old.sort_unstable();
        old.dedup();
        let names: Vec<_> = old.iter().map(|m| app_labels::thing(project, Thing::Media(*m))).collect();
        if !names.is_empty() {
            self.notices.push(Notice::of_all("message.file_is_there", "message.files_are_there", &names));
        }
        if !new.is_empty() {
            let add = |e: &mut Edit<'_>| new.into_iter().map(|(f, folders)| add_file(e, f, bin, &folders)).collect();
            let made: Vec<MediaId> = self.store.edit("step.import_media", self.place(), add)?;
            old.extend(made);
        }
        self.session.media.pick(old.into_iter().map(Thing::Media));
        Ok(())
    }

    /// The same film, found somewhere else. Others that are missing may have been moved with it.
    pub(crate) fn relink(&mut self, media: MediaId, file: NewMedia) {
        let Some(item) = self.store.project().media_item(media) else { return };
        let (was, now) = (Path::new(&item.path), Path::new(&file.path));
        let missing = |m: &&std::sync::Arc<app_project::MediaItem>| {
            m.id != media && m.scene.is_none() && self.files.is_missing(Path::new(&m.path))
        };
        let others = self.store.project().media().filter(missing);
        let others: Vec<_> = others.map(|m| (m.id, places(Path::new(&m.path), was, now))).collect();
        let wanted: Vec<_> = others.iter().flat_map(|(_, places)| places.iter().cloned()).collect();
        self.relinking.push_back(Relinking { media, file, others });
        if wanted.is_empty() {
            return self.relink_others(&[]);
        }
        self.files.look_into(FilesFor::OthersMissing, wanted);
    }

    /// All in one step. A file of the same name that is another film is let be.
    pub(crate) fn relink_others(&mut self, found: &[Found]) {
        let Some(Relinking { media, file, others }) = self.relinking.pop_front() else { return };
        let project = self.store.project();
        let mut again = Vec::new();
        for (other, places) in others {
            let Some(item) = project.media_item(other) else { continue };
            let there = places.iter().filter_map(|place| {
                let found = found.iter().find(|f| f.path == *place)?;
                let details = found.details.as_ref().ok()?;
                Some(self.new_media(FilesFor::Change { media: other, same: true }, found, details))
            });
            again.extend(there.into_iter().find(|new| is_same(&item.facts, &new.facts)).map(|new| (other, new)));
        }
        let count = again.len();
        let done = self.store.edit("media.relink", self.place(), |e| {
            e.change_file(media, file, true)?;
            again.into_iter().try_for_each(|(other, new)| e.change_file(other, new, true))
        });
        match done {
            Ok(()) => self.notices.extend(Notice::of_so_many("message.file_found", "message.files_found", count)),
            Err(why) => log::error!("files could not be found again: {why}"),
        }
    }
}

fn add_file(edit: &mut Edit<'_>, file: NewMedia, bin: Option<BinId>, folders: &[String]) -> Result<MediaId, EditError> {
    let mut bin = bin;
    for folder in folders {
        bin = Some(edit.bin_of_folder(folder, bin)?);
    }
    edit.add_files(vec![file], bin, now()).pop().ok_or(EditError::Missing("the file"))
}

/// Where a file can be when another one went from `was` to `now`: moved in the same way, or right beside it.
fn places(old: &Path, was: &Path, now: &Path) -> Vec<PathBuf> {
    let (Some(mut from), Some(mut to)) = (was.parent(), now.parent()) else { return Vec::new() };
    let beside = old.file_name().map(|name| to.join(name));
    // What the two folders end with alike did not move.
    while let (Some(a), Some(b)) = (from.file_name(), to.file_name())
        && a == b
        && let (Some(above), Some(over)) = (from.parent(), to.parent())
    {
        (from, to) = (above, over);
    }
    let moved = old.strip_prefix(from).ok().map(|rest| to.join(rest));
    let beside = beside.filter(|b| moved.as_ref() != Some(b));
    moved.into_iter().chain(beside).collect()
}

fn is_same(old: &MediaFacts, new: &MediaFacts) -> bool {
    let frame = old.fps.map_or(0.04, |fps| 1.0 / fps.per_second());
    (old.kind, old.size, old.fps) == (new.kind, new.size, new.fps) && (old.seconds - new.seconds).abs() <= frame
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(old: &str, was: &str, now: &str) -> Vec<String> {
        let all = places(Path::new(old), Path::new(was), Path::new(now));
        all.iter().map(|p| p.display().to_string().replace('\\', "/")).collect()
    }

    #[test]
    fn a_file_is_looked_for_where_the_other_one_went() {
        assert_eq!(found("/a/day 1/two.mov", "/a/day 1/one.mov", "/b/day 1/one.mov"), ["/b/day 1/two.mov"]);
        let other_day = found("/a/day 2/one.mov", "/a/day 1/one.mov", "/b/day 1/one.mov");
        assert_eq!(other_day, ["/b/day 2/one.mov", "/b/day 1/one.mov"]);
        assert_eq!(found("/else/two.mov", "/a/one.mov", "/b/one.mov"), ["/b/two.mov"]);
        assert_eq!(found("/a/x/two.mov", "/a/one.mov", "/a/x/one.mov"), ["/a/x/x/two.mov", "/a/x/two.mov"]);
    }
}
