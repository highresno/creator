//! What he keeps for all his projects: comps, nodes, groups and workflows. Each is a small project of its own, so its
//! file is read and brought up to date like any other. What is in a project remembers its number here.

use app_expr::to_keys;
use app_project::graph::{AssetLink, kind};
use app_project::{Address, Comp, EditError, Expressions, LayerId, Name, Place, Project, Store, Thing, Value};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Library {
    kept: BTreeMap<Arc<str>, Kept>,
    /// In the order they are listed.
    pub folders: Vec<AssetFolder>,
}

/// A folder in the list, which is only a place to look: it has no folder of its own on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetFolder {
    pub number: Arc<str>,
    pub name: String,
    /// The one it lies in.
    pub inside: Option<Arc<str>>,
}

/// One asset, with everything it is made of. Its files are not in it: it knows where they are.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub project: Arc<Project>,
    pub thing: Thing,
    pub about: About,
}

/// What he has said about it, which is no part of what it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct About {
    pub folder: Option<Arc<str>>,
    pub favorite: bool,
    /// Seconds since 1970. 0 = not known.
    pub added: u64,
    /// All there have been, the newest last.
    pub versions: Vec<Arc<str>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssetKind {
    Comp,
    /// For a layer.
    Effect,
    /// For nodes.
    Group,
    /// A group that makes files.
    Workflow,
    /// Everything in Render, from what goes in to the files.
    Setup,
}

impl AssetKind {
    pub const ALL: [Self; 5] = [Self::Comp, Self::Effect, Self::Group, Self::Workflow, Self::Setup];

    /// Its words are in `app_labels` under `asset_kind.`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Comp => "comp",
            Self::Effect => "effect",
            Self::Group => "group",
            Self::Workflow => "workflow",
            Self::Setup => "setup",
        }
    }

    pub fn of(project: &Project, thing: Thing) -> Option<Self> {
        match thing {
            Thing::Comp(id) => project.comp(id).map(|_| Self::Comp),
            Thing::Graph(id) => project.graph(id).map(|g| match (g.makes_files, g.is_group()) {
                (true, true) => Self::Workflow,
                (true, false) => Self::Setup,
                (false, true) => Self::Group,
                (false, false) => Self::Effect,
            }),
            _ => None,
        }
    }

    /// What is put into it is different each time, so it is always his own.
    pub fn can_be_linked(self) -> bool {
        self != Self::Setup
    }
}

impl Kept {
    /// Another text each time it is kept again. Empty for those from before versions were counted.
    pub fn version(&self) -> Arc<str> {
        self.project.asset_of(self.thing).map(|a| Arc::clone(&a.version)).unwrap_or_default()
    }

    /// Which one a version is, counted from 1.
    pub fn count_of(&self, version: &str) -> Option<usize> {
        self.about.versions.iter().position(|v| **v == *version).map(|n| n + 1)
    }

    /// What ties something in a project to it.
    pub fn link(&self, number: &Arc<str>, linked: bool) -> AssetLink {
        let linked = linked && self.kind().can_be_linked();
        AssetLink { number: Arc::clone(number), linked, version: self.version() }
    }

    pub fn name(&self) -> String {
        app_labels::thing(&self.project, self.thing)
    }

    pub fn kind(&self) -> AssetKind {
        AssetKind::of(&self.project, self.thing).unwrap_or(AssetKind::Comp)
    }

    /// The comp it is, when it is one.
    pub fn comp(&self) -> Option<&Comp> {
        if let Thing::Comp(comp) = self.thing { self.project.comp(comp).map(|c| &**c) } else { None }
    }

    /// The fonts it is written in, by their families.
    pub fn fonts(&self) -> BTreeSet<&str> {
        let layers = self.project.comps().flat_map(|c| c.layers());
        let sets = layers.flat_map(|l| std::iter::once(&l.params).chain(l.items.all().map(|(_, i)| &i.params)));
        let values = sets.flat_map(|set| set.iter()).flat_map(|(_, prop)| prop.values());
        values.filter_map(|v| if let Value::Font(font) = v { Some(font.family.as_str()) } else { None }).collect()
    }

    /// What it makes files as, from the top of the canvas down: the kind of film, and its size when it says so itself.
    pub fn films(&self) -> Vec<(Arc<str>, Option<[u32; 2]>)> {
        let (mut films, mut next, mut seen) = (Vec::new(), vec![self.thing], BTreeSet::new());
        while let Some(Thing::Graph(id)) = next.pop() {
            let Some(graph) = self.project.graph(id).filter(|g| g.makes_files && seen.insert(g.id)) else { continue };
            let mut nodes: Vec<_> = graph.nodes().iter().collect();
            nodes.sort_by(|a, b| graph.place(a.id)[1].total_cmp(&graph.place(b.id)[1]));
            for node in nodes {
                let value = |id, key: &str| self.project.value(&Address::new(Thing::Item(id), key), Frame(0));
                if node.kind.as_str() == kind::ENCODE
                    && let Some(Value::Choice(film)) = value(node.id, "film_kind")
                {
                    let before = |id| graph.links_into(id).map(|l| l.from.node).next();
                    let way = std::iter::successors(before(node.id), |n| before(*n)).take(graph.nodes().len());
                    let sized = way.into_iter().find(|n| graph.is_kind(*n, kind::RESIZE));
                    let size = sized.and_then(|n| value(n, "canvas_size"));
                    let size = if let Some(Value::Pair(size)) = size { Some(size.map(|n| n as u32)) } else { None };
                    films.push((film, size));
                }
                next.extend(self.project.graph_of(node).map(Thing::Graph));
            }
        }
        films
    }

    /// The files it points at.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.project.media().map(|m| m.path.as_str())
    }
}

impl Library {
    /// From a file of his. `None` = nothing in it is an asset.
    pub fn read(project: Arc<Project>, about: About) -> Option<(Arc<str>, Kept)> {
        let (thing, number) = project.assets().map(|(t, link)| (t, Arc::clone(&link.number))).next()?;
        let mut kept = Kept { project, thing, about };
        let now = kept.version();
        if kept.about.versions.last() != Some(&now) {
            kept.about.versions.push(now);
        }
        Some((number, kept))
    }

    pub fn new(kept: impl IntoIterator<Item = (Arc<str>, Kept)>, folders: Vec<AssetFolder>) -> Self {
        Self { kept: kept.into_iter().collect(), folders }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Arc<str>, &Kept)> {
        self.kept.iter()
    }

    pub fn get(&self, number: &str) -> Option<&Kept> {
        self.kept.get(number)
    }

    /// With its number as it is kept.
    pub fn entry(&self, number: &str) -> Option<(&Arc<str>, &Kept)> {
        self.kept.get_key_value(number)
    }

    /// What he says about it.
    pub fn about(&mut self, number: &str) -> Option<&mut About> {
        self.kept.get_mut(number).map(|k| &mut k.about)
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// The newer version of something linked, when there is one.
    pub fn newer(&self, project: &Project, thing: Thing) -> Option<(&Arc<str>, &Kept)> {
        let link = project.asset_of(thing).filter(|a| a.linked)?;
        self.kept.get_key_value(&link.number).filter(|(_, kept)| kept.version() != link.version)
    }

    /// The next version of something that is there, or something new.
    pub fn put(&mut self, number: Arc<str>, mut kept: Kept) {
        if let Some(before) = self.kept.get(&number) {
            let versions = std::mem::take(&mut kept.about.versions);
            let old = before.about.versions.iter().filter(|v| !versions.contains(v)).cloned();
            kept.about = About { versions: old.chain(versions.iter().cloned()).collect(), ..before.about.clone() };
        }
        self.kept.insert(number, kept);
    }

    /// Files were moved on the disk. That is no new version of what points at them.
    pub fn files_moved(&mut self, find: impl Fn(&str) -> Option<String>) {
        for kept in self.kept.values_mut() {
            if kept.files().any(|f| find(f).is_some())
                && let Ok(mut store) = Store::open(Project::clone(&kept.project))
            {
                store.files_moved(&find);
                kept.project = Arc::clone(store.project());
            }
        }
    }

    pub fn remove(&mut self, number: &str) {
        self.kept.remove(number);
    }

    /// A number nothing else has.
    pub fn free_number(&self) -> Arc<str> {
        let is_free = |n: &String| !self.kept.contains_key(n.as_str()) && self.folder(n).is_none();
        let mut numbers = (since()..).map(|n| format!("{n:x}"));
        numbers.find(is_free).unwrap_or_default().into()
    }

    pub fn folder(&self, number: &str) -> Option<&AssetFolder> {
        self.folders.iter().find(|f| *f.number == *number)
    }

    /// The folder, and all that lie in it.
    pub fn folders_in(&self, number: &str) -> Vec<Arc<str>> {
        let mut out: Vec<Arc<str>> = self.folder(number).into_iter().map(|f| Arc::clone(&f.number)).collect();
        let mut next = 0;
        while let Some(one) = out.get(next).cloned() {
            next += 1;
            let inner = self.folders.iter().filter(|f| f.inside.as_ref() == Some(&one));
            let new: Vec<_> = inner.map(|f| Arc::clone(&f.number)).filter(|n| !out.contains(n)).collect();
            out.extend(new);
        }
        out
    }
}

/// Now, in thousandths of a second since 1970.
fn since() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// The version of what is kept now: another one than `before`, whatever his clock says.
pub fn next_version(before: &str) -> Arc<str> {
    let mut versions = (since()..).map(|n| format!("{n:x}"));
    versions.find(|v| v != before).unwrap_or_default().into()
}

/// What an asset is made from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Thing(Thing),
    /// Layers of one comp, which become a comp of their own in the library. The project stays as it is.
    Layers(Vec<LayerId>, Frame),
}

/// Something on its own, as it is kept, with another `name` when he gave it one. What follows something that does not come along moves as it did.
pub fn pack(
    project: &Project,
    source: &Source,
    (number, version): (&Arc<str>, &Arc<str>),
    name: Option<&str>,
    runner: Option<&dyn Expressions>,
) -> Result<Kept, EditError> {
    let mut aside = Store::open(project.clone())?;
    let thing = match source {
        Source::Thing(thing) => *thing,
        Source::Layers(layers, frame) => aside.edit("step.library", Place::default(), |e| {
            let name = Name::next("comp", e.project().comps().map(|c| &c.name));
            Ok(Thing::Comp(e.nest_layers(layers, name, *frame)?.0))
        })?,
    };
    if !aside.project().reaching_out(thing).is_empty() {
        aside.edit("step.library", Place::default(), |e| {
            // It is there to be read, not used, so what is linked in it may change.
            e.unlock(thing);
            e.cut_loose(thing)?;
            for at in e.project().reaching_out(thing) {
                if let Some(runner) = runner {
                    to_keys(e, &at, runner, None)?;
                }
                e.prop(&at)?.expression = None;
            }
            Ok(())
        })?;
    }
    let own = match thing {
        Thing::Comp(id) => aside.project().comp(id).map(|c| c.name.clone()),
        Thing::Graph(id) => aside.project().graph(id).map(|g| g.name.clone()),
        _ => None,
    };
    let own = own.ok_or(EditError::Missing("what is kept"))?;
    let mut store = Store::default();
    let thing = store.edit("step.library", Place::default(), |e| {
        let thing = e.bring(aside.project(), thing)?;
        *e.asset(thing)? = Some(AssetLink { number: Arc::clone(number), linked: false, version: Arc::clone(version) });
        e.set_name(thing, own)?;
        name.map_or(Ok(()), |name| e.rename(thing, name))?;
        Ok(thing)
    })?;
    let about = About { added: (since() / 1000) as u64, versions: vec![Arc::clone(version)], ..About::default() };
    Ok(Kept { project: Arc::clone(store.project()), thing, about })
}
