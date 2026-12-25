//! What lies in the Media panel: the files and the comps of the project, with what the list says about them.

use super::Column;
use crate::App;
use app_labels::{media as words, text};
use app_project::{Comp, CompId, EntryKind, Filing, MediaItem, MediaKind, Project, Thing};
use app_time::Fps;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Entry {
    pub thing: Thing,
    pub kind: EntryKind,
    /// `None` for a comp.
    pub item: Option<Arc<MediaItem>>,
    pub name: String,
    pub size: [u32; 2],
    pub fps: Option<Fps>,
    pub seconds: f64,
    pub filing: Filing,
    /// The comps that show it.
    pub used_in: Vec<CompId>,
    pub missing: bool,
    /// Everything that can be found by typing.
    pub text: String,
}

impl App {
    /// Everything there is, in the order it came.
    pub fn media_entries(&self) -> Vec<Entry> {
        let project = self.store.project();
        let used = used_in(project);
        let used = |thing: Thing| used.get(&thing).map(|c| c.iter().copied().collect()).unwrap_or_default();
        let files = project.media().map(|item| {
            let thing = Thing::Media(item.id);
            Entry {
                thing,
                kind: match item.facts.kind {
                    MediaKind::Video => EntryKind::Video,
                    MediaKind::Image => EntryKind::Image,
                    MediaKind::Audio => EntryKind::Audio,
                },
                item: Some(item.clone()),
                name: app_labels::thing(project, thing),
                size: item.facts.size,
                fps: item.facts.fps,
                seconds: item.facts.seconds,
                filing: item.filing.clone(),
                used_in: used(thing),
                missing: self.files.is_missing(Path::new(&item.path)),
                text: String::new(),
            }
        });
        let comps = project.comps().map(|comp| of_comp(project, comp, used(Thing::Comp(comp.id))));
        let with_text = |entry: Entry| Entry { text: super::search::text_of(project, &entry), ..entry };
        files.chain(comps).map(with_text).collect()
    }
}

fn of_comp(project: &Project, comp: &Comp, used_in: Vec<CompId>) -> Entry {
    let thing = Thing::Comp(comp.id);
    Entry {
        thing,
        kind: EntryKind::Comp,
        item: None,
        name: app_labels::thing(project, thing),
        size: comp.size,
        fps: Some(comp.fps),
        seconds: comp.fps.seconds(comp.range.end - comp.range.start),
        filing: comp.filing.clone(),
        used_in,
        missing: false,
        text: String::new(),
    }
}

/// Would the panel say the same about both? Then nothing has to be worked out again while a layer is dragged.
pub fn same_library(a: &Project, b: &Project) -> bool {
    let same_comp = |a: &Arc<Comp>, b: &Arc<Comp>| {
        let facts = |c: &Comp| (c.id, c.size, c.fps, c.range.start, c.range.end);
        Arc::ptr_eq(a, b)
            || (facts(a) == facts(b)
                && (&a.name, &a.filing) == (&b.name, &b.filing)
                && a.layers().map(|l| l.kind.shows()).eq(b.layers().map(|l| l.kind.shows())))
    };
    a.media().map(Arc::as_ptr).eq(b.media().map(Arc::as_ptr))
        && a.bins().map(Arc::as_ptr).eq(b.bins().map(Arc::as_ptr))
        && a.smart_bins().map(Arc::as_ptr).eq(b.smart_bins().map(Arc::as_ptr))
        && a.comps().count() == b.comps().count()
        && a.comps().zip(b.comps()).all(|(a, b)| same_comp(a, b))
}

fn used_in(project: &Project) -> BTreeMap<Thing, BTreeSet<CompId>> {
    let mut used: BTreeMap<Thing, BTreeSet<CompId>> = BTreeMap::new();
    for (comp, layer) in project.comps().flat_map(|c| c.layers().map(|l| (c.id, l))) {
        if let Some(thing) = layer.kind.shows() {
            used.entry(thing).or_default().insert(comp);
        }
    }
    used
}

impl Entry {
    pub fn source_name(&self) -> &str {
        self.item.as_ref().map_or(&self.name, |i| i.file_name())
    }

    /// The name to show: his, or that of the file.
    pub fn shown_name(&self, of_source: bool) -> &str {
        if of_source { self.source_name() } else { &self.name }
    }

    pub fn size_text(&self) -> String {
        if self.size[0] == 0 { String::new() } else { format!("{}×{}", self.size[0], self.size[1]) }
    }

    pub fn format_text(&self) -> String {
        let Some(item) = &self.item else { return text("media_kind.comp").to_owned() };
        let known = app_labels::get(&format!("media_format.{}", item.about.format));
        known.map_or_else(|| item.about.format.to_uppercase(), |l| l.text.clone())
    }

    /// Files with pictures have a profile. A comp is worked out in the colours everything is mixed in.
    pub fn color_text(&self) -> &'static str {
        match &self.item {
            _ if self.kind == EntryKind::Audio => "",
            Some(item) => profile_label(item.color().0.code),
            None => profile_label("linear"),
        }
    }

    pub fn sound_text(&self) -> String {
        let Some(sound) = self.item.as_ref().and_then(|i| i.about.sound) else { return String::new() };
        let channels = match sound.channels {
            1 => text("sound.mono").to_owned(),
            2 => text("sound.stereo").to_owned(),
            n => format!("{n} {}", text("sound.channels")),
        };
        format!("{} kHz {channels}", f64::from(sound.rate) / 1000.0)
    }

    /// What stands in a column of the list. Pictures and labels are drawn and have no words.
    pub fn cell(&self, column: Column, project: &Project, view: &super::MediaView) -> String {
        match column {
            Column::Label => String::new(),
            Column::Name => self.shown_name(view.source_names).to_owned(),
            Column::Kind => text(&format!("media_kind.{}", self.kind.code())).to_owned(),
            Column::Length => short_time(self.seconds),
            Column::Size => self.size_text(),
            Column::Rate => self.fps.map(words::rate).unwrap_or_default(),
            Column::Format => self.format_text(),
            Column::Color => self.color_text().to_owned(),
            Column::Sound => self.sound_text(),
            Column::Bin => match self.filing.bin.and_then(|b| project.bin(b)) {
                Some(bin) => app_labels::name(&bin.name, None),
                None => text("media_place.no_bin").to_owned(),
            },
            Column::Used if self.used_in.is_empty() => String::new(),
            Column::Used => self.used_in.len().to_string(),
            Column::Bytes => bytes(self.item.as_ref().map_or(0, |i| i.about.bytes)),
            Column::Added => super::date::when(self.filing.added, crate::files::now()),
            Column::File => self.item.as_ref().map(|i| i.path.clone()).unwrap_or_default(),
        }
    }

    /// The line under a small picture.
    pub fn info(&self) -> String {
        let rate = self.fps.map(|f| format!("{} fps", words::rate(f))).unwrap_or_default();
        let parts = match self.kind {
            EntryKind::Audio => [self.format_text(), self.sound_text(), String::new()],
            _ => [self.size_text(), rate, self.format_text()],
        };
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
    }
}

pub fn profile_label(code: &'static str) -> &'static str {
    app_labels::of("color_profile", code)
}

/// `0:07`, `1:02:03`. Nothing for a still picture.
pub fn short_time(seconds: f64) -> String {
    match seconds.round() as u64 {
        0 => String::new(),
        whole => app_time::format_clock(whole),
    }
}

pub fn bytes(bytes: u64) -> String {
    match bytes as f64 / 1e6 {
        _ if bytes == 0 => String::new(),
        mb if mb >= 1000.0 => format!("{:.1} GB", mb / 1000.0),
        mb if mb >= 1.0 => format!("{} MB", mb.round()),
        mb => format!("{} KB", (mb * 1000.0).round().max(1.0)),
    }
}
