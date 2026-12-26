//! The Media panel without its window: what lies in it, what is picked, and where he looks.

mod date;
mod entry;
mod offers;
mod search;
mod view;

pub use crate::files::now;
pub use date::when;
pub use entry::{Entry, bytes, profile_label, same_library, short_time};
pub use offers::Offered;
pub use search::{Search, places_of, plain, split};
pub use view::{Column, MediaView};

use crate::App;
use app_project::{BinId, Filter, Project, Rule, SmartBin, SmartBinId, Thing};
use search::RECENT;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Where in the media he looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaPlace {
    All,
    NoBin,
    Recent,
    Favorites,
    Unused,
    Missing,
    Bin(BinId),
    SmartBin(SmartBinId),
}

impl MediaPlace {
    /// The ones that are there without him making them.
    pub const BUILT_IN: [Self; 6] =
        [Self::All, Self::NoBin, Self::Recent, Self::Favorites, Self::Unused, Self::Missing];

    /// The same place as a filter, so a search there can be saved.
    pub fn filter(self) -> Option<Filter> {
        Some(match self {
            Self::NoBin => Filter::NoBin,
            Self::Recent => Filter::AddedWithin(RECENT),
            Self::Favorites => Filter::Favorite,
            Self::Unused => Filter::Used(false),
            Self::Missing => Filter::Missing,
            Self::Bin(bin) => Filter::Bin(bin),
            Self::All | Self::SmartBin(_) => return None,
        })
    }

    /// What it is in the project, when he made it.
    pub fn thing(self) -> Option<Thing> {
        match self {
            Self::Bin(id) => Some(Thing::Bin(id)),
            Self::SmartBin(id) => Some(Thing::SmartBin(id)),
            _ => None,
        }
    }

    /// Code name of the ones that are always there.
    pub fn code(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::NoBin => "no_bin",
            Self::Recent => "recent",
            Self::Favorites => "favorites",
            Self::Unused => "unused",
            Self::Missing => "missing",
            Self::Bin(_) => "bin",
            Self::SmartBin(_) => "smart_bin",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaSession {
    /// Files and comps. May hold some that are gone; ask [`App::picked_media`].
    pub picked: BTreeSet<Thing>,
    /// The one he picked last: Shift goes on from here.
    pub anchor: Option<Thing>,
    /// Nothing = everything. May hold bins that are gone; ask [`App::media_places`].
    pub places: Vec<MediaPlace>,
    /// What stands in the search field.
    pub rule: Rule,
    /// The smart bin whose rule was put there, and what it said then.
    loaded: Option<(SmartBinId, Rule)>,
    /// He picked a bin last and not media: X and F2 are about the bins.
    pub bins_last: bool,
    /// Bins that show what is in them.
    pub open_bins: BTreeSet<BinId>,
    pub view: MediaView,
    /// The panel scrolls to this one.
    pub reveal: Option<Thing>,
}

impl MediaSession {
    pub fn pick(&mut self, things: impl IntoIterator<Item = Thing>) {
        self.picked = things.into_iter().collect();
        self.anchor = self.picked.first().copied();
        self.reveal = self.anchor;
        self.bins_last = false;
    }

    fn load(&mut self, smart: Option<&SmartBin>) {
        self.rule = smart.map(|s| s.rule.clone()).unwrap_or_default();
        self.loaded = smart.map(|s| (s.id, s.rule.clone()));
    }
}

/// How a click picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Only,
    /// Ctrl: in or out.
    Toggle,
    /// Shift: from the last one to here. With Ctrl too, what was picked stays.
    UpTo {
        keep: bool,
    },
}

impl App {
    /// The picked files and comps that he sees now, as they came. What a search or another bin hides is let be.
    pub fn picked_media(&self) -> Vec<Thing> {
        let (project, picked) = (self.store.project(), &self.session.media.picked);
        if picked.is_empty() {
            return Vec::new();
        }
        let is_all_shown = self.session.media.rule.is_empty() && self.media_places() == [MediaPlace::All];
        let found = if is_all_shown { BTreeSet::new() } else { self.shown_media() };
        let is_seen = |t: &Thing| project.filing(*t).is_some() && (is_all_shown || found.contains(t));
        picked.iter().copied().filter(is_seen).collect()
    }

    /// All that the panel shows now, also what he has to scroll to.
    pub fn shown_media(&self) -> BTreeSet<Thing> {
        let (entries, search, places) = (self.media_entries(), self.media_search(), self.media_places());
        let is_found = |e: &&Entry| self.is_media_found(&search, e, &places, &self.session.media.rule);
        entries.iter().filter(is_found).map(|e| e.thing).collect()
    }

    /// Picks all that is shown and nothing else. The panel stays where he has scrolled to.
    pub fn pick_all_media(&mut self) {
        let order: Vec<Thing> = self.found_media(&self.media_entries()).iter().map(|e| e.thing).collect();
        let media = &mut self.session.media;
        media.anchor = media.anchor.filter(|a| order.contains(a)).or(order.first().copied());
        media.picked = order.into_iter().collect();
        media.bins_last = false;
    }

    /// These files, comps or bins from the top of the panel down. Those that are not on screen come last.
    pub fn as_shown(&self, mut things: Vec<Thing>) -> Vec<Thing> {
        if things.len() < 2 {
            return things;
        }
        let project = self.store.project();
        let order: Vec<Thing> = if things.iter().any(|t| matches!(t, Thing::Bin(_) | Thing::SmartBin(_))) {
            let mut order = Vec::new();
            bins_down(project, None, &mut order);
            order.extend(project.smart_bins().map(|s| Thing::SmartBin(s.id)));
            order
        } else {
            self.found_media(&self.media_entries()).iter().map(|e| e.thing).collect()
        };
        let place: BTreeMap<Thing, usize> = order.into_iter().enumerate().map(|(n, t)| (t, n)).collect();
        things.sort_by_key(|t| place.get(t).copied().unwrap_or(usize::MAX));
        things
    }

    /// Where he looks now. Never empty.
    pub fn media_places(&self) -> Vec<MediaPlace> {
        let project = self.store.project();
        let there = |place: &MediaPlace| match place {
            MediaPlace::Bin(id) => project.bin(*id).is_some(),
            MediaPlace::SmartBin(id) => project.smart_bin(*id).is_some(),
            _ => true,
        };
        let places: Vec<_> = self.session.media.places.iter().copied().filter(there).collect();
        if places.is_empty() { vec![MediaPlace::All] } else { places }
    }

    /// The bins and smart bins he picked in the side column.
    pub fn picked_bins(&self) -> Vec<Thing> {
        self.media_places().into_iter().filter_map(MediaPlace::thing).collect()
    }

    /// The smart bin whose rule stands in the search field: when it is the only place picked.
    pub fn searched_smart_bin(&self) -> Option<&Arc<SmartBin>> {
        match self.media_places().as_slice() {
            [MediaPlace::SmartBin(id)] => self.store.project().smart_bin(*id),
            _ => None,
        }
    }

    /// Is there something in the field that a smart bin does not say already?
    pub fn is_search_new(&self) -> bool {
        let rule = &self.session.media.rule;
        self.searched_smart_bin().map_or(!rule.is_empty(), |s| !same(&s.rule, rule))
    }

    /// Empties the field, or puts the rule of the smart bin back.
    pub fn clear_media_search(&mut self) {
        let smart = self.searched_smart_bin().cloned();
        self.session.media.load(smart.as_deref());
    }

    /// Goes to a place. `more` = Ctrl: several at once show all that is in any of them.
    pub fn pick_place(&mut self, place: MediaPlace, more: bool) {
        let mut places = if more { self.media_places() } else { vec![place] };
        if more {
            match places.iter().position(|p| *p == place) {
                Some(at) if places.len() > 1 => _ = places.remove(at),
                Some(_) => {}
                None => places.push(place),
            }
        }
        let media = &mut self.session.media;
        (media.places, media.bins_last) = (places, true);
        if !more && matches!(place, MediaPlace::Bin(_) | MediaPlace::NoBin) {
            // The place he picked last wins over one that stands in the field.
            media.rule.filters.retain(|f| f.field() != Filter::NoBin.field());
        }
        self.look_after_search();
    }

    /// Keeps the field in step with the picked smart bin: also after undo, and when it is deleted.
    pub(crate) fn look_after_search(&mut self) {
        let smart = self.searched_smart_bin().cloned();
        let loaded = self.session.media.loaded.as_ref();
        match (&smart, loaded) {
            (Some(s), Some((id, rule))) if s.id == *id && s.rule == *rule => {}
            (None, None) => {}
            _ => self.session.media.load(smart.as_deref()),
        }
        // A bin that is gone can not be looked for.
        let project = self.store.project();
        let is_there = |f: &Filter| !matches!(f, Filter::Bin(id) if project.bin(*id).is_none());
        self.session.media.rule.filters.retain(is_there);
    }

    /// The place he looks in as filters, so that what is saved finds what is on screen. `None` = filters can not say it.
    pub(crate) fn places_as_filters(&self) -> Option<Vec<Filter>> {
        let places = self.media_places();
        if self.searched_smart_bin().is_some() || places.contains(&MediaPlace::All) {
            return Some(Vec::new());
        }
        let filters: Vec<Filter> = places.into_iter().map(MediaPlace::filter).collect::<Option<_>>()?;
        let field = filters.first()?.field();
        let in_field = &self.session.media.rule.filters;
        let clash = in_field.iter().any(|f| f.field() == field && !filters.contains(f));
        if clash || filters.iter().any(|f| f.field() != field) {
            return None;
        }
        Some(filters.into_iter().filter(|f| !in_field.contains(f)).collect())
    }

    pub fn media_search(&self) -> Search<'_> {
        Search { project: self.store.project(), now: crate::files::now() }
    }

    /// Is it on screen, with this rule in the field and these places picked?
    pub fn is_media_found(&self, search: &Search<'_>, entry: &Entry, places: &[MediaPlace], rule: &Rule) -> bool {
        // The rule of the one smart bin that is picked stands in the field, where it may be changed on trial.
        let on_trial = matches!(places, [MediaPlace::SmartBin(_)]);
        (on_trial || places.iter().any(|p| search.is_in(entry, *p))) && search.fits(entry, rule)
    }

    /// What the panel shows now, sorted.
    pub fn found_media(&self, entries: &[Entry]) -> Vec<Entry> {
        let (search, places, media) = (self.media_search(), self.media_places(), &self.session.media);
        let found = entries.iter().filter(|e| self.is_media_found(&search, e, &places, &media.rule));
        media.view.sort(found.cloned().collect(), self.store.project())
    }

    /// A click on a file or comp. `order` = as they are shown.
    pub fn pick_media(&mut self, thing: Thing, how: Pick, order: &[Thing]) {
        let media = &mut self.session.media;
        media.bins_last = false;
        let at = |t: Thing| order.iter().position(|o| *o == t);
        if let (Pick::UpTo { keep }, Some(from), Some(to)) = (how, media.anchor.and_then(at), at(thing)) {
            if !keep {
                media.picked.clear();
            }
            media.picked.extend(order.get(from.min(to)..=from.max(to)).unwrap_or_default());
            return;
        }
        if how != Pick::Toggle {
            media.picked.clear();
        }
        if !media.picked.remove(&thing) {
            media.picked.insert(thing);
        }
        media.anchor = Some(thing);
    }

    /// Goes to the bin this lies in, with nothing in the way of seeing it.
    pub fn show_in_bin(&mut self, thing: Thing) {
        let project = self.store.project();
        let bin = project.filing(thing).and_then(|f| f.bin);
        let above: Vec<_> =
            bin.map(|b| project.bin_path(b).iter().filter_map(|b| b.parent).collect()).unwrap_or_default();
        let media = &mut self.session.media;
        media.load(None);
        media.places = vec![bin.map_or(MediaPlace::NoBin, MediaPlace::Bin)];
        media.open_bins.extend(above);
        media.reveal = Some(thing);
        media.bins_last = false;
    }
}

fn bins_down(project: &Project, parent: Option<BinId>, out: &mut Vec<Thing>) {
    for bin in project.bins().filter(|b| b.parent == parent) {
        out.push(Thing::Bin(bin.id));
        bins_down(project, Some(bin.id), out);
    }
}

fn same(a: &Rule, b: &Rule) -> bool {
    let has_all = |a: &Rule, b: &Rule| a.filters.iter().all(|f| b.filters.contains(f));
    split(&a.words) == split(&b.words) && has_all(a, b) && has_all(b, a)
}
