//! What the Media panel changes: files, bins and smart bins.

use super::Edit;
use crate::refs::Refs;
use crate::{
    AnyId, Bin, BinId, ClipTime, ColorChoice, CompId, EditError, Filing, Filter, Home, LayerId, LayerKind, MediaId,
    MediaItem, MediaKind, Name, NewMedia, Rule, SceneSource, SmartBin, SmartBinId, Thing, Value, schema,
};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Edit<'_> {
    /// Files that have been looked into, into a bin or beside all of them. `added` is in seconds since 1970.
    pub fn add_files(&mut self, files: Vec<NewMedia>, bin: Option<BinId>, added: u64) -> Vec<MediaId> {
        let mut made = Vec::with_capacity(files.len());
        for file in files {
            let id = self.new_id();
            self.file(id, Home::Project);
            let color = ColorChoice { from_file: file.color_profile, ..ColorChoice::default() };
            let filing = Filing { bin, added, ..Filing::default() };
            let mut item = MediaItem {
                id,
                name: Name::Source,
                path: file.path,
                facts: file.facts,
                about: file.about,
                color,
                filing,
                scene: None,
            };
            item.name = Name::own(item.file_name());
            self.project.media.insert(id, Arc::new(item));
            made.push(id);
        }
        made
    }

    /// Pins folders on his disks in the project, or lets go of them.
    pub fn pin_folders(&mut self, folders: &[String], on: bool) {
        let pins = &mut self.project.pinned_folders;
        pins.retain(|pin| on || !folders.iter().any(|f| **f == **pin));
        for folder in folders.iter().filter(|_| on) {
            if !pins.iter().any(|pin| **pin == **folder) {
                pins.push(folder.as_str().into());
            }
        }
    }

    /// Scenes out of 3D files, as media that layers show like any film. Each is called what the scene is called there.
    pub fn add_scenes(&mut self, scenes: Vec<(NewMedia, SceneSource)>, bin: Option<BinId>, added: u64) -> Vec<MediaId> {
        let (files, sources): (Vec<_>, Vec<_>) = scenes.into_iter().unzip();
        let made = self.add_files(files, bin, added);
        for (id, source) in made.iter().zip(sources) {
            if let Ok(item) = self.media_item(*id) {
                item.name = scene_name(&source);
                item.scene = Some(source);
            }
        }
        made
    }

    /// As `change_file`, with a scene in the place of a file or of another scene.
    pub fn change_scene(
        &mut self,
        id: MediaId,
        (file, source): (NewMedia, SceneSource),
        same: bool,
    ) -> Result<(), EditError> {
        self.change_file(id, file, same)?;
        let item = self.media_item(id)?;
        if !same {
            item.name = scene_name(&source);
        }
        item.scene = Some(source);
        Ok(())
    }

    /// Another file in the place of this one, on every layer that shows it. `same` = it is the same film found
    /// somewhere else: it keeps its name and the profile he picked.
    pub fn change_file(&mut self, id: MediaId, file: NewMedia, same: bool) -> Result<(), EditError> {
        let item = self.media_item(id)?;
        let old = item.facts.clone();
        (item.path, item.facts, item.about) = (file.path, file.facts, file.about);
        item.color.from_file = file.color_profile;
        item.scene = None;
        if !same {
            item.name = Name::own(item.file_name());
            item.color = ColorChoice { from_file: item.color.from_file.take(), ..ColorChoice::default() };
        }
        let new = item.facts.clone();
        if (old.kind, old.size) == (new.kind, new.size) {
            return Ok(());
        }
        let shows = |l: &crate::Layer| l.kind.media() == Some(id);
        let all = self.project.comps().flat_map(|c| c.layers()).filter(|l| shows(l)).map(|l| l.id);
        for layer in all.collect::<Vec<_>>() {
            self.fit_source(layer, LayerKind::of_media(new.kind, id), old.size.map(f64::from))?;
        }
        Ok(())
    }

    /// A layer shows something else from now on. Its place, time, keys and effects stay.
    pub fn change_source(&mut self, id: LayerId, kind: LayerKind) -> Result<(), EditError> {
        let layer = Arc::clone(self.project.layer(id).ok_or(EditError::Missing("the layer"))?);
        let comp = self.project.comp_of(Thing::Layer(id)).ok_or(EditError::Missing("the comp"))?;
        let old = self.project.layer_size(comp, &layer);
        self.fit_source(id, kind, old)
    }

    /// The new kind with the values it has, and the anchor on the same spot of the new picture.
    fn fit_source(&mut self, id: LayerId, kind: LayerKind, old: [f64; 2]) -> Result<(), EditError> {
        let fps = self.project.fps_of(Thing::Layer(id)).ok_or(EditError::Missing("the layer"))?;
        let layer = self.layer(id)?;
        layer.kind = kind;
        if !layer.kind.has_time() {
            layer.source_start = layer.source_time(layer.span.start.0 as f64, fps);
            layer.time = ClipTime::default();
        }
        let known: BTreeSet<_> = schema::layer_params(&layer.kind).map(|s| s.key.to_string()).collect();
        layer.params.keep(|key| known.contains(key));
        let sizes = self.sizes(Thing::Layer(id))?;
        let layer = self.layer(id)?;
        let specs = schema::layer_params(&layer.kind);
        layer.params.add_missing(specs, sizes);
        let part = [0, 1].map(|i| {
            let (old, new) = (old.get(i).copied().unwrap_or(0.0), sizes.layer.get(i).copied().unwrap_or(0.0));
            if old > 0.0 && new > 0.0 { new / old } else { 1.0 }
        });
        if let Some(anchor) = layer.params.get_mut("anchor") {
            let moved = |v: &Value| v.map(|i, n| n * part.get(i).copied().unwrap_or(1.0));
            anchor.values_mut().for_each(|value| *value = moved(value));
        }
        Ok(())
    }

    /// How the colours of a file are read.
    pub fn color(&mut self, id: MediaId) -> Result<&mut ColorChoice, EditError> {
        Ok(&mut self.media_item(id)?.color)
    }

    /// Bin, label and favourite of a file or a comp.
    pub fn filing(&mut self, thing: Thing) -> Result<&mut Filing, EditError> {
        match thing {
            Thing::Media(id) => Ok(&mut self.media_item(id)?.filing),
            Thing::Comp(id) => Ok(&mut self.comp(id)?.filing),
            _ => Err(EditError::Missing("the file or comp")),
        }
    }

    pub fn add_bin(&mut self, parent: Option<BinId>) -> BinId {
        let id = self.new_id();
        let name = Name::next("bin", self.project.bins().map(|b| &b.name));
        self.file(id, Home::Project);
        self.project.bins.insert(id, Arc::new(Bin { id, name, parent }));
        id
    }

    /// The bin that is called what this folder is called. It is made when it is not there.
    pub fn bin_of_folder(&mut self, folder: &str, parent: Option<BinId>) -> Result<BinId, EditError> {
        let there = self.project.bins().find(|b| b.parent == parent && b.name.is_called(folder)).map(|b| b.id);
        if let Some(there) = there {
            return Ok(there);
        }
        let made = self.add_bin(parent);
        self.bin(made)?.name = Name::own(folder);
        Ok(made)
    }

    pub(super) fn bin(&mut self, id: BinId) -> Result<&mut Bin, EditError> {
        self.project.bins.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the bin"))
    }

    /// Into another bin, or out of all of them. Never into itself.
    pub fn move_bin(&mut self, id: BinId, parent: Option<BinId>) -> Result<(), EditError> {
        if parent.is_some_and(|p| self.project.is_in_bin(p, id)) {
            return Err(EditError::BadValue("a bin can not lie in itself".to_owned()));
        }
        self.bin(id)?.parent = parent;
        Ok(())
    }

    /// It is called what its rule says until he gives it a name.
    pub fn add_smart_bin(&mut self, rule: Rule) -> SmartBinId {
        let id = self.new_id();
        self.file(id, Home::Project);
        self.project.smart_bins.insert(id, Arc::new(SmartBin { id, name: Name::Source, rule }));
        id
    }

    pub fn smart_bin(&mut self, id: SmartBinId) -> Result<&mut SmartBin, EditError> {
        self.project.smart_bins.get_mut(&id).map(Arc::make_mut).ok_or(EditError::Missing("the smart bin"))
    }

    /// Takes files and comps out of the project, with every layer that shows them.
    pub fn remove_with_layers(&mut self, things: &[Thing], frame: Frame) -> Result<(), EditError> {
        let mut going: Vec<Thing> = self.project.layers_showing(things).into_iter().map(Thing::Layer).collect();
        going.extend(things);
        self.remove(&going, frame)
    }

    /// What lies in bins that go moves up to the nearest one that stays, and so do the filters that name them.
    pub(super) fn empty_bins(&mut self, going: &BTreeSet<Thing>) -> Result<(), EditError> {
        if !going.iter().any(|t| matches!(t, Thing::Bin(_))) {
            return Ok(());
        }
        let before = self.project.clone();
        let goes = |id: BinId| going.contains(&Thing::Bin(id));
        let above = |id: BinId| before.bin_path(id).iter().rev().map(|b| b.id).find(|b| !goes(*b));
        for (bin, parent) in before.bins().filter(|b| !goes(b.id)).filter_map(|b| Some((b.id, b.parent?))) {
            if goes(parent) {
                self.bin(bin)?.parent = above(parent);
            }
        }
        let media = before.media().map(|m| Thing::Media(m.id));
        for thing in media.chain(before.comps().map(|c| Thing::Comp(c.id))) {
            if let Some(bin) = before.filing(thing).and_then(|f| f.bin).filter(|b| goes(*b)) {
                self.filing(thing)?.bin = above(bin);
            }
        }
        let named = |f: &Filter| matches!(f, Filter::Bin(b) if goes(*b));
        for smart in before.smart_bins().filter(|s| s.rule.filters.iter().any(named)) {
            for filter in &mut self.smart_bin(smart.id)?.rule.filters {
                if let Filter::Bin(bin) = filter
                    && goes(*bin)
                {
                    *filter = above(*bin).map_or(Filter::NoBin, Filter::Bin);
                }
            }
        }
        Ok(())
    }
}

impl crate::Project {
    /// Can this comp not be put into the other: is it the same, or does it show it, however deep down?
    pub fn holds_comp(&self, comp: CompId, other: CompId) -> bool {
        let (mut seen, mut next) = (BTreeSet::new(), vec![comp]);
        while let Some(id) = next.pop().filter(|_| !seen.contains(&other)) {
            if seen.insert(id) {
                next.extend(self.comp(id).into_iter().flat_map(|c| c.layers()).filter_map(|l| match l.kind {
                    LayerKind::Comp { comp } => Some(comp),
                    _ => None,
                }));
            }
        }
        seen.contains(&other)
    }

    /// The layers, in every comp that stays, that show one of these files or comps.
    pub fn layers_showing(&self, things: &[Thing]) -> Vec<LayerId> {
        let things: BTreeSet<Thing> = things.iter().copied().collect();
        let stay = self.comps().filter(|c| !things.contains(&Thing::Comp(c.id)));
        stay.flat_map(|c| c.layers())
            .filter(|l| l.kind.shows().is_some_and(|t| things.contains(&t)))
            .map(|l| l.id)
            .collect()
    }

    /// How many nodes, effects and other parts use any of these. Those on layers that show them are not counted.
    pub fn parts_using(&self, things: &[Thing]) -> usize {
        let things: BTreeSet<Thing> = things.iter().copied().collect();
        let going: BTreeSet<Thing> = things.iter().flat_map(|t| self.inside(*t)).collect();
        let shows = |holder: &Thing| {
            let Thing::Layer(id) = holder else { return false };
            self.layer(*id).and_then(|l| l.kind.shows()).is_some_and(|t| things.contains(&t))
        };
        let stay = self.holders().into_iter().filter(|h| !going.contains(h) && !shows(h));
        let parts = stay.filter_map(|h| self.items(h)).flat_map(|i| i.all());
        parts.filter(|(_, item)| item.points_at(|t| things.contains(&t))).count()
    }
}

impl LayerKind {
    pub fn of_media(kind: MediaKind, media: MediaId) -> Self {
        match kind {
            MediaKind::Image => Self::Image { media },
            MediaKind::Video => Self::Video { media },
            MediaKind::Audio => Self::Audio { media },
        }
    }
}

/// Bins, smart bins and how files lie in them hang together. Part of `check`.
pub(crate) fn check_library(project: &crate::Project) -> Result<(), EditError> {
    let fault = |what: String| Err(EditError::Broken(what));
    let there = |bin: Option<BinId>| bin.is_none_or(|b| project.bins.contains_key(&b));
    for bin in project.bins.values() {
        let mut seen = BTreeSet::from([bin.id]);
        let mut next = bin.parent;
        while let Some(id) = next {
            if !seen.insert(id) {
                return fault(format!("bin {} lies in itself", bin.id.number()));
            }
            let Some(parent) = project.bins.get(&id) else {
                return fault(format!("bin {} lies in a bin that is not there", bin.id.number()));
            };
            next = parent.parent;
        }
    }
    let filings = project.media.values().map(|m| &m.filing).chain(project.comps.values().map(|c| &c.filing));
    if !filings.map(|f| f.bin).all(there) {
        return fault("a file or comp lies in a bin that is not there".to_owned());
    }
    for filter in project.smart_bins.values().flat_map(|s| &s.rule.filters) {
        match filter {
            Filter::Bin(bin) if !there(Some(*bin)) => {
                return fault("a smart bin asks for a bin that is gone".to_owned());
            }
            Filter::LongerThan(s) | Filter::ShorterThan(s) if !s.is_finite() => {
                return fault("a smart bin asks for no real length".to_owned());
            }
            _ => {}
        }
    }
    Ok(())
}

/// He gave the scene and its camera their names. Which pass it is, the app says in its own words.
fn scene_name(source: &SceneSource) -> Name {
    match &source.camera {
        Some(camera) => Name::own(&format!("{} {camera}", source.scene)),
        None => Name::own(&source.scene),
    }
}
