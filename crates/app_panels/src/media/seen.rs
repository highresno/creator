//! What is found now. Worked out again only when something it depends on has changed.

use app_commands::{Entry, MediaPlace, MediaSession};
use app_project::{Project, Thing};
use app_ui_kit::{Desk, Ui};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Default)]
pub struct Seen {
    project: Arc<Project>,
    session: MediaSession,
    /// When it was worked out. A file can go missing with nothing else new.
    at: Option<f64>,
    /// Goes up each time it is worked out.
    pub round: u64,
    pub all: Vec<Entry>,
    /// In the order they are shown.
    pub found: Vec<Entry>,
    /// The words he searches for.
    pub words: Vec<String>,
    counts: BTreeMap<MediaPlace, usize>,
}

/// In seconds.
const AGAIN: f64 = 1.0;

impl Seen {
    pub fn look(&mut self, ui: &Ui, desk: &Desk) {
        let (now, app) = (ui.input(|i| i.time), &desk.app);
        let old = self.at.is_none_or(|at| now - at > AGAIN);
        if !old && Arc::ptr_eq(&self.project, app.store.project()) && self.session == app.session.media {
            return;
        }
        (self.project, self.session) = (app.store.project().clone(), app.session.media.clone());
        self.at = Some(now);
        self.round += 1;
        self.all = app.media_entries();
        self.found = app.found_media(&self.all);
        self.words = app_commands::media::split(&self.session.rule.words);
        let search = app.media_search();
        let smart = self.project.smart_bins().map(|s| MediaPlace::SmartBin(s.id));
        let bins = self.project.bins().map(|b| MediaPlace::Bin(b.id));
        let places = MediaPlace::BUILT_IN.into_iter().chain(bins).chain(smart);
        self.counts = places.map(|p| (p, self.all.iter().filter(|e| search.is_in(e, p)).count())).collect();
    }

    pub fn count(&self, place: MediaPlace) -> usize {
        self.counts.get(&place).copied().unwrap_or(0)
    }

    pub fn order(&self) -> Vec<Thing> {
        self.found.iter().map(|e| e.thing).collect()
    }
}
