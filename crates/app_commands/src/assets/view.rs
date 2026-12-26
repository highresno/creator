//! What the Assets panel shows and what is picked in it.

use super::library::Kept;
use crate::{App, Pick};
use app_browse::names::as_read;
use app_labels::find::score_words;
use app_project::Thing;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Where in the library he looks.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetPlace {
    #[default]
    All,
    Favorites,
    Recent,
    /// With all that lie in it.
    Folder(Arc<str>),
}

impl AssetPlace {
    /// The ones that are there without him making them.
    pub const BUILT_IN: [Self; 3] = [Self::All, Self::Favorites, Self::Recent];

    /// Its words are in `app_labels` under `asset_place.`.
    pub fn code(&self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Favorites => "favorites",
            Self::Recent => "recent",
            Self::Folder(_) => "folder",
        }
    }
}

/// How he likes the panel. Kept with the app, never in a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssetsView {
    /// What he takes from the library stays as it is there, until he says otherwise.
    pub linked: bool,
    pub place: AssetPlace,
    pub tile: f32,
    pub side: bool,
    pub side_width: f32,
    pub details: bool,
    pub details_width: f32,
    /// What he used last, the newest first.
    pub recent: Vec<Arc<str>>,
    /// The folder he kept something in last.
    pub save_in: Option<Arc<str>>,
}

/// So many are remembered.
const RECENT: usize = 24;

impl Default for AssetsView {
    fn default() -> Self {
        Self {
            linked: true,
            place: AssetPlace::All,
            tile: 168.0,
            side: true,
            side_width: 200.0,
            details: true,
            details_width: 280.0,
            recent: Vec::new(),
            save_in: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AssetsSession {
    pub view: AssetsView,
    /// May hold some that are gone or not shown; ask [`App::picked_assets`].
    pub picked: BTreeSet<Arc<str>>,
    /// The one he picked last: Shift goes on from here.
    pub anchor: Option<Arc<str>>,
    /// What stands in the search field.
    pub words: String,
    /// Opened with Edit asset: kept again it is the next version, unless he says something else.
    pub edited: BTreeSet<Thing>,
    /// What he deleted last, to be brought back.
    pub(super) deleted: Vec<(Arc<str>, Kept)>,
}

impl App {
    /// The folder he looks in, when it is there.
    pub fn asset_place(&self) -> AssetPlace {
        match &self.session.assets.view.place {
            AssetPlace::Folder(folder) if self.library.folder(folder).is_none() => AssetPlace::All,
            place => place.clone(),
        }
    }

    /// The assets of a place, in the order they stand there: by name, or the last used first.
    pub fn assets_in(&self, place: &AssetPlace) -> Vec<Arc<str>> {
        let recent = &self.session.assets.view.recent;
        if *place == AssetPlace::Recent {
            return recent.iter().filter(|n| self.library.get(n).is_some()).cloned().collect();
        }
        let folders = match place {
            AssetPlace::Folder(folder) => self.library.folders_in(folder),
            _ => Vec::new(),
        };
        let is_there = |kept: &Kept| match place {
            AssetPlace::Favorites => kept.about.favorite,
            AssetPlace::Folder(_) => kept.about.folder.as_ref().is_some_and(|f| folders.contains(f)),
            AssetPlace::All | AssetPlace::Recent => true,
        };
        let all = self.library.iter().filter(|(_, kept)| is_there(kept));
        let mut all: Vec<_> = all.map(|(number, kept)| (kept.name(), Arc::clone(number))).collect();
        all.sort_by(|a, b| as_read(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
        all.into_iter().map(|(_, number)| number).collect()
    }

    /// How well an asset fits what he typed: by its name, its kind and its folder.
    pub fn asset_score(&self, number: &str, typed: &str) -> Option<u32> {
        let kept = self.library.get(number)?;
        let folder = kept.about.folder.as_ref().and_then(|f| self.library.folder(f)).map_or("", |f| &f.name);
        let kind = app_labels::of("asset_kind", kept.kind().code());
        score_words(&kept.name(), &[app_labels::text("editor.assets"), kind, folder], typed)
    }

    /// What the panel shows now, also what he has to scroll to.
    pub fn shown_assets(&self) -> Vec<Arc<str>> {
        let mut all = self.assets_in(&self.asset_place());
        let words = &self.session.assets.words;
        if !words.trim().is_empty() {
            let found = all.into_iter().filter_map(|n| Some((self.asset_score(&n, words)?, n)));
            let mut found: Vec<_> = found.collect();
            found.sort_by_key(|(score, _)| Reverse(*score));
            all = found.into_iter().map(|(_, number)| number).collect();
        }
        all
    }

    /// The picked ones that he sees, as they stand.
    pub fn picked_assets(&self) -> Vec<Arc<str>> {
        let picked = &self.session.assets.picked;
        if picked.is_empty() {
            return Vec::new();
        }
        self.shown_assets().into_iter().filter(|n| picked.contains(n)).collect()
    }

    /// A click on one. `order` = as they stand, for all from the last one to here.
    pub fn pick_asset(&mut self, number: &Arc<str>, how: Pick, order: &[Arc<str>]) {
        let assets = &mut self.session.assets;
        let at = |n: &Arc<str>| order.iter().position(|o| o == n);
        if let (Pick::UpTo { keep }, Some(from), Some(to)) = (how, assets.anchor.as_ref().and_then(at), at(number)) {
            if !keep {
                assets.picked.clear();
            }
            assets.picked.extend(order.get(from.min(to)..=from.max(to)).unwrap_or_default().iter().cloned());
            return;
        }
        if how != Pick::Toggle {
            assets.picked.clear();
        }
        if !assets.picked.remove(number) {
            assets.picked.insert(Arc::clone(number));
        }
        assets.anchor = Some(Arc::clone(number));
    }

    /// He used these: they come first among the recent ones.
    pub(crate) fn used_assets(&mut self, numbers: &[Arc<str>]) {
        let recent = &mut self.session.assets.view.recent;
        recent.retain(|n| !numbers.contains(n));
        recent.splice(0..0, numbers.iter().cloned());
        recent.truncate(RECENT);
    }
}
