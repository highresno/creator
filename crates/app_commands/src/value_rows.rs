//! Which rows of values are open under a clip in the timeline. Only the list: how a row is drawn, and on what kind of
//! row it stands, is for the panel.

use crate::app::depth_of;
use crate::drawing::HINTS;
use crate::run_rows::is_worked_out;
use crate::{App, Mode};
use app_project::schema::{LEAVE_OUT, TRACED, TRANSFORM, VOLUME};
use app_project::{Address, GraphId, Item, ItemId, Layer, LayerId, LayerKind, ParamKey, Project, Prop, Thing, TrackId};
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
    /// How the film goes in the clip.
    pub time: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueRow {
    /// When which moment of the film is seen. Right under the clip.
    Time,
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
        self.groups.is_empty() && self.values.is_empty() && !self.time
    }
}

/// The graphs an effect draws: its own, and the groups in it, each once.
fn graphs_in(project: &Project, item: &Item) -> Vec<GraphId> {
    let (mut found, mut next) = (Vec::new(), Vec::from_iter(project.graph_of(item)));
    while let Some(id) = next.pop() {
        if !found.contains(&id) {
            found.push(id);
            next.extend(project.graph(id).into_iter().flat_map(|g| g.nodes()).filter_map(|n| project.graph_of(n)));
        }
    }
    found
}

/// What moves in the mask, the painting or the graph an effect uses. It belongs to those, so it stands under every effect that uses
/// them, and can be changed in any of them. The path of a mask always has its row.
pub fn shared_values(project: &Project, effect: &Item) -> Vec<Address> {
    let strokes = project.cutout_in(effect).map(|cutout| Address::new(Thing::Item(cutout.id), HINTS));
    let mut out = Vec::from_iter(strokes);
    for (item, used) in shared_items(project, effect) {
        let owner = Thing::Item(item.id);
        for spec in project.rows(owner) {
            let at = Address { owner, param: ParamKey::new(&spec.key) };
            let moves = |p: &Prop| p.is_animated() || p.expression.is_some();
            let always = used == Shared::Shape && spec.key == "path";
            if always || project.prop(&at).is_some_and(moves) {
                out.push(at);
            }
        }
        let drawing = Address::new(owner, "drawing");
        if used == Shared::Shape && project.prop(&drawing).is_some_and(Prop::is_animated) {
            out.push(drawing);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shared {
    Shape,
    Node,
}

/// The shapes of the mask, the parts of the painting and the nodes of the graphs an effect uses.
fn shared_items<'a>(project: &'a Project, effect: &Item) -> Vec<(&'a Item, Shared)> {
    let drawn = project.painting_of(effect).into_iter().chain(project.mask_of(effect));
    let shapes = drawn.flat_map(|m| m.items.all()).map(|(_, shape)| (shape, Shared::Shape));
    let fps = project.fps_of(Thing::Item(effect.id));
    let graphs = graphs_in(project, effect).into_iter().filter_map(|g| project.graph(g));
    // Frames of another rate would stand at the wrong place here.
    let nodes = graphs.filter(|g| Some(g.fps) == fps).flat_map(|g| g.nodes()).map(|node| (node, Shared::Node));
    shapes.chain(nodes).collect()
}

/// All that has values of its own on a layer, and in the masks, paintings and graphs its effects use.
pub(crate) fn owners_on(project: &Project, layer: &Layer) -> BTreeSet<Thing> {
    let parts = layer.items.all().flat_map(|(_, item)| {
        let shared = shared_items(project, item).into_iter().map(|(item, _)| Thing::Item(item.id));
        std::iter::once(Thing::Item(item.id)).chain(shared)
    });
    std::iter::once(Thing::Layer(layer.id)).chain(parts).collect()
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
        match out.iter_mut().find(|(g, _)| *g == group) {
            Some((_, values)) => values.push(at(owner, &spec.key)),
            None => out.push((group, vec![at(owner, &spec.key)])),
        }
    }
    if layer.kind == LayerKind::Trace {
        // How far it is followed comes first, over what it is followed by.
        let own = at(owner, TRACED);
        match out.iter_mut().find(|(g, _)| *g == RowGroup::Own) {
            Some((_, values)) => values.insert(0, own),
            None => out.push((RowGroup::Own, vec![own])),
        }
    }
    out.sort_by_key(|(g, _)| *g);
    out.extend(layer.items.all().map(|(_, item)| {
        let owner = Thing::Item(item.id);
        let own = project.rows(owner).iter().map(|s| at(owner, &s.key)).collect::<Vec<_>>();
        // What a cutout is worked on in comes first.
        let (first, rest): (Vec<_>, Vec<_>) =
            shared_values(project, item).into_iter().partition(|at| is_worked_out(project, at));
        (RowGroup::Part(item.id), first.into_iter().chain(own).chain(rest).collect())
    }));
    out
}

/// The rows under a layer now, in a fixed order.
pub fn value_rows(project: &Project, layer: &Layer, open: &OpenRows) -> Vec<ValueRow> {
    if open.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::from_iter((open.time && layer.kind.has_time()).then_some(ValueRow::Time));
    // What is drawn on a track is seen for as long as the row of the track is.
    let is_traced = open.values.contains(&Address::layer(layer.id, TRACED));
    for (group, values) in value_groups(project, layer) {
        let is_part = is_traced && matches!(group, RowGroup::Part(_));
        let head = open.groups.get(&group).copied().or(is_part.then_some(false));
        out.extend(head.map(|open| ValueRow::Group { group, open }));
        let shown = values.into_iter().filter(|at| head == Some(true) || open.values.contains(at));
        out.extend(shown.map(|at| ValueRow::Value { at, group, inside: head.is_some() }));
    }
    out
}

/// What "show keyed values" opens: what has keyframes or code, and the row with the speaker of a clip that has sound.
fn worth_showing(project: &Project, layer: &Layer) -> BTreeSet<Address> {
    let all = value_groups(project, layer);
    let sound = |at: &Address| has_speaker(project, layer, at);
    let keyed = |at: &Address| project.prop(at).is_some_and(|p| p.is_animated() || p.expression.is_some());
    let painted = |at: &Address| [HINTS, TRACED].contains(&at.param.as_str());
    all.into_iter().flat_map(|(_, values)| values).filter(|at| keyed(at) || sound(at) || painted(at)).collect()
}

/// The volume of a layer that has sound.
pub fn is_volume(project: &Project, at: &Address) -> bool {
    let layer = if let Thing::Layer(id) = at.owner { project.layer(id) } else { None };
    layer.is_some_and(|l| has_speaker(project, l, at))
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
        let mut rows = open.map_or_else(Vec::new, |open| value_rows(self.store.project(), layer, open));
        if self.mode() == Mode::Edit {
            rows.retain_mut(|row| match row {
                ValueRow::Value { at, inside, .. } => {
                    *inside = false;
                    self.shows_value(at)
                }
                ValueRow::Group { .. } => false,
                ValueRow::Time => true,
            });
        }
        rows
    }

    /// Does the timeline have a row for it, and show its keyframes? In Edit only for the volume, which belongs to cutting.
    pub fn shows_value(&self, at: &Address) -> bool {
        self.mode() == Mode::Composite || is_volume(self.store.project(), at)
    }

    /// What "show keyed values" opens on a layer in this mode.
    fn worth_opening(&self, layer: &Layer) -> BTreeSet<Address> {
        let all = worth_showing(self.store.project(), layer);
        all.into_iter().filter(|at| self.shows_value(at)).collect()
    }

    /// Some picked layer has open rows, or something worth opening.
    pub(crate) fn can_show_keyed(&self) -> bool {
        let any = |l: &std::sync::Arc<Layer>| !self.rows_of(l).is_empty() || !self.worth_opening(l).is_empty();
        self.selected().into_iter().any(any)
    }

    /// Some picked layer has something worth opening, in this mode or the other.
    pub(crate) fn has_keyed(&self) -> bool {
        self.selected().into_iter().any(|l| !worth_showing(self.store.project(), l).is_empty())
    }

    /// Opens the animated values of the picked layers; when anything is open on them, closes it all.
    pub(crate) fn show_keyed(&mut self) {
        let layers: Vec<_> = self.selected().into_iter().cloned().collect();
        let any_open = layers.iter().any(|l| !self.rows_of(l).is_empty());
        if !any_open {
            self.make_room_for_rows(layers.iter().map(|l| l.track));
        }
        for layer in layers {
            let values = if any_open { BTreeSet::new() } else { self.worth_opening(&layer) };
            self.session.timeline.rows.insert(layer.id, OpenRows { values, ..OpenRows::default() });
        }
    }

    /// On a closed track with several layers there is no row of the layer for its values to stand under: it opens.
    fn make_room_for_rows(&mut self, tracks: impl Iterator<Item = TrackId>) {
        let shut = |t: &TrackId| !self.is_open(*t) && self.comp().is_some_and(|c| c.stack(*t).len() > 1);
        let tracks: BTreeSet<TrackId> = tracks.filter(shut).collect();
        self.open_tracks(&tracks.into_iter().collect::<Vec<_>>(), true);
    }

    /// The picked layers that have a value, each with all that is one thing to him with it. Locked ones too: it is
    /// only about what he sees.
    fn picked_with(&self, param: &str) -> Vec<(LayerId, TrackId, BTreeSet<Address>)> {
        let project = self.store.project();
        let whole = |layer: LayerId| {
            let wanted = |key: &str| key == param || depth_of(param).contains(&key);
            let rows = project.rows(Thing::Layer(layer));
            rows.iter().filter(|r| wanted(&r.key)).map(|r| Address::layer(layer, &r.key)).collect::<BTreeSet<_>>()
        };
        let all = self.selected().into_iter().map(|l| (l.id, l.track, whole(l.id)));
        all.filter(|(_, _, values)| !values.is_empty()).collect()
    }

    /// Locked ones too: it is only about what he sees.
    fn picked_with_time(&self) -> Vec<(LayerId, TrackId)> {
        self.selected().into_iter().filter(|l| l.kind.has_time()).map(|l| (l.id, l.track)).collect()
    }

    pub(crate) fn can_show_time(&self) -> bool {
        !self.picked_with_time().is_empty()
    }

    pub fn is_time_open(&self, layer: LayerId) -> bool {
        self.session.timeline.rows.get(&layer).is_some_and(|open| open.time)
    }

    /// Opens the row with the time of the picked clips, beside what is open there. When all of them have it, it closes.
    pub(crate) fn show_time(&mut self) {
        let layers = self.picked_with_time();
        let there = layers.iter().all(|(id, _)| self.is_time_open(*id));
        if !there {
            self.make_room_for_rows(layers.iter().map(|(_, track)| *track));
        }
        for (id, _) in layers {
            self.session.timeline.rows.entry(id).or_default().time = !there;
        }
    }

    pub(crate) fn open_time(&mut self, layer: LayerId) {
        if let Some(track) = self.store.project().layer(layer).map(|l| l.track).filter(|_| !self.is_time_open(layer)) {
            self.make_room_for_rows([track].into_iter());
            self.session.timeline.rows.entry(layer).or_default().time = true;
        }
    }

    /// The row where he works on a cutout stands under the clip from when he makes it, with the effect over it.
    pub(crate) fn show_cutout_row(&mut self, effect: ItemId, at: &Address) {
        let project = self.store.project();
        let Some(Thing::Layer(layer)) = project.holder(effect) else { return };
        let Some(track) = project.layer(layer).map(|l| l.track).filter(|_| !self.is_value_open(layer, at)) else {
            return;
        };
        self.make_room_for_rows([track].into_iter());
        let open = self.session.timeline.rows.entry(layer).or_default();
        open.groups.entry(RowGroup::Part(effect)).or_insert(false);
        open.values.insert(at.clone());
    }

    /// The rows of a new track stand under it: how far it is, and what is left out of it.
    pub(crate) fn show_trace_rows(&mut self, layers: &[LayerId]) {
        let tracks: Vec<_> = layers.iter().filter_map(|l| Some(self.store.project().layer(*l)?.track)).collect();
        self.make_room_for_rows(tracks.into_iter());
        for (layer, param) in layers.iter().flat_map(|l| [(*l, TRACED), (*l, LEAVE_OUT)]) {
            self.open_value(layer, &Address::layer(layer, param));
        }
    }

    pub(crate) fn can_show_value(&self, param: &str) -> bool {
        !self.picked_with(param).is_empty()
    }

    /// Opens the row of one value on the picked layers and closes their other rows. When it stands alone on all of
    /// them already, it closes.
    pub(crate) fn show_only(&mut self, param: &str) {
        let layers = self.picked_with(param);
        let alone = layers.iter().all(|(id, _, values)| {
            let Some(layer) = self.store.project().layer(*id) else { return false };
            let rows = self.rows_of(layer);
            let is_wanted = |row: &ValueRow| matches!(row, ValueRow::Value { at, .. } if values.contains(at));
            rows.len() == values.len() && rows.iter().all(is_wanted)
        });
        if !alone {
            self.make_room_for_rows(layers.iter().map(|(_, track, _)| *track));
        }
        for (id, _, values) in layers {
            let values = if alone { BTreeSet::new() } else { values };
            self.session.timeline.rows.insert(id, OpenRows { values, ..OpenRows::default() });
        }
    }

    /// Opens the row of one value on the picked layers beside what is open there. When all of them have it, it closes.
    pub(crate) fn show_also(&mut self, param: &str) {
        let layers = self.picked_with(param);
        let there = layers.iter().all(|(id, _, values)| values.iter().all(|at| self.is_value_open(*id, at)));
        if !there {
            self.make_room_for_rows(layers.iter().map(|(_, track, _)| *track));
        }
        for (id, _, values) in layers {
            for at in values {
                if there { self.close_value(id, &at) } else { self.open_value(id, &at) }
            }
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
            ValueRow::Time => {
                let all =
                    if self.session.picked.contains(&layer) { self.session.picked.clone() } else { [layer].into() };
                let rows = &mut self.session.timeline.rows;
                all.iter().for_each(|l| rows.get_mut(l).into_iter().for_each(|open| open.time = false));
            }
            ValueRow::Value { at, .. } => {
                let picked = self.session.picked.contains(&layer);
                let all = if picked { self.same_value(at) } else { vec![at.clone()] };
                for at in all {
                    // What is in a mask or a graph is on no layer: then the row he pointed at is meant.
                    let on = self.eval().layer_of(at.owner).unwrap_or(layer);
                    self.close_value(on, &at);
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
    use crate::needs::Reason;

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
            ValueRow::Time => "time".to_owned(),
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
    fn in_edit_only_the_volume_has_a_row_and_no_other_keyframe_can_be_worked_on() {
        let (mut app, layer) = solid(&["key.position"]);
        let commands = Registry::default();
        let position = Address::layer(layer, "position");
        let key = app.store.project().prop(&position).unwrap().keys[0].id;
        commands.run("km.show_keyed", &mut app).unwrap();
        app.pick_key(layer, key, false);
        commands.run("key.copy", &mut app).unwrap();
        assert!(app.snap_targets(|s| s == crate::Snap::Key(key) || s == crate::Snap::Clip(layer)).len() == 6);
        let revision = app.store.revision();
        app.set_mode(Mode::Edit);
        assert!(app.session.keys.is_empty() && app.session.picked.contains(&layer));
        for id in ["km.show_keyed", "timeline.search_values", "timeline.save_search", "key.paste"] {
            assert_eq!(commands.why_not(id, &app), Some(Reason("only_in_composite")), "{id}");
        }
        assert!(commands.why_not("key.delete_selected", &app).is_some());
        assert!(app.snap_targets(|_| true).len() == 5, "nothing snaps to what he does not see");
        app.open_value(layer, &position);
        app.open_group(layer, RowGroup::Transform, true);
        assert!(rows(&app).is_empty());
        app.set_mode(Mode::Composite);
        assert_eq!(rows(&app), ["position false"]);
        assert_eq!(app.store.revision(), revision);
    }

    #[test]
    fn keyframes_that_come_back_in_edit_leave_what_is_picked_alone() {
        let (mut app, second) = solid(&["key.position", "layer.new_solid"]);
        let commands = Registry::default();
        let first = app.comp().unwrap().layers().map(|l| l.id).find(|l| *l != second).unwrap();
        app.set_mode(Mode::Edit);
        app.pick([first]);
        commands.run("key.clear", &mut app).unwrap();
        app.pick([second]);
        commands.run("edit.undo", &mut app).unwrap();
        assert!(app.session.keys.is_empty() && app.session.picked == [second].into());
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
    fn what_moves_in_a_shared_mask_or_graph_has_a_row_under_every_effect_that_uses_it() {
        let (mut app, first) = solid(&["mask.new"]);
        let mask = app.active_mask().unwrap();
        let add = |e: &mut app_project::Edit<'_>| e.add_item(Thing::Mask(mask), app_project::Family::Shape, "outline");
        let shape = app.store.edit("t", app.place(), add).unwrap();
        let commands = Registry::default();
        commands.run("layer.new_solid", &mut app).unwrap();
        app.link_drawn(mask).unwrap();
        let size = Address::new(Thing::Item(shape), "size");
        app.toggle_key(&size).unwrap();
        let second = app.session.active.unwrap();
        for layer in [first, second] {
            app.pick([layer]);
            app.session.active = Some(layer);
            app.show_keyed();
            assert_eq!(rows(&app), ["size false"]);
        }
        let key = app.store.project().prop(&size).unwrap().keys[0].id;
        app.pick_key(first, key, false);
        assert!(app.picked_keys().iter().all(|k| k.at == size && k.key == key) && !app.picked_keys().is_empty());
        app.close_row(second, &app.rows_of(app.store.project().layer(second).unwrap())[0].clone());
        assert!(app.rows_of(app.store.project().layer(second).unwrap()).is_empty());
        assert!(!app.rows_of(app.store.project().layer(first).unwrap()).is_empty());

        commands.run("effect.effect_nodes", &mut app).unwrap();
        commands.run("nodes.add_gaussian_blur", &mut app).unwrap();
        let graph = app.store.project().graphs().next().unwrap();
        let blur = graph.nodes().iter().find(|n| n.kind.as_str() == "gaussian_blur").unwrap().id;
        let radius = Address::new(Thing::Item(blur), "radius");
        app.toggle_key(&radius).unwrap();
        let layer = app.selected()[0].clone();
        let shown = worth_showing(app.store.project(), &layer);
        assert!(shown.contains(&radius), "{shown:?}");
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
