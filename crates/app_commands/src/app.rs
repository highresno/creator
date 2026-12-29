use crate::ViewTool;
use crate::assets::{AssetsSession, Library};
use crate::browse::Browse;
use crate::comp_cmds::Tabs;
use crate::copied_effects::CopiedEffects;
use crate::copied_keys::CopiedKeys;
use crate::cutouts::{Cutouts, UNLOCK};
use crate::drawing::PickedReflection;
use crate::eases::Eased;
use crate::export::ExportDesk;
use crate::files::{AppFiles, FileRequest};
use crate::habits::Habits;
use crate::keys::Panel;
use crate::layout_cmds::{LayoutFacts, LayoutRequest};
use crate::letters::Letters;
use crate::media::MediaSession;
use crate::nodes::{NodeViews, NodesRequest, WiredValues};
use crate::places::Boxes;
use crate::preferences::{Preferences, SettingsPage};
use crate::render::{Films, FolderFor, Plans, Taken};
use crate::routes::Routes;
use crate::scenes::Scenes;
use crate::shelf::Shelf;
use crate::surveys::Surveys;
use crate::timeline::{CopiedClips, Timeline};
use crate::traces::Traces;
use crate::typing::Typing;
use crate::value_search::SavedSearch;
use crate::view_cmds::USE_AGX;
use crate::{FreeView, Mode, Operation, Side, ViewSettings};
use app_path::PointAt;
use app_project::{
    Address, Comp, CompId, Ease, End, Eval, Expressions, Family, GraphId, Item, ItemId, KeyId, Layer, LayerId, Memory,
    Moment, ParamKey, Place, RulerGuideId, Runner, Store, StoreId, Thing, Value,
};
use app_text::{Fonts, Measuring};
use app_time::Frame;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// What is open and picked. Not part of the project: never saved with it and never an undo step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Session {
    /// How he works now. Ask [`App::mode`], and change it with [`App::set_mode`].
    pub mode: Mode,
    pub comp: Option<CompId>,
    /// The open comps. Ask [`App::open_comps`].
    pub tabs: Tabs,
    /// Ask [`App::route`].
    pub routes: Routes,
    pub frame: Frame,
    /// Picked layers. May hold layers that are gone (after undo); ask [`App::selected`].
    pub picked: BTreeSet<LayerId>,
    /// The one Properties shows, always one of the picked.
    pub active: Option<LayerId>,
    /// Picked shapes, animators, effects and nodes. May hold parts of layers that are not picked; ask
    /// [`App::target_parts`].
    pub parts: BTreeSet<ItemId>,
    /// Picked effects whose mask he works on, not their own values. Ask [`App::is_at_mask`].
    pub at_mask: BTreeSet<ItemId>,
    /// Effects that are looked at alone: the others on their layers do nothing for as long as he looks. The film is
    /// not changed by it. Ask [`App::solo_parts`].
    pub solo_parts: BTreeSet<ItemId>,
    /// Picked points in the room of a camera track. May hold points that are gone; ask [`App::room_points`].
    pub room_points: BTreeSet<(LayerId, u32)>,
    /// Picked keyframes. May hold keys that are gone.
    pub keys: BTreeSet<KeyId>,
    pub eased: Eased,
    pub auto_key: bool,
    /// Something hangs on the pointer until he clicks, perhaps before the project knows of it. No command runs meanwhile.
    pub hangs: bool,
    pub playing: bool,
    /// Where he last began to play, for `time.replay`. A jump or the end of the comp does not change it.
    pub played_from: Option<(CompId, Frame)>,
    /// What the pointer does in the viewer.
    pub view_tool: ViewTool,
    /// What the viewer draws over the picture.
    pub view: ViewSettings,
    /// How he looks at the space of each comp. Ask [`App::free_view`].
    pub free: BTreeMap<CompId, FreeView>,
    /// Picked points of the picked shapes. May hold points that are gone; ask [`App::picked_points`].
    pub points: BTreeMap<ItemId, BTreeSet<PointAt>>,
    /// The corner of the track he works on that is picked. Ask [`App::picked_grip`].
    pub trace_corner: Option<usize>,
    /// The line the pen adds to. Ask [`App::growing`].
    pub growing: Option<ItemId>,
    /// How many steps there were before the pen began on a new shape.
    pub(crate) pen_from: Option<usize>,
    /// A new shape looks like this one.
    pub last_shape: Option<ItemId>,
    pub timeline: Timeline,
    /// Where the last brush stroke ended, for a straight line that goes on from there.
    pub last_stroke: Option<(CompId, app_geom::Point)>,
    /// The layer he types or paints in now.
    pub at_work: Option<LayerId>,
    pub media: MediaSession,
    pub assets: AssetsSession,
    /// What the panels with nodes show.
    pub nodes: NodeViews,
    pub pointed: Pointed,
    /// Sections of the inputs of a graph that he has the other way round in Properties than the graph says, by effect.
    pub turned_sections: BTreeSet<(ItemId, ParamKey)>,
    /// The letters he has marked while he types in a text. Values that can differ between letters are then theirs.
    /// Whoever lets him type sets it, and clears it when he is done.
    pub letters: Option<Letters>,
    /// The text he types in. Ask [`App::typing`].
    pub typing: Option<Typing>,
    /// The reflection he has picked in a Lens Flare. Ask [`App::picked_reflection`].
    pub reflection: Option<PickedReflection>,
    /// The value he copied.
    pub copied: Option<Copied>,
    /// The code he copied, with the names he sees: on another value it reads what has those names there.
    pub copied_code: Option<String>,
}

/// What the pointer is on, for commands about one value or one name. While a menu or search is open it is what the
/// pointer was on before that.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pointed {
    pub value: Option<Address>,
    /// The number of a pair (0 = x), when the pointer is on one of them.
    pub component: Option<u8>,
    /// It is on the line of this value over time, and not on its field.
    pub line: Option<OnLine>,
    pub name: Option<Thing>,
    /// The layer under the pointer, by its clip or its picture. Panels say it, also while something is dragged.
    pub layer: Option<LayerId>,
    /// It is in the row with the time of a clip.
    pub time: Option<(LayerId, crate::OnTime)>,
    /// It is on the button that works this out from the playhead, that way.
    pub run: Option<(Thing, app_project::content::HintWay)>,
    /// A handle of a fade.
    pub fade: Option<OnFade>,
    /// The lower edge of this row in the timeline, by which it is made higher.
    pub edge: Option<(LayerId, crate::value_rows::ValueRow)>,
    /// The heading of a section of this effect.
    pub section: Option<(ItemId, ParamKey)>,
}

/// What a handle of a fade is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFade {
    /// How long the fade at this end is.
    Long(LayerId, End),
    /// How its line bends.
    Bend(LayerId, End),
    /// The clip that goes over into another, or could, and that one.
    Cross([LayerId; 2]),
}

/// Where on the line of a value the pointer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnLine {
    /// On a point, or near one.
    Point(KeyId),
    Beside,
}

/// A value that was copied, and where it is, so another value can follow it.
#[derive(Debug, Clone, PartialEq)]
pub struct Copied {
    pub value: Value,
    pub from: Address,
    pub component: Option<u8>,
}

/// Something he should know: a file that could not be read, or what he just did where it may not be seen. Never an
/// answer to a grey button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Its words are in `app_labels`.
    pub label: &'static str,
    /// What it is about: the name of a file, a number. It stands where the words say
    /// `{}`, else in front of them.
    pub about: String,
    /// He did it himself, so it is soon read.
    pub is_own: bool,
    /// The command behind its button: what takes it back, or what he may want now.
    pub undo: Option<&'static str>,
}

impl Notice {
    pub fn new(label: &'static str, about: impl Into<String>) -> Self {
        Self { label, about: about.into(), is_own: false, undo: None }
    }

    /// What he did himself. Only the last of these is seen.
    pub fn done(label: &'static str, about: impl Into<String>) -> Self {
        Self { is_own: true, ..Self::new(label, about) }
    }

    /// What was done with these: the name of it when it is one, else how many.
    pub(crate) fn of_all(one: &'static str, many: &'static str, names: &[String]) -> Self {
        match names {
            [name] => Self::done(one, name.clone()),
            _ => Self::done(many, names.len().to_string()),
        }
    }

    /// What happened to so many. `None` = to none. The words for one stand alone.
    pub(crate) fn of_so_many(one: &'static str, many: &'static str, count: usize) -> Option<Self> {
        match count {
            0 => None,
            1 => Some(Self::new(one, "")),
            _ => Some(Self::new(many, count.to_string())),
        }
    }

    /// Why what he did can not be done here, with a button when there is something that opens for it.
    pub fn refused(why: &crate::Reason) -> Self {
        let told = Self::new(app_labels::key("reason", why.0).unwrap_or("message.failed"), "");
        if why.0 == "cutout_frozen" { told.with_undo(UNLOCK) } else { told }
    }

    pub fn with_undo(self, command: &'static str) -> Self {
        Self { undo: Some(command), ..self }
    }

    /// The code of the words on the button.
    pub fn button(&self) -> Option<&'static str> {
        self.undo.map(|command| match command {
            USE_AGX => "command.comp.use_agx",
            UNLOCK => "cutout.unlock",
            _ => "command.edit.undo",
        })
    }

    pub fn text(&self) -> String {
        let words = app_labels::text(self.label);
        match self.about.as_str() {
            "" => words.to_owned(),
            about if words.contains("{}") => words.replace("{}", about),
            about => format!("{about}: {words}"),
        }
    }
}

/// Closing now would lose something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyStay {
    /// The disk takes no more, for example.
    NotSaved,
    MakingFilm,
    /// To another drive.
    MovingFiles,
}

/// Something only the window can do. The command asks; the panel does it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewRequest {
    FrameAll(Panel),
    /// The viewer looks at this.
    Zoom(Zoom),
    /// What is picked in the timeline, or everything when nothing is.
    FrameSelected(Panel),
    OpenSearch,
    /// Type in the active text layer, with all of it selected.
    Layout(LayoutRequest),
    /// Type a new name where the old one stands.
    Rename(Thing),
    /// Write code for the value under the pointer.
    EditExpression,
    /// Choose the parent of the picked layers from a list.
    PickParent,
    /// Choose a mask from a list, for the picked layers to share.
    PickMask,
    /// The same with a painting.
    PickPainting,
    /// Choose a label colour for the picked layers from a list.
    PickLabel,
    /// Choose the comp to go to from a list.
    PickComp,
    /// Show or hide the part of a panel that stands beside what matters most in it.
    ToggleList(Panel),
    /// The list of colour profiles for the picked media.
    PickColorProfile,
    /// Name, folder and picture of what goes into the library.
    /// This, or what he is on.
    SaveAsset(Option<Thing>),
    /// Type a new name for the picked asset, or for the folder he looks in.
    RenameAsset,
    /// On this page, or the one he was on.
    OpenSettings(Option<SettingsPage>),
    OpenExport,
    /// What must be made of the 3D scenes.
    OpenScenes,
    /// What is new in the app.
    OpenUpdates,
    /// Of this panel with nodes.
    Nodes(Panel, NodesRequest),
    /// The round menu, with the tools of this panel.
    OpenTools(Panel),
    /// Move, scale or turn what is picked with the pointer, until he clicks.
    Transform(Operation),
    /// Type where a ruler guide is.
    EditGuide(RulerGuideId),
    /// See the layers and cameras from outside, or through the camera again.
    TurnFreeView,
    /// The picture of the comp, wherever he looks from now.
    LookThroughCamera,
    /// Look straight at the layers in space from a side.
    LookFrom(Side),
    /// The camera goes to where he looks from.
    CameraHere,
    /// Type a speed or a place in the film, in the row with the time of a clip.
    TypeTime(LayerId, crate::OnTime),
    /// Which value of the picked layers gets a keyframe.
    OpenKeyMenu,
    /// How the light of the comp is shown on a screen.
    PickColorView,
    /// What is picked in the timeline follows the pointer until a click.
    MoveWithPointer,
    /// The same with copies of the picked clips.
    CopyWithPointer,
    /// Picked keyframes are spread out from the playhead or drawn towards it.
    ScaleKeys,
    SearchValues,
    /// The search field of Media.
    SearchMedia,
    GoToMarker,
    MarkerColors,
    TrackColors,
}

/// Where the viewer looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zoom {
    /// The whole comp, also when the panel changes size.
    Comp,
    /// The comp and every layer outside it.
    All,
    /// The picked layers, the comp when there are none.
    Picked,
    /// 100 = a pixel for every pixel on the screen, around the pointer.
    Percent(f32),
}

/// The project and what is picked in it. No window, no graphics card: every action can be tested with this alone.
#[derive(Default)]
pub struct App {
    pub store: Store,
    pub session: Session,
    pub requests: Vec<ViewRequest>,
    /// For whoever has the window's file dialogs.
    pub file_requests: Vec<FileRequest>,
    /// The window shows them and takes them away.
    pub notices: Vec<Notice>,
    /// Something wrong that is still so. It stands on the screen until it is right again. A label.
    pub warning: Option<&'static str>,
    /// Why the app has not closed though he asked it to. The window asks him what to do.
    pub stays: Option<WhyStay>,
    /// Another project is to take the place of one without a file. The window asks him whether to save it.
    pub asks_to_save: bool,
    /// What he has chosen in the settings window.
    pub preferences: Preferences,
    /// What an AI works on for him now, in his words.
    pub ai_works_on: Option<Arc<str>>,
    pub export: ExportDesk,
    /// The films of Render.
    pub films: Films,
    /// What the folders of the films hold already.
    pub taken: Taken,
    /// The list of films. Ask [`App::planned`].
    pub(crate) plans: RefCell<Plans>,
    /// The reflections of the flare he works with.
    pub(crate) flares: RefCell<crate::drawing::FlareSeen>,
    /// The time where he is, for a date in the name of a film. The window keeps it right.
    pub clock: app_project::graph::Clock,
    /// The values that get the folder he chooses now.
    pub(crate) folder_for: FolderFor,
    /// New versions of the app itself.
    pub updates: app_update::Updates,
    /// The window keeps this right.
    pub layout: LayoutFacts,
    /// The panel under the pointer: keys and tools are for that one. Set it with [`App::enter_panel`].
    pub panel: Option<Panel>,
    /// A new number each time a key goes down, `None` when none is held. Steps made while it is held become one.
    pub held_key: Option<u64>,
    /// The number after a name in a search: `blur 80`. For the command that is run next, and for no other.
    pub typed_number: Option<f64>,
    /// The project with something in it that he only looks at: the effect his search is on. Ask [`App::seen_project`].
    pub tried: Option<Arc<app_project::Project>>,
    /// What Copy took. The clipboard of the timeline.
    pub copied_clips: Option<CopiedClips>,
    /// The keyframes he copied, when they were copied last. Ctrl+V is for them then.
    pub copied_keys: Option<CopiedKeys>,
    /// The effects he copied last, for other layers.
    pub copied_effects: Option<CopiedEffects>,
    /// The easing he copied, one for each way between two keys.
    pub copied_eases: Vec<Vec<Ease>>,
    /// For the clipboard of the computer: the names of what he copied. Without words there Ctrl+V never comes to the app.
    pub copied_names: Option<String>,
    /// His own quick searches for values. They belong to no project.
    pub searches: Vec<SavedSearch>,
    /// Runs the code he writes on values (`app_expr`).
    pub expressions: Option<Arc<dyn Expressions + Send + Sync>>,
    /// The same without the fonts. Set it with [`App::run_expressions`].
    runner: Option<Arc<dyn Expressions + Send + Sync>>,
    /// The one set of fonts, for the picture, the panels and the commands.
    pub fonts: Arc<Fonts>,
    /// The colours he keeps. Not in the project, so undo does not touch it.
    pub shelf: Shelf,
    /// What he uses in each panel, for the search.
    pub habits: Habits,
    /// The groups he keeps for all his projects.
    pub library: Library,
    /// Where it is on the disk. The window keeps this right.
    pub library_folder: Option<PathBuf>,
    /// Ask [`App::is_locked_thing`]: what is linked in this project, worked out once for each change.
    locked_things: RefCell<(Option<Arc<app_project::Project>>, BTreeSet<Thing>)>,
    /// The one way to the files on his disks.
    pub files: AppFiles,
    /// The window where files are chosen.
    pub browse: Browse,
    /// The way to the 3D program.
    pub scenes: Scenes,
    /// What is cut out of films.
    pub cutouts: Cutouts,
    /// What is followed through films.
    pub traces: Traces,
    /// The way to what finds out how a film was filmed.
    pub surveys: Surveys,
    /// Films he has found again, while the others that are missing are looked for beside them.
    pub(crate) relinking: std::collections::VecDeque<crate::arrivals::Relinking>,
    /// The project whose files are watched.
    pub(crate) watched: Option<Arc<app_project::Project>>,
    pub(crate) boxes: RefCell<Boxes>,
    /// The shapes of strokes that were asked for, for as long as the strokes are there.
    pub(crate) stroke_shapes: RefCell<app_paint::StrokeShapes>,
    /// The values that others follow, and the project they were found in.
    pub(crate) leaders: RefCell<(Option<u64>, BTreeSet<Address>)>,
    pub(crate) wired: RefCell<WiredValues>,
    /// What values are, until something changes.
    memory: RefCell<Option<(MemoryOf, Memory)>>,
}

/// The project and the runner a memory is good for.
type MemoryOf = (StoreId, u64, Option<usize>);

/// The other values that are one thing to him with this one, where a layer stands in space.
pub(crate) fn depth_of(param: &str) -> &'static [&'static str] {
    match param {
        "rotation" => &["rotation_x", "rotation_y"],
        "position" => &["position_z"],
        "scale" => &["scale_z"],
        "anchor" => &["anchor_z"],
        _ => &[],
    }
}

impl App {
    pub fn comp(&self) -> Option<&Arc<Comp>> {
        self.store.project().comp(self.session.comp?)
    }

    /// The picked layers that are there, from the bottom up.
    pub fn selected(&self) -> Vec<&Arc<Layer>> {
        let Some(comp) = self.comp() else { return Vec::new() };
        comp.draw_order().into_iter().filter(|l| self.session.picked.contains(&l.id)).collect()
    }

    /// What an action works on: every picked layer that is not on a locked track. The ONE place this rule is.
    pub fn targets(&self) -> Vec<LayerId> {
        let Some(comp) = self.comp() else { return Vec::new() };
        if self.is_locked_comp(comp.id) {
            return Vec::new();
        }
        let locked: BTreeSet<_> = comp.tracks.iter().filter(|t| t.locked).map(|t| t.id).collect();
        self.selected().iter().filter(|l| !locked.contains(&l.track)).map(|l| l.id).collect()
    }

    /// Whether this one is among the targets. It costs nothing, however many are picked.
    pub fn is_target(&self, layer: LayerId) -> bool {
        let there = self.comp().and_then(|comp| Some((comp, comp.layer(layer)?)));
        self.session.picked.contains(&layer)
            && there.is_some_and(|(comp, layer)| !comp.is_locked(layer) && !self.is_locked_comp(comp.id))
    }

    /// The addresses of one value on every target that has it.
    pub fn target_values(&self, param: &str) -> Vec<Address> {
        let all = self.targets().into_iter().map(|layer| Address::layer(layer, param));
        all.filter(|a| self.store.project().prop(a).is_some()).collect()
    }

    /// The same with its depth, where the layer stands in space: the position is one thing to him, and so is how a layer
    /// is turned.
    pub fn whole_values(&self, param: &str) -> Vec<Address> {
        let project = self.store.project();
        let parts = depth_of(param);
        let mut all = self.target_values(param);
        for layer in self.targets().into_iter().filter(|_| !parts.is_empty()) {
            let rows = project.rows(Thing::Layer(layer));
            let deep = parts.iter().filter(|p| rows.iter().any(|r| r.key == **p));
            all.extend(deep.map(|p| Address::layer(layer, p)));
        }
        all
    }

    /// The picked parts of one kind that an action works on: on every target, and in masks.
    pub fn target_parts(&self, family: Family) -> Vec<&Item> {
        let (project, targets) = (self.store.project(), self.targets());
        let is_open = |id: ItemId| match project.holder(id) {
            Some(Thing::Layer(layer)) => targets.contains(&layer),
            Some(_) => true,
            None => false,
        };
        let items = self.session.parts.iter().filter(|id| is_open(**id)).filter_map(|id| {
            let (found, item) = project.items(project.holder(*id)?)?.get(*id)?;
            (found == family).then_some(item)
        });
        items.collect()
    }

    /// The same value on every target, for a change made to `at`: a field, a drag, a paste. For an effect that is the
    /// same effect on the others: the second blur here is the second blur there. `at` itself is always among them,
    /// also when its layer is not picked.
    pub fn same_value(&self, at: &Address) -> Vec<Address> {
        let mut owners = self.same_owner(at);
        owners.extend(self.shapes_with(at).into_iter().filter(|o| !owners.contains(o)).collect::<Vec<_>>());
        let all = owners.into_iter().map(|owner| Address { owner, param: at.param.clone() });
        all.filter(|a| a == at || self.store.project().prop_or_new(a).is_some()).collect()
    }

    /// It is as his library has it, or lies in something that is. This is asked for every clip in every picture.
    pub fn is_locked_thing(&self, thing: Thing) -> bool {
        let project = self.store.project();
        let mut known = self.locked_things.borrow_mut();
        if known.0.as_ref().is_none_or(|p| !Arc::ptr_eq(p, project)) {
            *known = (Some(Arc::clone(project)), project.linked());
        }
        known.1.contains(&thing)
    }

    /// This comp is as his library has it, or lies in one that is.
    pub fn is_locked_comp(&self, comp: CompId) -> bool {
        self.is_locked_thing(Thing::Comp(comp))
    }

    /// Is it in such a comp?
    pub fn is_linked_comp(&self, thing: Thing) -> bool {
        self.store.project().comp_of(thing).is_some_and(|c| self.is_locked_comp(c.id))
    }

    /// Is it on a layer of a track he has locked, or in a comp that is linked?
    pub fn is_locked(&self, thing: Thing) -> bool {
        if self.is_linked_comp(thing) {
            return true;
        }
        let project = self.store.project();
        let layer = match thing {
            Thing::Item(id) => project.holder(id),
            other => Some(other),
        };
        // What is in a mask is locked when all the layers that use it are.
        if let (Some(Thing::Mask(mask)), Some(comp)) = (layer, project.comp_of(thing)) {
            let uses = |l: &&Arc<Layer>| l.items.of(Family::Effect).iter().any(|e| self.mask_of(e.id) == Some(mask));
            let mut users = comp.layers().filter(uses).peekable();
            return users.peek().is_some() && users.all(|l| comp.is_locked(l));
        }
        let (Some(Thing::Layer(id)), Some(comp)) = (layer, project.comp_of(thing)) else { return false };
        comp.layer(id).is_some_and(|l| comp.is_locked(l))
    }

    fn same_owner(&self, at: &Address) -> Vec<Thing> {
        let project = self.store.project();
        let (layer, part) = match at.owner {
            Thing::Layer(layer) => (layer, None),
            Thing::Item(id) => match project.holder(id) {
                Some(Thing::Layer(layer)) => (layer, project.items(Thing::Layer(layer)).and_then(|i| i.get(id))),
                Some(Thing::Graph(graph)) => return self.same_nodes(graph, id).into_iter().map(Thing::Item).collect(),
                Some(Thing::Mask(_)) => return self.same_as_cutout(id, at.param.as_str()),
                _ => return vec![at.owner],
            },
            _ => return vec![at.owner],
        };
        let targets = self.targets();
        if !targets.contains(&layer) {
            return vec![at.owner];
        }
        let owner_on = |other: LayerId| match part {
            None => Some(Thing::Layer(other)),
            Some((family, item)) => {
                let place = same_kind(project.layer(layer)?, family, item).position(|i| i.id == item.id)?;
                same_kind(project.layer(other)?, family, item).nth(place).map(|i| Thing::Item(i.id))
            }
        };
        targets.into_iter().filter_map(owner_on).collect()
    }

    /// A cutout that is all there is in its mask is a value of the effect to him, so it follows the same effect on the
    /// other picked layers. Each keeps its own film, and what is painted on it.
    fn same_as_cutout(&self, cutout: ItemId, param: &str) -> Vec<Thing> {
        let project = self.store.project();
        let on = |layer: LayerId| project.items(Thing::Layer(layer)).map_or(&[][..], |i| i.of(Family::Effect));
        let is_own = |e: &&Item| project.cutout_of(e).is_some_and(|i| i.id == cutout);
        let own = self.targets().into_iter().flat_map(on).find(is_own);
        let own = own.filter(|_| !["layer", "hints"].contains(&param));
        let mut all = own.map_or_else(Vec::new, |e| self.same_cutouts(e.id));
        if !all.contains(&cutout) {
            all.push(cutout);
        }
        all.into_iter().map(Thing::Item).collect()
    }

    /// Picked shapes are changed as one, all but their points.
    fn shapes_with(&self, at: &Address) -> Vec<Thing> {
        let Thing::Item(id) = at.owner else { return Vec::new() };
        let shapes = self.target_parts(Family::Shape);
        if at.param.as_str() == "path" || !shapes.iter().any(|s| s.id == id) {
            return Vec::new();
        }
        shapes.iter().map(|s| Thing::Item(s.id)).collect()
    }

    /// A picked node, and the others of its kind that are picked with it.
    fn same_nodes(&self, graph: GraphId, node: ItemId) -> Vec<ItemId> {
        let nodes = self.store.project().graph(graph).map_or(&[][..], |g| g.nodes());
        let kind = nodes.iter().find(|n| n.id == node && self.session.parts.contains(&n.id)).map(|n| &n.kind);
        let same = nodes.iter().filter(|n| Some(&n.kind) == kind && self.session.parts.contains(&n.id));
        let same: Vec<_> = same.map(|n| n.id).collect();
        if same.is_empty() { vec![node] } else { same }
    }

    /// The same part on every picked layer: the second blur here is the second blur there. As in [`App::same_value`].
    pub fn same_part(&self, id: ItemId) -> Vec<ItemId> {
        let at = Address::new(Thing::Item(id), "");
        let owners = self.same_owner(&at).into_iter();
        owners.filter_map(|o| if let Thing::Item(id) = o { Some(id) } else { None }).collect()
    }

    /// What runs the code he writes from now on.
    pub fn run_expressions(&mut self, runner: Arc<dyn Expressions + Send + Sync>) {
        self.runner = Some(runner);
        self.use_fonts(Arc::clone(&self.fonts));
    }

    /// Other fonts from now on, also for code that asks how wide a text is.
    pub fn use_fonts(&mut self, fonts: Arc<Fonts>) {
        self.fonts = Arc::clone(&fonts);
        if let Some(runner) = self.runner.clone() {
            self.expressions = Some(Arc::new(Measuring { runner, fonts }));
            self.store.run_expressions(Runner(self.expressions.clone()));
        }
        self.memory.take();
    }

    /// What is known now, for one more look at the same project.
    fn memory(&self) -> Memory {
        let runner = self.expressions.as_ref().map(|e| Arc::as_ptr(e).cast::<()>() as usize);
        let of = (self.store.id(), self.store.revision(), runner);
        let mut kept = self.memory.borrow_mut();
        match &*kept {
            Some((known, memory)) if *known == of => memory.clone(),
            _ => kept.insert((of, Memory::default())).1.clone(),
        }
    }

    /// What values are now. For fields and everything else on screen.
    pub fn eval(&self) -> Eval<'_> {
        let eval = Eval::new(self.store.project()).remembering(&self.memory());
        match &self.expressions {
            Some(runner) => eval.with_expressions(runner.as_ref()),
            None => eval,
        }
    }

    pub fn now(&self) -> Option<Moment> {
        Some(Moment::new(self.session.comp?, self.session.frame))
    }

    pub fn place(&self) -> Place {
        Place {
            comp: self.session.comp,
            graph: self.shown_graph().map(|g| g.graph),
            frame: self.session.frame,
            picked: self.session.picked.clone(),
            solo: self.session.timeline.solo.layers.clone(),
        }
    }

    pub fn pick(&mut self, layers: impl IntoIterator<Item = LayerId>) {
        self.session.picked = layers.into_iter().collect();
        self.session.active = self.session.picked.last().copied();
        self.pick_effects([]);
        self.session.view.picked_guide = None;
        self.session.points.clear();
        self.session.keys.clear();
        self.session.timeline.markers.clear();
        self.session.timeline.tracks.clear();
        self.session.timeline.gaps.clear();
        self.session.timeline.times.clear();
    }

    /// The effect of the active layer that Properties shows, `None` for its Transform.
    pub fn shown_effect(&self) -> Option<ItemId> {
        let layer = self.store.project().layer(self.session.active?)?;
        layer.items.of(Family::Effect).iter().map(|i| i.id).find(|id| self.session.parts.contains(id))
    }

    /// A click on one layer, or beside all of them. `more` = add it to what is picked, or take it out again.
    pub fn pick_one(&mut self, layer: Option<LayerId>, more: bool) {
        let mut picked = if more { std::mem::take(&mut self.session.picked) } else { BTreeSet::new() };
        let taken_out = layer.is_some_and(|l| picked.contains(&l));
        if let Some(layer) = layer {
            if taken_out {
                picked.remove(&layer)
            } else {
                picked.insert(layer)
            };
        }
        let active = layer.filter(|_| !taken_out).or(picked.last().copied());
        self.pick(picked);
        self.session.active = active;
    }

    /// The time the picture is worked out for never goes before 0.
    pub fn go_to(&mut self, frame: Frame) {
        let frame = frame.max(Frame(0));
        if self.session.frame != frame {
            self.session.frame = frame;
            self.store.playhead_moved();
        }
    }
}

pub(crate) fn same_kind<'a>(layer: &'a Layer, family: Family, item: &'a Item) -> impl Iterator<Item = &'a Item> {
    layer.items.of(family).iter().filter(|i| i.kind == item.kind)
}
