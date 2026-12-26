//! What goes along in his project files besides the project: the finished frames of the roto brushes, so that they are there
//! when he opens it on another computer. The app's own copies of his work are without them: here they lie in the app's folder.

use crate::CUTOUTS_FOLDER;
use app_cutout::Finished;
use app_format::{FileError, Piece, Source};
use app_project::Project;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Along {
    cutouts: Finished,
}

impl Along {
    /// `folder` = the app's own.
    pub fn of(folder: &Path) -> Self {
        Self { cutouts: Finished::in_folder(&folder.join(CUTOUTS_FOLDER)) }
    }

    /// `file` = where it is now: what it has is known too.
    fn pieces(&self, project: &Project, file: Option<&Path>) -> Vec<Piece> {
        let going = self.cutouts.of(project, &file.map(app_format::names_in).unwrap_or_default());
        if going.frames.is_empty() {
            return Vec::new();
        }
        let (name, films) = going.films;
        let films = Piece { name, from: Source::Bytes(films) };
        let frames = going.frames.into_iter().map(|(name, file)| Piece { name, from: Source::File(file) });
        [films].into_iter().chain(frames).collect()
    }

    /// The file has all that is finished.
    pub fn is_all_in(&self, project: &Project, file: &Path) -> bool {
        let pieces = self.pieces(project, Some(file));
        is_none_finished(&pieces) || app_format::has_all(file, &pieces)
    }

    /// `before` = the file it was in until now. What it has comes along, also what the app's folder has no more.
    pub fn save(&self, project: &Project, before: Option<&Path>, file: &Path) -> Result<(), FileError> {
        // Another computer may have put more in it.
        before.into_iter().for_each(|before| self.take_in(before));
        let pieces = self.pieces(project, before);
        if is_none_finished(&pieces) && !before.is_some_and(app_format::is_boxed) {
            return app_format::save(project, file);
        }
        // The project comes first: without what goes along it may fit on the disk.
        app_format::save_with(project, &pieces, before, file).or_else(|why| {
            log::error!("{} is written without what goes along with it: {why}", file.display());
            app_format::save(project, file)
        })
    }

    /// Whatever goes wrong with it, the project can be opened: it is made again then.
    pub fn take_in(&self, file: &Path) {
        let mut cutouts = self.cutouts.take_in();
        if let Err(why) = app_format::pieces_in(file, |name, from| cutouts.take(name, from)) {
            log::error!("not all that is in {} could be taken out: {why}", file.display());
        }
    }
}

fn is_none_finished(pieces: &[Piece]) -> bool {
    !pieces.iter().any(|piece| matches!(&piece.from, Source::File(file) if file.is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work_file::WorkFile;
    use app_cutout::{CUTOUT, CutoutLink, CutoutSetup, CutoutState};
    use app_project::content::{HintStroke, Hints};
    use app_project::{
        Address, Edit, EditError, Family, ItemId, LayerKind, MediaFacts, MediaKind, Name, Place, Span, Store, Thing,
        Value,
    };
    use app_time::{Fps, Frame};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime};

    const FRAMES: usize = 20;

    /// A roto brush on a film.
    fn with_cutout(e: &mut Edit<'_>, film: &Path) -> Result<ItemId, EditError> {
        let (kind, size, fps) = (MediaKind::Video, [64, 36], Some(Fps::FPS_25));
        let comp = e.add_comp(Name::own("Main"), size, Fps::FPS_25, Frame(FRAMES as i64));
        let facts = MediaFacts { kind, size, fps, seconds: 2.0, has_sound: false };
        let media = e.add_media("film", &film.to_string_lossy(), facts);
        let track = e.add_track(comp, None)?;
        let span = Span { start: Frame(0), end: Frame(FRAMES as i64) };
        let layer = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
        let mask = e.add_mask(comp, Name::own("Mask"), Some(layer))?;
        let part = e.add_item(Thing::Mask(mask), Family::Shape, CUTOUT)?;
        let stroke = HintStroke { frame: 5, out: false, size: 9.0, points: vec![[30.0, 20.0]] };
        let hints = Hints { strokes: vec![stroke.into()], ..Hints::default() };
        for (param, value) in [("layer", Value::Ref(Some(Thing::Layer(layer)))), ("hints", Value::Hints(hints.into()))]
        {
            e.change_value(&Address::new(Thing::Item(part), param), Frame(0), &value, false)?;
        }
        Ok(part)
    }

    struct Computer {
        app: PathBuf,
        film: PathBuf,
        file: PathBuf,
    }

    impl Computer {
        fn new(folder: PathBuf) -> Self {
            fs::create_dir_all(&folder).unwrap();
            Self { app: folder.join("app"), film: folder.join("a.mov"), file: folder.join("film.create") }
        }

        fn frames(&self, project: &Project) -> Vec<PathBuf> {
            let frames = Finished::in_folder(&self.app.join(CUTOUTS_FOLDER)).of(project, &Default::default()).frames;
            frames.into_values().collect()
        }

        fn ready(&self, project: &Project) -> usize {
            self.frames(project).iter().filter(|file| file.is_file()).count()
        }

        fn in_file(&self) -> usize {
            let mut count = 0;
            let each = |name: &str, _: &mut dyn std::io::Read| {
                count += usize::from(!name.ends_with(".json"));
                Ok(())
            };
            app_format::pieces_in(&self.file, each).unwrap();
            count
        }
    }

    /// As if the helper had made them.
    fn make(frames: &[PathBuf]) {
        for file in frames {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, file.to_string_lossy().as_bytes()).unwrap();
        }
    }

    fn add_comp(store: &mut Store) {
        let add = |e: &mut Edit<'_>| Ok(e.add_comp(Name::own("More"), [10, 10], Fps::FPS_25, Frame(5)));
        store.edit("comp", Place::default(), add).unwrap();
    }

    #[test]
    fn finished_cutouts_come_along_to_another_computer() {
        let folder = tempfile::tempdir().unwrap();
        let [here, there] = ["here", "there"].map(|name| Computer::new(folder.path().join(name)));
        fs::write(&here.film, vec![1; 300_000]).unwrap();
        let (mut work, mut store) = WorkFile::open(&here.app);
        let part = store.edit("roto", Place::default(), |e| with_cutout(e, &here.film)).unwrap();
        work.save_as(store.project(), &here.file).unwrap();
        assert!(!app_format::is_boxed(&here.file), "nothing is finished yet");
        let frames = here.frames(store.project());
        assert_eq!(frames.len(), FRAMES);
        make(&frames[..15]);
        work.save(&store).unwrap();
        assert_eq!(here.in_file(), 15, "also when he has done nothing more himself");
        make(&frames);
        add_comp(&mut store);
        work.close(&store);
        assert_eq!(here.in_file(), FRAMES);
        // The app's own copies are only the project.
        let own = [here.app.join("last.create")].into_iter();
        let earlier = fs::read_dir(here.app.join("earlier")).unwrap().flat_map(|e| fs::read_dir(e.unwrap().path()));
        let copies: Vec<PathBuf> = own.chain(earlier.flatten().map(|e| e.unwrap().path())).collect();
        assert_eq!(copies.len(), 2, "more of what is finished is no reason to keep the file as it was: {copies:?}");
        assert!(copies.iter().all(|copy| !app_format::is_boxed(copy) && app_format::open(copy).is_ok()));

        fs::copy(&here.file, &there.file).unwrap();
        fs::copy(&here.film, &there.film).unwrap();
        fs::remove_file(&here.film).unwrap();
        let late = SystemTime::now() + Duration::from_secs(100);
        fs::File::options().write(true).open(&there.film).unwrap().set_modified(late).unwrap();
        let (mut work, empty) = WorkFile::open(&there.app);
        let mut store = work.go_to(empty.project(), &there.file).unwrap();
        assert_eq!(there.ready(store.project()), FRAMES);
        let link = CutoutLink::start(CutoutSetup::new(there.app.join(CUTOUTS_FOLDER), 1 << 30, None)).unwrap();
        link.follow(store.project(), None, false, 0);
        let began = Instant::now();
        while link.state(part) != Some(CutoutState::Ready) {
            assert!(began.elapsed() < Duration::from_secs(20), "{:?}", link.state(part));
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(link);

        // Only the file has them.
        let away = folder.path().join("frames");
        fs::rename(there.app.join(CUTOUTS_FOLDER).join("frames"), &away).unwrap();
        let along = Along::of(&there.app);
        along.save(store.project(), Some(&there.file), &there.file).unwrap();
        assert_eq!((there.in_file(), there.ready(store.project())), (FRAMES, FRAMES));

        // The disk with the film is gone, and so is what the app had: it stays in the file all the same.
        fs::rename(&there.film, folder.path().join("away")).unwrap();
        fs::remove_dir_all(there.app.join(CUTOUTS_FOLDER).join("frames")).unwrap();
        add_comp(&mut store);
        work.close(&store);
        assert_eq!(there.in_file(), FRAMES);
        let (work, store) = WorkFile::open(&there.app);
        while !work.is_taken_in() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(there.ready(store.project()), FRAMES, "it is taken in when the app opens too");
        drop(work);

        // Another film with the same name and length is another film.
        fs::write(&there.film, vec![2; 300_000]).unwrap();
        assert_eq!(there.ready(store.project()), 0);
    }
}
