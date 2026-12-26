//! 3D scenes in the project: into it, out of it again as frames to make, and what he asks the 3D program for.
//!
//! The program is slow to answer, so every question goes on a thread of its own and is taken in by the next frame of the
//! window. An answer for a project that is no longer open is thrown away.

use crate::files::now;
use crate::needs::when;
use crate::view_cmds::USE_AGX;
use crate::{ActsOn, App, Command, FilesFor, Need, Notice, Reason, ViewRequest};
use app_media::{is_sequence, sequence_around};
use app_project::{
    ColorView, CompId, EditError, FileAbout, Layer, LayerId, LayerKind, MediaId, MediaItem, NewMedia, Project,
    ScenePass, SceneSource, StoreId, Thing,
};
use app_scenes::{FinalsState, Making, RunState, SceneFacts, SceneFault, SceneLink, Tracks, runs};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// So many seconds for one frame before it is said.
const LONG: f64 = 10.0;

/// Tells the window that there is an answer.
type Wake = Arc<dyn Fn() + Send + Sync>;

/// The way to the 3D program. The default has none, as on a computer where it could not be made: scenes that are in a
/// project stay there, and nothing else in the app knows the difference.
#[derive(Default)]
pub struct Scenes {
    line: Option<Line>,
    /// What there is in files he has asked about. `None` = still being looked into.
    known: BTreeMap<PathBuf, Option<Vec<SceneFacts>>>,
    list: SceneList,
    /// How many times he has asked the 3D program for something. What comes of it is seen later.
    asked: u64,
    /// The comps where he has been told that a scene in it is seen through AgX in Blender, and how far he had come when
    /// that was looked at last.
    told_of_agx: BTreeSet<CompId>,
    looked_at: Option<(StoreId, CompId, u64)>,
}

struct Line {
    link: Arc<SceneLink>,
    wake: Wake,
    say: Sender<(StoreId, Answer)>,
    said: Receiver<(StoreId, Answer)>,
}

/// What came of a question about the layer that shows a scene.
type OfLayer = (LayerId, Result<Tracks, SceneFault>);

enum Answer {
    File {
        ask: Option<FilesFor>,
        file: PathBuf,
        scenes: Result<Vec<SceneFacts>, SceneFault>,
    },
    /// What was picked when he asked, and what he had done.
    Tracks {
        asked_with: (Vec<LayerId>, u64),
        all: Vec<OfLayer>,
    },
    Addon(Result<(), SceneFault>),
    List(ListKey, Vec<RunState>),
}

/// What of the scenes a comp needs. It is worked out again when anything it stands on has changed.
#[derive(Default)]
struct SceneList {
    asked: Option<ListKey>,
    is_coming: bool,
    here: Option<(ListKey, Vec<RunState>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ListKey {
    comp: CompId,
    revision: u64,
    round: u64,
    finals: FinalsState,
}

pub fn is_scene_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("blend"))
}

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("scene.list", Need::Check(some_scene), ActsOn::WholeComp, |app| {
            app.requests.push(ViewRequest::OpenScenes);
            Ok(())
        }),
        Command::new("scene.make_all", Need::Check(some_scene_to_make), ActsOn::WholeComp, |app| {
            app.make_scenes();
            Ok(())
        }),
        Command::new("scene.add_layers", Need::Check(some_scene_picked), ActsOn::NotLayers, |app| {
            app.ask_for_tracks();
            Ok(())
        }),
        Command::new("scene.retry", Need::Check(is_linked), ActsOn::NotLayers, |app| {
            app.scenes.known.clear();
            app.scenes.asked += 1;
            app.scenes.link().into_iter().for_each(|link| link.retry());
            Ok(())
        }),
        Command::new("scene.install_addon", Need::Check(is_linked), ActsOn::NotLayers, |app| {
            app.scenes.asked += 1;
            app.ask_scenes(|link| Answer::Addon(link.install_addon()));
            Ok(())
        }),
    ]
}

fn is_linked(app: &App) -> Result<(), Reason> {
    when(app.scenes.line.is_some(), "no_scene_link")
}

fn some_scene(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(app.store.project().media().any(|m| m.scene.is_some()), "no_scene_here")
}

/// When all that is left has something wrong with it, asking again changes nothing before that is put right.
fn some_scene_to_make(app: &App) -> Result<(), Reason> {
    is_linked(app)?;
    some_scene(app)?;
    let here = app.scenes.list.here.as_ref().filter(|(key, _)| Some(key.comp) == app.session.comp);
    let is_stuck =
        here.is_some_and(|(_, list)| list.iter().any(|s| s.left > 0) && !list.iter().any(RunState::can_be_made));
    when(!is_stuck, "scene_faults")
}

fn some_scene_picked(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    is_linked(app)?;
    when(!app.scene_targets().is_empty(), "not_for_this_layer")
}

/// The scene a layer shows.
fn scene_of(project: &Project, layer: LayerId) -> Option<&Arc<MediaItem>> {
    let LayerKind::Video { media } = project.layer(layer)?.kind else { return None };
    project.media_item(media).filter(|m| m.scene.is_some())
}

impl Scenes {
    pub fn start(&mut self, link: Arc<SceneLink>, wake: Wake) {
        let (say, said) = channel();
        self.line = Some(Line { link, wake, say, said });
    }

    pub fn link(&self) -> Option<&Arc<SceneLink>> {
        self.line.as_ref().map(|l| &l.link)
    }

    pub(crate) fn forget(&mut self) {
        (self.known, self.list, self.told_of_agx) = Default::default();
    }

    pub fn asked(&self) -> u64 {
        self.asked
    }

    /// The picture the 3D program is at, when it has been at it for so long that he may wonder.
    pub fn waits_for(&self) -> Option<Making> {
        self.link()?.making().filter(|m| m.seconds >= LONG)
    }

    /// How far the frames are that he asked to have made.
    pub fn finals(&self) -> FinalsState {
        self.link().map(|l| l.finals()).unwrap_or_default()
    }
}

impl App {
    /// Another number means that what is on screen of films, scenes or cutouts may no longer be right.
    pub fn media_round(&self) -> u64 {
        let cutouts = self.cutouts.link().map_or(0, |l| l.round());
        self.files.round() + self.scenes.link().map_or(0, |l| l.round()) + cutouts
    }

    /// Finds out what these files are, whatever they are. They come into the project by themselves.
    pub fn look_into(&mut self, ask: FilesFor, files: Vec<PathBuf>) {
        let (scenes, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| is_scene_file(f));
        if !files.is_empty() {
            self.files.look_into(ask, self.whole_films(ask, files));
        }
        if self.scenes.line.is_none() && !scenes.is_empty() {
            self.notices.push(Notice::new(SceneFault::NoProgram.code(), ""));
        }
        for file in scenes {
            self.ask_about(Some(ask), file);
        }
    }

    /// One picture chosen for a film of numbered pictures means the film that one is in.
    fn whole_films(&self, ask: FilesFor, files: Vec<PathBuf>) -> Vec<PathBuf> {
        let FilesFor::Change { media, .. } = ask else { return files };
        let old = self.store.project().media_item(media).filter(|m| is_sequence(Path::new(&m.path)));
        let whole = |file: PathBuf| old.and_then(|_| sequence_around(&file)).unwrap_or(file);
        files.into_iter().map(whole).collect()
    }

    fn ask_about(&mut self, ask: Option<FilesFor>, file: PathBuf) {
        if ask.is_some() {
            self.say_if_busy();
        }
        self.ask_scenes(move |link| Answer::File { ask, scenes: link.look_into(&file), file });
    }

    /// He asked for something and nothing will be seen of it yet: the 3D program does one thing at a time.
    fn say_if_busy(&mut self) {
        if self.scenes.link().is_some_and(|link| link.is_busy()) {
            self.notices.push(Notice::new("message.scene_waits", ""));
        }
    }

    fn ask_scenes(&self, ask: impl FnOnce(&SceneLink) -> Answer + Send + 'static) {
        let Some(line) = &self.scenes.line else { return };
        let (link, wake, say, store) = (line.link.clone(), line.wake.clone(), line.say.clone(), self.store.id());
        let asked = std::thread::Builder::new().name("scene question".to_owned()).spawn(move || {
            // Nobody listens any more: the app has closed.
            let _ = say.send((store, ask(&link)));
            wake();
        });
        if let Err(why) = asked {
            log::error!("no thread for a question about a scene: {why}");
        }
    }

    /// Once for each frame.
    pub(crate) fn look_after_scenes(&mut self) {
        let Some(line) = &self.scenes.line else { return };
        // Nothing else can be changed while he drags or a colour picker stands open, and what he writes in must not go
        // away: they wait until he is done.
        let is_free = !self.store.is_dragging() && self.typing().is_none();
        let answers: Vec<_> = if is_free { line.said.try_iter().collect() } else { Vec::new() };
        for (scene, fault) in line.link.take_news() {
            self.notices.push(Notice::new(fault.code(), scene));
        }
        for (file, names) in line.link.take_missing() {
            log::warn!("{} uses files that are gone: {}", file.display(), names.join(", "));
            self.notices.push(Notice::new("message.scene_files_gone", names.join(", ")));
        }
        for (store, answer) in answers {
            if store == self.store.id() {
                self.take_answer(answer);
            }
        }
        if is_free {
            self.tell_of_agx();
        }
    }

    /// Once for each comp, when a scene he has just brought in comes into it. What he has chosen himself stays.
    fn tell_of_agx(&mut self) {
        let Some(comp) = self.comp() else { return };
        let now = (self.store.id(), comp.id, self.store.revision());
        if self.scenes.looked_at == Some(now) {
            return;
        }
        let (id, project) = (comp.id, self.store.project());
        let is_agx = |layer: &Arc<Layer>| {
            let item = scene_of(project, layer.id)?;
            let source = item.scene.as_ref().filter(|s| s.pass == ScenePass::Picture)?;
            let known = self.scenes.known.get(Path::new(&item.path))?.as_ref()?;
            known.iter().find(|s| s.name == source.scene && s.agx).map(|s| s.name.clone())
        };
        let is_plain = comp.color_view == ColorView::Standard && !self.scenes.told_of_agx.contains(&id);
        let found = is_plain.then(|| comp.layers().find_map(is_agx)).flatten();
        self.scenes.looked_at = Some(now);
        if let Some(scene) = found {
            self.scenes.told_of_agx.insert(id);
            self.notices.push(Notice::new("message.scene_uses_agx", scene).with_undo(USE_AGX));
        }
    }

    /// The scenes the project has now: only about these does the 3D program tell.
    pub(crate) fn follow_scenes(&self) {
        if let Some(link) = self.scenes.link() {
            link.follow(self.store.project());
        }
    }

    fn take_answer(&mut self, answer: Answer) {
        let done = match answer {
            Answer::File { ask, file, scenes: Ok(scenes) } => {
                self.scenes.known.insert(file.clone(), Some(scenes.clone()));
                ask.map_or(Ok(()), |ask| self.take_scenes(ask, &file, &scenes))
            }
            Answer::File { ask, file, scenes: Err(why) } => {
                self.scenes.known.insert(file.clone(), Some(Vec::new()));
                if ask.is_some() {
                    self.say_fault(&why, &file.to_string_lossy());
                }
                Ok(())
            }
            Answer::Tracks { asked_with, all } => self.add_tracks(&all, &asked_with),
            Answer::Addon(Ok(())) => {
                self.notices.push(Notice::new("message.scene_addon", ""));
                Ok(())
            }
            Answer::Addon(Err(why)) => {
                self.say_fault(&why, "");
                Ok(())
            }
            Answer::List(key, list) => {
                (self.scenes.list.here, self.scenes.list.is_coming) = (Some((key, list)), false);
                Ok(())
            }
        };
        if let Err(why) = done {
            log::error!("a scene could not go into the project: {why}");
        }
    }

    fn say_fault(&mut self, why: &SceneFault, about: &str) {
        log::warn!("about a scene: {why}");
        let name = about.rsplit(['/', '\\']).next().unwrap_or(about);
        self.notices.push(Notice::new(why.code(), name.to_owned()));
    }

    fn take_scenes(&mut self, ask: FilesFor, file: &Path, scenes: &[SceneFacts]) -> Result<(), EditError> {
        let place = self.place();
        match ask {
            FilesFor::Sequence | FilesFor::OthersMissing => Ok(()),
            FilesFor::Import(bin) => {
                let bin = bin.filter(|b| self.store.project().bin(*b).is_some());
                let new = scenes.iter().map(|s| s.media(file, None, ScenePass::Picture)).collect();
                let made = self.store.edit("step.import_media", place, |e| Ok(e.add_scenes(new, bin, now())))?;
                let blind = scenes.iter().filter(|s| s.cameras.is_empty()).map(|s| s.name.clone());
                let blind = blind.collect::<Vec<_>>().join(", ");
                if !blind.is_empty() {
                    self.notices.push(Notice::new(SceneFault::WithoutCamera(String::new()).code(), blind));
                }
                self.session.media.pick(made.into_iter().map(Thing::Media));
                Ok(())
            }
            FilesFor::Change { media, same } => {
                let Some(new) = self.in_place_of(media, file, scenes) else { return Ok(()) };
                let step = if same { "media.relink" } else { "media.replace" };
                self.store.edit(step, place, |e| e.change_scene(media, new, same))
            }
            FilesFor::Again(media) => {
                let Some(new) = self.in_place_of(media, file, scenes) else { return Ok(()) };
                let is_known = self.store.project().media_item(media).is_some_and(|m| {
                    (&m.facts, m.about.bytes, m.scene.as_ref()) == (&new.0.facts, new.0.about.bytes, Some(&new.1))
                });
                if is_known {
                    return Ok(());
                }
                self.store.edit("media.reload", place, |e| e.change_scene(media, new, true))
            }
        }
    }

    /// The scene of the same name with the camera and the pass he had, else the first there is.
    fn in_place_of(&self, media: MediaId, file: &Path, scenes: &[SceneFacts]) -> Option<(NewMedia, SceneSource)> {
        let old = self.store.project().media_item(media)?.scene.as_ref();
        let same = old.and_then(|old| scenes.iter().find(|s| s.name == old.scene).map(|s| (s, old)));
        match same {
            Some((scene, old)) => Some(scene.media(file, old.camera.clone(), old.pass)),
            None => Some(scenes.first()?.media(file, None, ScenePass::Picture)),
        }
    }

    // ---------- other cameras and passes ----------

    /// The cameras of a scene that is in the project. Empty until the file has been looked into; ask again.
    pub fn scene_cameras(&mut self, item: &MediaItem) -> Vec<String> {
        let (Some(source), true) = (&item.scene, self.scenes.line.is_some()) else { return Vec::new() };
        let file = PathBuf::from(&item.path);
        match self.scenes.known.get(&file) {
            Some(known) => {
                let scene = known.iter().flatten().find(|s| s.name == source.scene);
                scene.map(|s| s.cameras.clone()).unwrap_or_default()
            }
            None => {
                self.scenes.known.insert(file.clone(), None);
                self.ask_about(None, file);
                Vec::new()
            }
        }
    }

    /// The same scene once more, seen by another camera or as another pass. It lies beside the first.
    pub fn add_scene_view(&mut self, of: MediaId, change: impl Fn(&mut SceneSource)) -> Result<(), EditError> {
        let item = self.store.project().media_item(of).ok_or(EditError::Missing("the scene"))?.clone();
        let mut source = item.scene.clone().ok_or(EditError::Missing("the scene"))?;
        change(&mut source);
        let known = self.store.project().media().find(|m| m.path == item.path && m.scene.as_ref() == Some(&source));
        if let Some(known) = known {
            let known = Thing::Media(known.id);
            self.session.media.pick([known]);
            return Ok(());
        }
        // One sees through the picture alone: a pass is numbers for the whole frame.
        let clear = item.about.alpha || self.is_clear(&item);
        let about = FileAbout { alpha: clear && source.pass == ScenePass::Picture, ..item.about.clone() };
        let color_profile = item.color.from_file.clone();
        let file = NewMedia { path: item.path.clone(), facts: item.facts.clone(), about, color_profile };
        let bin = item.filing.bin;
        let made = self
            .store
            .edit("step.import_media", self.place(), |e| Ok(e.add_scenes(vec![(file, source)], bin, now())))?;
        self.session.media.pick(made.into_iter().map(Thing::Media));
        Ok(())
    }

    /// From the file, or from another pass of the same scene.
    fn is_clear(&self, item: &MediaItem) -> bool {
        let Some(source) = &item.scene else { return false };
        let is_it = |m: &Arc<MediaItem>| {
            m.path == item.path && m.about.alpha && m.scene.as_ref().is_some_and(|s| s.scene == source.scene)
        };
        let known = self.scenes.known.get(Path::new(&item.path)).into_iter().flatten().flatten();
        self.store.project().media().any(is_it) || known.into_iter().any(|s| s.name == source.scene && s.clear)
    }

    // ---------- the camera and the empties ----------

    fn scene_targets(&self) -> Vec<LayerId> {
        let project = self.store.project();
        self.targets().into_iter().filter(|l| scene_of(project, *l).is_some()).collect()
    }

    fn ask_for_tracks(&mut self) {
        let project = self.store.project();
        let shown = self.scene_targets().into_iter();
        let shown: Vec<_> = shown.filter_map(|l| Some((l, scene_of(project, l)?.clone()))).collect();
        self.scenes.asked += 1;
        self.say_if_busy();
        let asked_with = self.at_hand();
        self.ask_scenes(move |link| {
            let all = shown.into_iter().map(|(layer, item)| (layer, link.tracks(&item))).collect();
            Answer::Tracks { asked_with, all }
        });
    }

    /// What he is at: what is picked, and how far he has come.
    fn at_hand(&self) -> (Vec<LayerId>, u64) {
        (self.session.picked.iter().copied().collect(), self.store.revision())
    }

    /// All in one step, also when several scenes were picked. They are only picked if he is still where he asked.
    fn add_tracks(&mut self, all: &[OfLayer], asked_with: &(Vec<LayerId>, u64)) -> Result<(), EditError> {
        let is_still_there = self.at_hand() == *asked_with;
        let mut new = Vec::new();
        for (shown, tracks) in all {
            // He may have deleted or locked it meanwhile.
            if scene_of(self.store.project(), *shown).is_none() || self.is_locked(Thing::Layer(*shown)) {
                continue;
            }
            match tracks {
                Ok(tracks) => new.push((*shown, tracks)),
                Err(why) => {
                    let about = app_labels::thing(self.store.project(), Thing::Layer(*shown));
                    self.say_fault(why, &about);
                }
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        let is_exact = new.iter().all(|(shown, tracks)| tracks.fits(self.store.project(), *shown));
        let made = self.store.edit("scene.add_layers", self.place(), |e| {
            let mut made = Vec::new();
            for (shown, tracks) in new {
                made.extend(tracks.add_layers(e, shown)?);
            }
            Ok(made)
        })?;
        if is_still_there {
            self.pick(made);
        }
        if !is_exact {
            self.notices.push(Notice::new("message.scene_camera_apart", ""));
        }
        Ok(())
    }

    // ---------- what must be made ----------

    /// The scenes this comp needs and how far each is. `None` = not known yet. An older answer stands until the new one
    /// is here.
    pub fn scene_list(&mut self, comp: CompId) -> Option<&[RunState]> {
        let link = self.scenes.link()?;
        let key = ListKey { comp, revision: self.store.revision(), round: link.round(), finals: link.finals() };
        let list = &mut self.scenes.list;
        if list.asked != Some(key) && !list.is_coming {
            (list.asked, list.is_coming) = (Some(key), true);
            let project = self.store.project().clone();
            self.ask_scenes(move |link| {
                let range = project.comp(comp).map(|c| c.range);
                let runs = range.map(|range| runs(&project, comp, range)).unwrap_or_default();
                Answer::List(key, link.look_over(runs))
            });
        }
        let here = self.scenes.list.here.as_ref().filter(|(k, _)| k.comp == comp);
        here.map(|(_, list)| list.as_slice())
    }

    pub fn stop_scenes(&self) {
        self.scenes.link().into_iter().for_each(|link| link.drop_finals());
    }

    /// Has all frames of the open comp made that are not made yet.
    pub fn make_scenes(&mut self) {
        self.scenes.asked += 1;
        let (Some(link), Some(comp)) = (self.scenes.link().cloned(), self.comp()) else { return };
        let (project, id, range) = (self.store.project().clone(), comp.id, comp.range);
        let asked = std::thread::Builder::new()
            .name("scene finals".to_owned())
            .spawn(move || link.make_finals(&runs(&project, id, range)));
        if let Err(why) = asked {
            log::error!("no thread to have scenes made: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use app_project::{MediaFacts, MediaKind, Name, Span};
    use app_time::Frame;

    /// A comp with a scene in it, picked, and what the 3D program answers about it.
    fn scene() -> (App, LayerId, Vec<OfLayer>) {
        let mut app = App::default();
        Registry::default().run("comp.new", &mut app).unwrap();
        let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
        let facts = MediaFacts { kind: MediaKind::Video, size: [64, 36], fps: None, seconds: 2.0, has_sound: false };
        let file = NewMedia { path: "a.blend".into(), facts, about: FileAbout::default(), color_profile: None };
        let source = SceneSource { scene: "One".into(), camera: None, pass: ScenePass::Picture, first: 1 };
        let made = app.store.edit("add", app.place(), |e| {
            let media = e.add_scenes(vec![(file, source)], None, 0)[0];
            let span = Span { start: Frame(0), end: Frame(1) };
            e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)
        });
        let layer = made.unwrap();
        app.pick([layer]);
        let at = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0, 0.0, 1.0];
        let lens = serde_json::json!({ "at": at, "reach": 1.4, "shift": [0.0, 0.0], "flat": false, "f_stop": 2.8 });
        let answer = serde_json::json!({ "camera": [lens], "things": [{ "name": "Mark", "at": [at] }] });
        (app, layer, vec![(layer, Tracks::of(answer))])
    }

    #[test]
    fn the_camera_is_picked_when_it_comes_unless_he_has_gone_on() {
        let (mut app, layer, all) = scene();
        let asked_with = app.at_hand();
        app.add_tracks(&all, &asked_with).unwrap();
        assert_eq!(app.comp().unwrap().layers().count(), 3);
        assert!(!app.session.picked.contains(&layer) && app.session.picked.len() == 2);

        let (mut app, _, all) = scene();
        let asked_with = app.at_hand();
        Registry::default().run("layer.new_solid", &mut app).unwrap();
        let solid = app.session.active;
        app.add_tracks(&all, &asked_with).unwrap();
        assert_eq!(app.comp().unwrap().layers().count(), 4, "they are there");
        assert_eq!((app.session.picked.len(), app.session.active), (1, solid), "but he goes on with his own");
    }

    #[test]
    fn the_lens_follows_how_wide_the_scene_is_shown() {
        let added = |size: [u32; 2], change: &dyn Fn(&mut App, Thing)| {
            let (mut app, layer, all) = scene();
            let comp = app.comp().unwrap().id;
            app.store.edit("size", app.place(), |e| e.comp(comp).map(|c| c.size = size)).unwrap();
            change(&mut app, Thing::Layer(layer));
            app.add_tracks(&all, &app.at_hand()).unwrap();
            let project = app.store.project();
            let camera = project.comp(comp).unwrap().layers().find(|l| l.kind == LayerKind::Camera).unwrap().id;
            let focal = app_project::Eval::new(project).number(
                Thing::Layer(camera),
                "focal",
                app_project::Moment::new(comp, Frame(0)),
            );
            (focal, app.notices.iter().any(|n| n.label == "message.scene_camera_apart"))
        };
        let placed = |scale: f64, x: f64| {
            move |app: &mut App, layer: Thing| {
                let set = |param: &'static str, value: [f64; 2]| {
                    (app_project::Address::new(layer, param), app_project::Value::Pair(value))
                };
                let all = [set("scale", [scale; 2]), set("anchor", [32.0, 18.0]), set("position", [x, 64.0])];
                let done = app.store.edit("set", app.place(), |e| {
                    all.into_iter()
                        .try_for_each(|(at, value)| e.prop(&at).map(|p| *p = app_project::Prop::fixed(value)))
                });
                done.unwrap();
            }
        };
        // 64 wide in a comp of 64, and the same made twice as wide to fill the height of a square one.
        let (whole, twice) = (added([64, 128], &placed(100.0, 32.0)), added([64, 128], &placed(200.0, 32.0)));
        assert!((twice.0 - whole.0 * 2.0).abs() < 1e-6, "{} should be twice {}", twice.0, whole.0);
        assert!(!whole.1 && !twice.1);
        assert!(added([64, 128], &placed(100.0, 40.0)).1, "he is told that it can not fit");
    }
}
