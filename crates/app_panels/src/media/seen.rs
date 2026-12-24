//! What is found now. Worked out again only when something it depends on has changed: he may have thousands of files.

use app_commands::media::{Column, Offered, same_library};
use app_commands::{App, Entry, MediaPlace};
use app_project::{Project, Rule, Thing};
use app_ui_kit::{Desk, Ui};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Default)]
pub struct Seen {
    project: Arc<Project>,
    disk: u64,
    /// When it was worked out: "Recent" and "Just now" do not last.
    at: Option<f64>,
    asked: Option<Asked>,
    /// Goes up each time something else is found.
    pub round: u64,
    pub all: Vec<Entry>,
    /// In the order they are shown.
    pub found: Vec<Entry>,
    /// The words he searches for.
    pub words: Vec<String>,
    counts: BTreeMap<MediaPlace, usize>,
    offers: Option<(u64, Vec<(Offered, usize)>)>,
}

/// All of what he does that decides what is found, and in which order.
#[derive(PartialEq)]
struct Asked {
    rule: Rule,
    places: Vec<MediaPlace>,
    sort: (Column, bool, bool),
}

/// In seconds.
const AGAIN: f64 = 60.0;

impl Seen {
    pub fn look(&mut self, ui: &Ui, desk: &Desk) {
        let (now, app) = (ui.input(|i| i.time), &desk.app);
        let (project, view) = (app.store.project(), &app.session.media.view);
        let same = Arc::ptr_eq(&self.project, project) || same_library(&self.project, project);
        let old = self.at.is_none_or(|at| now - at > AGAIN) || self.disk != app.files.disk_round() || !same;
        self.project = project.clone();
        if old {
            (self.at, self.disk) = (Some(now), app.files.disk_round());
            self.all = app.media_entries();
            self.count_all(app);
        }
        let asked = Asked {
            rule: app.session.media.rule.clone(),
            places: app.media_places(),
            sort: (view.sort, view.down, view.sorted_by_source),
        };
        if !old && self.asked.as_ref() == Some(&asked) {
            return;
        }
        self.round += 1;
        self.found = app.found_media(&self.all);
        self.words = app_commands::media::split(&asked.rule.words);
        self.asked = Some(asked);
    }

    fn count_all(&mut self, app: &App) {
        let (project, search) = (app.store.project(), app.media_search());
        let smart = project.smart_bins().map(|s| MediaPlace::SmartBin(s.id));
        let places = MediaPlace::BUILT_IN.into_iter().chain(smart);
        self.counts = places.map(|p| (p, self.all.iter().filter(|e| search.is_in(e, p)).count())).collect();
        // What lies in a bin lies in those around it too.
        let mut own = BTreeMap::new();
        for bin in self.all.iter().filter_map(|e| e.filing.bin) {
            *own.entry(bin).or_insert(0) += 1;
        }
        for (bin, count) in own {
            for outer in project.bin_path(bin) {
                *self.counts.entry(MediaPlace::Bin(outer.id)).or_insert(0) += count;
            }
        }
    }

    pub fn count(&self, place: MediaPlace) -> usize {
        self.counts.get(&place).copied().unwrap_or(0)
    }

    pub fn order(&self) -> Vec<Thing> {
        self.found.iter().map(|e| e.thing).collect()
    }

    /// What the search field offers for what stands in it.
    pub fn offers(&mut self, app: &App) -> Vec<(Offered, usize)> {
        if self.offers.as_ref().is_none_or(|(round, _)| *round != self.round) {
            self.offers = Some((self.round, app.media_offers(&self.all)));
        }
        self.offers.as_ref().map(|(_, offers)| offers.clone()).unwrap_or_default()
    }
}
