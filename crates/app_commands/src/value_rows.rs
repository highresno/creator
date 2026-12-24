//! Which rows of values are open under a clip in the timeline. Only the list: how a row is drawn, and on what kind of
//! row it stands, is for the panel.

use crate::App;
use app_project::schema::{TRANSFORM, VOLUME};
use app_project::{Address, ItemId, Layer, LayerId, LayerKind, ParamKey, Project, Thing};
use std::collections::{BTreeMap, BTreeSet};

/// Values that belong together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RowGroup {
    /// The sound of a clip that also has a picture.
    Sound,
    Transform,
    /// What only this kind of layer has: a text its letters, a solid its colour.
    Own,
    /// An effect, a shape, an animator.
    Part(ItemId),
}

/// What is open under one layer. Rows stay open until he closes them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OpenRows {
    /// Groups with a row of their own; `true` = all their values are under it.
    pub groups: BTreeMap<RowGroup, bool>,
    /// Single values.
    pub values: BTreeSet<Address>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueRow {
    Group {
        group: RowGroup,
        /// All its values are under it.
        open: bool,
    },
    Value {
        at: Address,
        group: RowGroup,
        /// It stands under the row of its group.
        inside: bool,
    },
}

impl OpenRows {
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.values.is_empty()
    }
}

/// The values of a layer by group, in the order they are shown: sound first, then where it is, what it is, its parts.
pub fn value_groups(project: &Project, layer: &Layer) -> Vec<(RowGroup, Vec<Address>)> {
    let owner = Thing::Layer(layer.id);
    let has = |list: &[app_project::schema::ParamSpec], key: &str| list.iter().any(|s| s.key == key);
    let only_sound = matches!(layer.kind, LayerKind::Audio { .. });
    let group_of = |key: &str| match key {
        _ if has(VOLUME, key) && !only_sound => RowGroup::Sound,
        _ if has(VOLUME, key) || has(TRANSFORM, key) => RowGroup::Transform,
        _ => RowGroup::Own,
    };
    let at = |owner, key: &str| Address { owner, param: ParamKey::new(key) };
    let mut out: Vec<(RowGroup, Vec<Address>)> = Vec::new();
    for spec in project.rows(owner) {
        let group = group_of(&spec.key);
        if group == RowGroup::Sound && !project.has_sound(&layer.kind) {
            continue;
        }
        match out.iter_mut().find(|(g, _)| *g == group) {
            Some((_, values)) => values.push(at(owner, &spec.key)),
            None => out.push((group, vec![at(owner, &spec.key)])),
        }
    }
    out.sort_by_key(|(g, _)| *g);
    out.extend(layer.items.all().map(|(_, item)| {
        let owner = Thing::Item(item.id);
        let values = project.rows(owner).iter().map(|s| at(owner, &s.key)).collect();
        (RowGroup::Part(item.id), values)
    }));
    out
}

/// The rows under a layer now, in a fixed order.
pub fn value_rows(project: &Project, layer: &Layer, open: &OpenRows) -> Vec<ValueRow> {
    if open.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (group, values) in value_groups(project, layer) {
        let head = open.groups.get(&group).copied();
        out.extend(head.map(|open| ValueRow::Group { group, open }));
        let shown = values.into_iter().filter(|at| head == Some(true) || open.values.contains(at));
        out.extend(shown.map(|at| ValueRow::Value { at, group, inside: head.is_some() }));
    }
    out
}

/// What "show keyed values" opens: what is animated, and the row with the speaker of a clip that has sound.
fn worth_showing(project: &Project, layer: &Layer) -> BTreeSet<Address> {
    let all = value_groups(project, layer);
    let sound = |at: &Address| has_speaker(project, layer, at);
    let keyed = |at: &Address| project.prop(at).is_some_and(app_project::Prop::is_animated);
    all.into_iter().flat_map(|(_, values)| values).filter(|at| keyed(at) || sound(at)).collect()
}

/// Is this the row with the speaker?
pub fn has_speaker(project: &Project, layer: &Layer, at: &Address) -> bool {
    VOLUME.iter().any(|s| s.key == at.param.as_str())
        && at.owner == Thing::Layer(layer.id)
        && project.has_sound(&layer.kind)
}

impl App {
    /// The rows under a layer now.
    pub fn rows_of(&self, layer: &Layer) -> Vec<ValueRow> {
        let open = self.session.timeline.rows.get(&layer.id);
        open.map_or_else(Vec::new, |open| value_rows(self.store.project(), layer, open))
    }

    /// Some picked layer has open rows, or something worth opening.
    pub(crate) fn can_show_keyed(&self) -> bool {
        let any = |l: &std::sync::Arc<Layer>| {
            !self.rows_of(l).is_empty() || !worth_showing(self.store.project(), l).is_empty()
        };
        self.selected().into_iter().any(any)
    }

    /// Opens the animated values of the picked layers; when anything is open on them, closes it all.
    pub(crate) fn show_keyed(&mut self) {
        let project = std::sync::Arc::clone(self.store.project());
        let layers: Vec<_> = self.selected().into_iter().cloned().collect();
        let any_open = layers.iter().any(|l| !self.rows_of(l).is_empty());
        for layer in layers {
            let values = if any_open { BTreeSet::new() } else { worth_showing(&project, &layer) };
            self.session.timeline.rows.insert(layer.id, OpenRows { values, ..OpenRows::default() });
        }
    }

    pub fn is_value_open(&self, layer: LayerId, at: &Address) -> bool {
        let Some(open) = self.session.timeline.rows.get(&layer) else { return false };
        let whole = |group| open.groups.get(&group) == Some(&true);
        open.values.contains(at) || self.group_of(layer, at).is_some_and(whole)
    }

    pub fn is_group_open(&self, layer: LayerId, group: RowGroup) -> bool {
        self.session.timeline.rows.get(&layer).is_some_and(|open| open.groups.get(&group) == Some(&true))
    }

    pub fn open_value(&mut self, layer: LayerId, at: &Address) {
        if !self.is_value_open(layer, at) {
            self.session.timeline.rows.entry(layer).or_default().values.insert(at.clone());
        }
    }

    /// Gives a group its row, with all its values under it or none of them.
    pub fn open_group(&mut self, layer: LayerId, group: RowGroup, whole: bool) {
        self.session.timeline.rows.entry(layer).or_default().groups.insert(group, whole);
    }

    /// Closes one row. The others of its group stay open on their own.
    pub fn close_value(&mut self, layer: LayerId, at: &Address) {
        let group = self.group_of(layer, at);
        let all = group.map_or_else(Vec::new, |g| self.values_in(layer, g));
        let Some(open) = self.session.timeline.rows.get_mut(&layer) else { return };
        if let Some(whole) = group.and_then(|g| open.groups.get_mut(&g)).filter(|w| **w) {
            *whole = false;
            open.values.extend(all);
        }
        open.values.remove(at);
    }

    /// Closes a row he pointed at, on every picked layer when this is one of them.
    pub fn close_row(&mut self, layer: LayerId, row: &ValueRow) {
        match row {
            ValueRow::Value { at, .. } => {
                let picked = self.session.picked.contains(&layer);
                let all = if picked { self.same_value(at) } else { vec![at.clone()] };
                for at in all {
                    if let Some(layer) = self.eval().layer_of(at.owner) {
                        self.close_value(layer, &at);
                    }
                }
            }
            ValueRow::Group { group: RowGroup::Part(item), .. } => {
                for item in self.same_part(*item).into_iter().chain([*item]) {
                    if let Some(layer) = self.eval().layer_of(Thing::Item(item)) {
                        self.close_group(layer, RowGroup::Part(item));
                    }
                }
            }
            ValueRow::Group { group, .. } => {
                let picked = self.session.picked.contains(&layer);
                let all = if picked { self.targets() } else { vec![layer] };
                all.into_iter().for_each(|l| self.close_group(l, *group));
            }
        }
    }

    pub fn close_group(&mut self, layer: LayerId, group: RowGroup) {
        let all = self.values_in(layer, group);
        if let Some(open) = self.session.timeline.rows.get_mut(&layer) {
            open.groups.remove(&group);
            open.values.retain(|at| !all.contains(at));
        }
    }

    fn group_of(&self, layer: LayerId, at: &Address) -> Option<RowGroup> {
        let project = self.store.project();
        let groups = value_groups(project, project.layer(layer)?);
        groups.into_iter().find(|(_, values)| values.contains(at)).map(|(g, _)| g)
    }

    fn values_in(&self, layer: LayerId, group: RowGroup) -> Vec<Address> {
        let project = self.store.project();
        let groups = project.layer(layer).map_or_else(Vec::new, |l| value_groups(project, l));
        groups.into_iter().find(|(g, _)| *g == group).map_or_else(Vec::new, |(_, values)| values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    fn solid(more: &[&str]) -> (App, LayerId) {
        let (mut app, commands) = (App::default(), Registry::default());
        commands.run("layer.new_solid", &mut app).unwrap();
        more.iter().for_each(|id| commands.run(id, &mut app).unwrap());
        let layer = app.session.active.unwrap();
        (app, layer)
    }

    fn rows(app: &App) -> Vec<String> {
        let name = |row: &ValueRow| match row {
            ValueRow::Group { open, .. } => format!("group {open}"),
            ValueRow::Value { at, inside, .. } => format!("{} {inside}", at.param.as_str()),
        };
        app.rows_of(app.selected()[0]).iter().map(name).collect()
    }

    #[test]
    fn keyed_values_open_in_their_own_order_and_close_together() {
        let (mut app, _) = solid(&["key.rotation", "key.opacity"]);
        app.show_keyed();
        assert_eq!(rows(&app), ["opacity false", "rotation false"]);
        app.show_keyed();
        assert!(rows(&app).is_empty());
    }

    #[test]
    fn closing_one_value_of_an_open_group_leaves_the_others() {
        let (mut app, layer) = solid(&[]);
        app.open_group(layer, RowGroup::Transform, true);
        assert_eq!(rows(&app)[..2], ["group true", "blend true"]);
        app.close_value(layer, &Address::layer(layer, "blend"));
        assert_eq!(rows(&app)[..2], ["group false", "opacity true"]);
        app.close_group(layer, RowGroup::Transform);
        assert!(rows(&app).is_empty());
    }

    #[test]
    fn every_value_with_a_row_is_in_one_group() {
        let (app, layer) = solid(&["effect.gaussian_blur"]);
        let project = app.store.project();
        let groups = value_groups(project, project.layer(layer).unwrap());
        let kinds: Vec<_> = groups.iter().map(|(g, v)| (*g, v.len())).collect();
        assert_eq!(kinds.len(), 3, "{kinds:?}");
        let own: usize = groups.iter().filter(|(g, _)| !matches!(g, RowGroup::Part(_))).map(|(_, v)| v.len()).sum();
        assert_eq!(own, project.rows(Thing::Layer(layer)).len());
    }
}
