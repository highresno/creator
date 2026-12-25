//! Finding values of layers in the timeline, and quick searches he keeps. A search says what kind of values it wants
//! (the scale, the radius of a blur), never on which layer: it works on the picked layers, or on all when none is.

use crate::App;
use crate::value_rows::{RowGroup, value_groups};
use app_project::{Address, Family, Layer, LayerId, ParamKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Which value, on any layer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Wanted {
    /// Code name of the group: `section.transform`, `effect.gaussian_blur`.
    pub group: Arc<str>,
    /// `None` = the whole group.
    pub value: Option<ParamKey>,
}

/// One line of the list: the same value on some layers.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub wanted: Wanted,
    /// The second blur of a layer is another line than the first.
    pub nth: usize,
    pub name: String,
    /// What the group is called.
    pub group: String,
    pub at: Vec<Spot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub layer: LayerId,
    pub group: RowGroup,
    pub value: Option<Address>,
}

/// What was open and typed when he kept it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SavedSearch {
    /// `None` = named by what it finds.
    pub name: Option<String>,
    pub wanted: Vec<Wanted>,
    pub typed: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchState {
    /// These layers have nothing of it.
    Missing,
    Closed,
    Open,
}

/// Values with code, and those where it does not work: groups of a search, not of a layer.
const CODE: &str = "section.expression";
const CODE_FAULTS: &str = "section.expression_fault";

impl Found {
    /// It is found because it has code.
    pub fn is_code(&self) -> bool {
        self.has_fault() || *self.wanted.group == *CODE
    }

    /// Its code does not work.
    pub fn has_fault(&self) -> bool {
        *self.wanted.group == *CODE_FAULTS
    }
}

impl SavedSearch {
    /// Do they find the same?
    pub fn is_like(&self, other: &Self) -> bool {
        let all = |s: &Self| s.wanted.iter().cloned().collect::<BTreeSet<_>>();
        let words = |s: &Self| s.typed.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>();
        all(self) == all(other) && words(self) == words(other)
    }

    /// What it finds, in words.
    pub fn text(&self) -> String {
        let typed = (!self.typed.is_empty()).then(|| format!("\u{201c}{}\u{201d}", self.typed));
        self.wanted.iter().map(Wanted::text).chain(typed).collect::<Vec<_>>().join(", ")
    }

    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.text())
    }

    fn is_empty(&self) -> bool {
        self.wanted.is_empty() && self.typed.trim().is_empty()
    }
}

impl Wanted {
    /// In words, on its own: "Transform", "Blur Radius", "Scale".
    pub fn text(&self) -> String {
        let group = app_labels::text(&self.group);
        match &self.value {
            None => group.to_owned(),
            Some(value) => {
                let value = app_labels::text(&format!("param.{}", value.as_str())).to_owned();
                if self.group.starts_with("section.") { value } else { format!("{group} {value}") }
            }
        }
    }
}

/// The code name of a group, the same on every layer.
pub fn group_code(layer: &Layer, group: RowGroup) -> String {
    match group {
        RowGroup::Sound => "section.sound".to_owned(),
        RowGroup::Transform if layer.kind.media().is_some() && layer.spec("position").is_none() => {
            "section.sound".to_owned()
        }
        RowGroup::Transform => "section.transform".to_owned(),
        RowGroup::Own => format!("name.{}", layer.kind.code()),
        RowGroup::Part(id) => {
            layer.items.get(id).map_or_else(String::new, |(family, item)| part_code(family, &item.kind))
        }
    }
}

fn part_code(family: Family, kind: &ParamKey) -> String {
    format!("{}.{}", family.code(), kind.as_str())
}

impl App {
    /// The layers a search is about: the picked ones, else all he sees.
    pub fn searched_layers(&self) -> Vec<Arc<Layer>> {
        let picked: Vec<_> = self.selected().into_iter().cloned().collect();
        if !picked.is_empty() {
            return picked;
        }
        let all = self.comp().map_or_else(Vec::new, |c| c.draw_order().into_iter().cloned().collect());
        all.into_iter().filter(|l| self.is_listed(l.id)).collect()
    }

    /// Every group and value of those layers, in the order Properties shows them. What several layers have is one line.
    pub fn values_to_find(&self) -> Vec<Found> {
        let project = self.store.project();
        let mut groups: Vec<(Found, Vec<Found>)> = Vec::new();
        for layer in self.searched_layers() {
            let mut before: Vec<Arc<str>> = Vec::new();
            for (group, values) in value_groups(project, &layer) {
                let code: Arc<str> = group_code(&layer, group).into();
                let nth = before.iter().filter(|c| **c == code).count();
                before.push(code.clone());
                let place = groups.iter().position(|(g, _)| g.wanted.group == code && g.nth == nth);
                let place = place.unwrap_or_else(|| {
                    let name = app_labels::text(&code).to_owned();
                    let name = if nth == 0 { name } else { format!("{name} {}", nth + 1) };
                    let wanted = Wanted { group: code.clone(), value: None };
                    groups.push((Found { wanted, nth, group: name.clone(), name, at: Vec::new() }, Vec::new()));
                    groups.len() - 1
                });
                let Some((whole, lines)) = groups.get_mut(place) else { continue };
                whole.at.push(Spot { layer: layer.id, group, value: None });
                for at in values {
                    let spot = Spot { layer: layer.id, group, value: Some(at.clone()) };
                    let same = lines.iter_mut().find(|l| l.wanted.value.as_ref() == Some(&at.param));
                    if let Some(line) = same {
                        line.at.push(spot);
                        continue;
                    }
                    let name = project.spec(&at).map(|s| app_labels::value(&s)).unwrap_or_default();
                    let wanted = Wanted { group: code.clone(), value: Some(at.param) };
                    lines.push(Found { wanted, nth, name, group: whole.name.clone(), at: vec![spot] });
                }
            }
        }
        // Sound, transform and what a layer is come before its effects, also when the first layer has none of them.
        groups.sort_by_key(|(g, _)| g.at.first().map(|s| if matches!(s.group, RowGroup::Part(_)) { 1 } else { 0 }));
        let mut out: Vec<_> =
            groups.into_iter().flat_map(|(whole, lines)| std::iter::once(whole).chain(lines)).collect();
        out.extend(self.code_to_find(&out));
        out
    }

    /// All values with code, and all of them where something is wrong: a line for the lot, and one for each value.
    fn code_to_find(&self, all: &[Found]) -> Vec<Found> {
        let (project, eval, now) = (self.store.project(), self.eval(), self.now());
        let of_code =
            |s: &&Spot| s.value.as_ref().and_then(|at| project.prop(at)).is_some_and(|p| p.expression.is_some());
        let coded: Vec<(&Found, &Spot)> =
            all.iter().flat_map(|f| f.at.iter().filter(of_code).map(move |s| (f, s))).collect();
        let is_wrong = |s: &Spot| s.value.as_ref().zip(now).is_some_and(|(at, now)| eval.fault(at, now).is_some());
        let wrong: Vec<_> = coded.iter().copied().filter(|(_, s)| is_wrong(s)).collect();
        let mut out = Vec::new();
        for (code, found) in [(CODE, coded), (CODE_FAULTS, wrong)] {
            if found.is_empty() {
                continue;
            }
            let name = app_labels::text(code).to_owned();
            let line = |value: Option<ParamKey>, nth, name: &str, at| {
                let wanted = Wanted { group: code.into(), value };
                Found { wanted, nth, name: name.to_owned(), group: app_labels::text(code).to_owned(), at }
            };
            out.push(line(None, 0, &name, found.iter().map(|(_, s)| (*s).clone()).collect()));
            // One that is wrong has its line there already.
            let lines = found.iter().filter(|(_, s)| code == CODE_FAULTS || !is_wrong(s));
            out.extend(lines.enumerate().map(|(nth, (value, spot))| {
                line(spot.value.as_ref().map(|at| at.param.clone()), nth, &value.name, vec![(*spot).clone()])
            }));
        }
        out
    }

    pub fn is_found_open(&self, found: &Found) -> bool {
        found.at.iter().all(|s| match &s.value {
            None => self.is_group_open(s.layer, s.group),
            Some(at) => self.is_value_open(s.layer, at),
        })
    }

    /// Opens it on every layer that has it, and picks those layers; closes it when it is open on all of them.
    pub fn toggle_found(&mut self, found: &Found) {
        if self.is_found_open(found) {
            self.close_found(found);
            return;
        }
        self.open_found(found);
        let comp = self.comp();
        let is_open = |l: &LayerId| comp.is_some_and(|c| c.layer(*l).is_some_and(|layer| self.can_pick(c, layer)));
        let layers: BTreeSet<_> = found.at.iter().map(|s| s.layer).filter(is_open).collect();
        if !layers.is_subset(&self.session.picked) {
            let active = self.session.active;
            self.pick(self.session.picked.union(&layers).copied().collect::<Vec<_>>());
            self.session.active = active.or(self.session.active);
        }
    }

    fn open_found(&mut self, found: &Found) {
        for spot in &found.at {
            match &spot.value {
                None => self.open_group(spot.layer, spot.group, true),
                Some(at) => self.open_value(spot.layer, at),
            }
        }
    }

    pub fn close_found(&mut self, found: &Found) {
        for spot in &found.at {
            match &spot.value {
                None => self.close_group(spot.layer, spot.group),
                Some(at) => self.close_value(spot.layer, at),
            }
        }
    }

    /// What is open on all the layers in question, the whole group instead of each of its values.
    pub fn open_values(&self) -> Vec<Found> {
        let mut out: Vec<Found> = Vec::new();
        for found in self.values_to_find().into_iter().filter(|f| !f.is_code() && self.is_found_open(f)) {
            let of_whole =
                |o: &Found| o.wanted.value.is_none() && o.wanted.group == found.wanted.group && o.nth == found.nth;
            if found.wanted.value.is_none() || !out.iter().any(of_whole) {
                out.push(found);
            }
        }
        out
    }

    /// What a saved search finds on these layers now. What he typed finds a whole group instead of each of its values.
    pub fn hits(&self, search: &SavedSearch) -> Vec<Found> {
        hits(&self.values_to_find(), search).into_iter().cloned().collect()
    }

    /// How each of his searches stands now. All at once, because looking up the values is what takes time.
    pub fn search_states(&self) -> Vec<SearchState> {
        if self.searches.is_empty() {
            return Vec::new();
        }
        let all = self.values_to_find();
        self.searches.iter().map(|s| self.state_of(&hits(&all, s))).collect()
    }

    fn state_of(&self, hits: &[&Found]) -> SearchState {
        match hits.iter().all(|h| self.is_found_open(h)) {
            _ if hits.is_empty() => SearchState::Missing,
            true => SearchState::Open,
            false => SearchState::Closed,
        }
    }

    pub fn search_state(&self, search: &SavedSearch) -> SearchState {
        self.state_of(&hits(&self.values_to_find(), search))
    }

    /// Shows only what it finds, or closes that when it is open. `more` = leave what is open.
    pub fn run_search(&mut self, search: &SavedSearch, more: bool) {
        let hits = self.hits(search);
        match self.search_state(search) {
            SearchState::Missing => {}
            SearchState::Open => hits.iter().for_each(|h| self.close_found(h)),
            SearchState::Closed => {
                if !more {
                    for layer in self.searched_layers() {
                        self.session.timeline.rows.remove(&layer.id);
                    }
                }
                hits.iter().for_each(|h| self.open_found(h));
            }
        }
    }

    /// The search that what is open now would make.
    pub fn search_of_open(&self, typed: &str) -> SavedSearch {
        let wanted: BTreeSet<_> = self.open_values().into_iter().map(|f| f.wanted).collect();
        SavedSearch { name: None, wanted: wanted.into_iter().collect(), typed: typed.trim().to_owned() }
    }

    /// Is there something to keep that he does not have already?
    pub fn is_new_search(&self, search: &SavedSearch) -> bool {
        !search.is_empty() && !self.searches.iter().any(|s| s.is_like(search))
    }

    pub fn keep_search(&mut self, search: SavedSearch) {
        if self.is_new_search(&search) {
            self.searches.push(search);
        }
    }
}

fn hits<'a>(all: &'a [Found], search: &SavedSearch) -> Vec<&'a Found> {
    let typed = search.typed.trim();
    let fits = |name: &str| !typed.is_empty() && app_labels::find::score_words(name, &[""; 0], typed).is_some();
    let mut whole: Vec<(Arc<str>, usize)> = Vec::new();
    let mut out = Vec::new();
    for found in all {
        let wanted = search.wanted.contains(&found.wanted);
        let group = (found.wanted.group.clone(), found.nth);
        let on = if found.wanted.value.is_none() {
            let on = wanted || fits(&found.name);
            whole.extend(on.then_some(group));
            on
        } else {
            wanted || !found.is_code() && !whole.contains(&group) && fits(&found.name)
        };
        out.extend(on.then_some(found));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    /// Two solids, both with a blur, the second with two.
    fn blurred() -> (App, Registry) {
        let (mut app, registry) = (App::default(), Registry::default());
        for id in
            ["layer.new_solid", "layer.new_solid", "effect.gaussian_blur", "layer.select_all", "effect.gaussian_blur"]
        {
            registry.run(id, &mut app).unwrap();
        }
        (app, registry)
    }

    fn find<'a>(all: &'a [Found], value: Option<&str>, nth: usize) -> &'a Found {
        let right = |f: &&Found| f.wanted.group.starts_with("effect.") && f.nth == nth;
        all.iter().filter(right).find(|f| f.wanted.value.as_ref().map(ParamKey::as_str) == value).unwrap()
    }

    #[test]
    fn the_same_value_on_several_layers_is_one_line_and_a_second_effect_another() {
        let (app, _) = blurred();
        let all = app.values_to_find();
        assert_eq!(all[0].wanted.group.as_ref(), "section.transform");
        assert_eq!((find(&all, Some("radius"), 0).at.len(), find(&all, Some("radius"), 1).at.len()), (2, 1));
        assert_eq!(find(&all, None, 1).name, format!("{} 2", find(&all, None, 0).name));
    }

    #[test]
    fn a_pick_opens_on_all_and_picks_them_and_again_closes() {
        let (mut app, _) = blurred();
        app.pick([]);
        let found = find(&app.values_to_find(), Some("radius"), 0).clone();
        app.toggle_found(&found);
        assert_eq!(
            (app.selected().len(), app.rows_of(&app.selected()[0].clone()).len()),
            (2, 2),
            "the blur and its radius"
        );
        app.toggle_found(&found);
        assert!(app.open_values().is_empty());
    }

    #[test]
    fn a_layer_on_a_locked_track_is_never_picked() {
        let (mut app, _) = blurred();
        let locked = app.selected()[0].clone();
        app.pick([]);
        app.store.edit("lock", app.place(), |e| e.track(locked.track).map(|t| t.locked = true)).unwrap();
        app.toggle_found(&find(&app.values_to_find(), Some("radius"), 0).clone());
        assert!(!app.session.picked.contains(&locked.id) && app.session.picked.len() == 1);
    }

    #[test]
    fn a_kept_search_shows_only_what_it_wants_on_other_layers_too() {
        let (mut app, registry) = blurred();
        let layers = app.targets();
        app.pick([layers[0]]);
        app.toggle_found(&find(&app.values_to_find(), Some("radius"), 0).clone());
        registry.run("timeline.save_search", &mut app).unwrap();
        assert!(registry.why_not("timeline.save_search", &app).is_some(), "kept already");
        let kept = app.searches[0].clone();
        assert_eq!(app.search_state(&kept), SearchState::Open);
        app.pick([layers[1]]);
        app.open_value(layers[1], &Address::layer(layers[1], "scale"));
        app.run_search(&kept, false);
        assert_eq!(app.rows_of(&app.selected()[0].clone()).len(), 2, "both blurs, not the scale");
        app.run_search(&kept, true);
        assert!(app.open_values().is_empty());
        let words = SavedSearch { typed: app_labels::text("param.scale").into(), ..SavedSearch::default() };
        assert_eq!(app.hits(&words).len(), 1);
        registry.run("layer.new_empty", &mut app).unwrap();
        assert_eq!(app.search_state(&kept), SearchState::Missing);
    }
}
