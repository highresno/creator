//! The groups of layers, in a list of their own at the right side: a click shows only the layers of a group. Under them
//! all layers, to pick and to carry onto a group.

use super::rows::on_track;
use app_commands::App;
use app_project::{Comp, GroupId, Layer, LayerGroup, LayerId, Thing};
use app_ui_kit::buttons::{Button, tip, tip_of_command};
use app_ui_kit::icons::{icon, of_layer};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{bottom_line, dashed, standing_line, text, text_in, width};
use app_ui_kit::panel::{divider, inside};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Desk, Id, PointerButton, Pos2, Rect, Response, Sense, Ui, keys, landing, pos2, rename, scroll, vec2,
};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Debug)]
pub struct Groups {
    pub width: f32,
    /// Those with their layers under them.
    unfolded: BTreeSet<GroupId>,
    /// Shift + click picks from here.
    anchor: Option<LayerId>,
    /// Picked layers on their way to a group.
    carried: bool,
}

impl Default for Groups {
    fn default() -> Self {
        Self { width: tokens::GROUPS_WIDTH, unfolded: BTreeSet::new(), anchor: None, carried: false }
    }
}

fn group_menu() -> Id {
    Id::unique("layer_group_menu")
}

fn layer_menu() -> Id {
    Id::unique("layer_list_menu")
}

fn sorted() -> Id {
    Id::unique("layer_groups")
}

/// Where the pointer lets go of layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Onto {
    Group(GroupId),
    New,
}

/// The top track first, as in the timeline.
fn all_layers(app: &App, comp: &Comp) -> Vec<Arc<Layer>> {
    let solo = &app.session.timeline.solo.layers;
    // Those that solo has hidden are here too, to be added to it.
    let on = |track| {
        let mut on: Vec<_> = comp.layers().filter(|l| l.track == track).cloned().collect();
        on.sort_by_key(|l| (l.span.start, l.id));
        on
    };
    let some = |t: &app_project::Track| if solo.is_empty() { on_track(app, comp, t.id) } else { on(t.id) };
    comp.tracks.iter().rev().flat_map(some).collect()
}

impl Groups {
    /// How wide it is in a panel as wide as this.
    pub fn room(&self, body: Rect) -> f32 {
        let most = (body.width() * tokens::GROUPS_MOST).max(tokens::GROUPS_LEAST);
        self.width.clamp(tokens::GROUPS_LEAST, most)
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, comp: &Comp, rect: Rect) {
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface());
        standing_line(ui.painter(), rect.left(), rect.top(), rect.bottom(), tokens::border());
        let half = ((rect.height() - 2.0 * tokens::CONTROL) / 2.0).max(0.0);
        let head = rect.with_max_y(rect.top() + tokens::CONTROL).with_min_x(rect.left() + tokens::HAIRLINE);
        let groups = Rect::from_min_size(head.left_bottom(), vec2(head.width(), half));
        let second = head.translate(vec2(0.0, tokens::CONTROL + half));
        let layers = Rect::from_min_max(second.left_bottom(), rect.max);
        title(ui, head, "timeline.groups_title");
        title(ui, second, "timeline.layers_title");
        let size = tokens::CONTROL_TINY;
        let place = pos2(head.right() - tokens::SPACE_1 - size / 2.0, head.center().y);
        let grey = desk.why_not("layer.group_new").is_some();
        let button = Button::new("command.nodes.palette").icon_size(tokens::ICON);
        let button = if grey { button.color(tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED)) } else { button };
        let new = button.show(ui, ui.scope_id().with("new"), Rect::from_center_size(place, vec2(size, size)));
        if tip_of_command(desk, new, "layer.group_new").clicked() && !grey {
            desk.run("layer.group_new");
        }
        // Layers are carried from the lower list to the upper: where they land is known before both are drawn.
        let pointer = ui.ctx().pointer_latest_pos();
        let mut onto = None;
        inside(ui, groups, "groups", |ui| {
            scroll::down(ui, "groups", |ui| onto = self.groups(ui, desk, comp, groups, pointer));
        });
        inside(ui, layers, "layers", |ui| scroll::down(ui, "layers", |ui| self.layers(ui, desk, comp, layers)));
        self.carry(ui, desk, onto);
        self.grip(ui, rect);
    }

    fn grip(&mut self, ui: &Ui, rect: Rect) {
        let line = Rect::from_center_size(rect.left_center(), vec2(tokens::SPACE_1, rect.height()));
        let id = ui.scope_id().with("grip");
        let held = ui.ctx().is_being_dragged(id);
        let response = divider(ui, id, line, held);
        if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            self.width = (rect.right() - at.x).max(tokens::GROUPS_LEAST);
        }
    }

    fn groups(&mut self, ui: &mut Ui, desk: &mut Desk, comp: &Comp, room: Rect, at: Option<Pos2>) -> Option<Onto> {
        let row = tokens::CONTROL_SMALL;
        let first = ui.cursor().top();
        let mut top = first;
        let mut blocks = Vec::new();
        for group in &comp.groups {
            let under = if self.unfolded.contains(&group.id) { group.layers.len() } else { 0 };
            let tall = row * (1 + under) as f32;
            blocks.push(Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), top + tall)));
            top += tall;
        }
        let carried = self.carried.then_some(at).flatten().filter(|at| room.contains(*at));
        let on = blocks.iter().position(|b| carried.is_some_and(|at| b.contains(at)));
        let onto = match on.and_then(|i| comp.groups.get(i)) {
            Some(group) => Some(Onto::Group(group.id)),
            None => carried.map(|_| Onto::New),
        };
        let order = reorder::run(ui, sorted(), Along::Y, &blocks);
        let still = |i: &usize| !order.carried.contains(i);
        let last = order.carried.iter().copied();
        for i in (0..blocks.len()).filter(still).chain(last) {
            let (Some(group), Some(place)) = (comp.groups.get(i), order.places.get(i)) else { continue };
            let head = place.with_max_y(place.top() + row);
            let response = self.group(ui, desk, comp, group, head);
            reorder::grab(sorted(), &response, i, &[]);
            if place.height() > row {
                let own = all_layers(&desk.app, comp).into_iter().filter(|l| group.layers.contains(&l.id));
                for (n, layer) in own.enumerate() {
                    self.layer(ui, desk, &layer, head.translate(vec2(0.0, row * (n + 1) as f32)), Some(group));
                }
            }
            if onto == Some(Onto::Group(group.id)) {
                drop_here(ui, head);
            }
        }
        if onto == Some(Onto::New) {
            drop_here(ui, room.with_min_y(top.max(room.top())));
        }
        if let Some(new) = order.dropped {
            let moved = order.carried.first().and_then(|i| comp.groups.get(*i).map(|g| (g.id, *i)));
            if let Some((group, i)) = moved {
                let done = desk.app.reorder_group(group, new.iter().position(|n| *n == i).unwrap_or(i));
                desk.check(done);
            }
        }
        let _ = ui.allocate_space(vec2(1.0, top - first));
        onto
    }

    fn group(&mut self, ui: &mut Ui, desk: &mut Desk, comp: &Comp, group: &LayerGroup, rect: Rect) -> Response {
        let id = ui.scope_id().with(("group", group.id));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let timeline = &desk.app.session.timeline;
        let (on, current) = (timeline.solo_groups.contains(&group.id), timeline.group == Some(group.id));
        let there = group.layers.iter().filter(|l| comp.layer(**l).is_some()).count();
        let ground = match () {
            () if on => Some(tokens::ACCENT),
            () if current || response.hovered() => Some(tokens::surface_raised()),
            () => None,
        };
        if let Some(ground) = ground {
            ui.painter().rect_filled(rect, tokens::SQUARE, ground);
        }
        let shade = |c| if there == 0 { tokens::faded(c, tokens::DISABLED) } else { c };
        let muted = shade(if on { tokens::ON_ACCENT } else { tokens::TEXT_MUTED });
        let words = shade(if on { tokens::ON_ACCENT } else { tokens::TEXT });
        let middle = rect.center().y;
        let mut left = rect.left() + tokens::SPACE_2 + tokens::ICON / 2.0;
        let arrow = Rect::from_center_size(pos2(left, middle), vec2(tokens::ICON, tokens::ICON));
        let open = self.unfolded.contains(&group.id);
        let sign = Button::new(if open { "chevron_down" } else { "chevron_right" }).color(muted);
        let sign = sign.icon_size(tokens::ICON).show(ui, id.with("arrow"), arrow);
        if tip(sign, app_labels::text("timeline.show_layers"), None).clicked() && !self.unfolded.remove(&group.id) {
            self.unfolded.insert(group.id);
        }
        left += tokens::ICON + tokens::SPACE_1;
        icon(ui.painter(), "command.layer.precompose", pos2(left, middle), tokens::ICON, muted);
        left += tokens::ICON / 2.0 + tokens::SPACE_2;
        let count = there.to_string();
        let end = rect.right() - tokens::SPACE_2;
        text(ui.painter(), pos2(end, middle), Align2::RIGHT_CENTER, &count, Type::Number, muted);
        let right = end - width(ui.painter(), &count, Type::Number) - tokens::SPACE_2;
        let name = rect.with_min_x(left).with_max_x(right);
        rename::name(ui, desk, Thing::Group(group.id), name, Type::Label, words);
        if response.clicked() && there > 0 {
            desk.app.solo_group(group.id, keys::in_steps(ui.ctx()));
        } else if response.clicked() {
            desk.app.session.timeline.group = Some(group.id);
        }
        if let Some(at) = keys::menu_wanted(&response) {
            desk.app.session.timeline.group = Some(group.id);
            menu::open(ui.ctx(), group_menu(), at, tokens::MENU_MIN_WIDTH);
        }
        response
    }

    fn layers(&mut self, ui: &mut Ui, desk: &mut Desk, comp: &Comp, room: Rect) {
        let row = tokens::CONTROL_SMALL;
        let all = all_layers(&desk.app, comp);
        let (space, _) = ui.allocate_exact_size(vec2(room.width(), row * all.len() as f32), Sense::hover());
        for (n, layer) in all.iter().enumerate() {
            let at = pos2(room.left(), space.top() + row * n as f32);
            self.layer(ui, desk, layer, Rect::from_min_size(at, vec2(room.width(), row)), None);
        }
    }

    /// In the list of all layers, or under a group.
    fn layer(&mut self, ui: &mut Ui, desk: &mut Desk, layer: &Layer, rect: Rect, of: Option<&LayerGroup>) {
        if !rect.intersects(ui.clip_rect()) {
            return;
        }
        let id = ui.scope_id().with(("layer", layer.id, of.map(|g| g.id)));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let picked = desk.app.session.picked.contains(&layer.id);
        let locked = desk.app.comp().is_some_and(|c| c.is_locked(layer));
        let hidden = !desk.app.is_listed(layer.id);
        let hovered = ui.rect_contains_pointer(rect);
        if picked {
            ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::ACCENT, tokens::TINT));
        } else if hovered {
            ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface_raised());
        }
        let shade = |c| if locked || (hidden && !picked) { tokens::faded(c, tokens::DISABLED) } else { c };
        let (sign, words) = match (picked, of) {
            (true, _) => (tokens::ACCENT, tokens::ACCENT),
            (_, Some(_)) => (tokens::TEXT_MUTED, tokens::TEXT_MUTED),
            _ => (tokens::TEXT_MUTED, tokens::TEXT),
        };
        let indent = if of.is_some() { tokens::SPACE_6 } else { 0.0 };
        let left = rect.left() + indent + tokens::SPACE_2;
        let middle = rect.center().y;
        icon(ui.painter(), &of_layer(&layer.kind), pos2(left + tokens::ICON / 2.0, middle), tokens::ICON, shade(sign));
        let size = tokens::CONTROL_TINY;
        let button =
            Rect::from_center_size(pos2(rect.right() - tokens::SPACE_1 - size / 2.0, middle), vec2(size, size));
        let name = rect.with_min_x(left + tokens::ICON + tokens::SPACE_2).with_max_x(button.left());
        let thing = Thing::Layer(layer.id);
        if of.is_some() {
            let words_of = app_labels::thing(desk.app.store.project(), thing);
            text_in(ui.painter(), name, Align2::LEFT_CENTER, &words_of, Type::Label, shade(words));
        } else {
            rename::name(ui, desk, thing, name, Type::Label, shade(words));
        }
        if hovered {
            row_button(ui, desk, (id.with("button"), button), layer.id, of, hidden);
        }
        if locked {
            return;
        }
        let ctx = ui.ctx();
        if response.drag_started_by(PointerButton::Primary) && of.is_none() {
            if !picked {
                self.pick(ui, desk, layer.id);
            }
            self.carried = true;
        }
        if response.clicked() {
            self.pick(ui, desk, layer.id);
        }
        if let Some(at) = keys::menu_wanted(&response) {
            if !picked {
                desk.app.pick_one(Some(layer.id), false);
            }
            ctx.data_mut(|d| d.insert_temp(layer_menu(), of.map(|g| (g.id, layer.id))));
            menu::open(ctx, layer_menu(), at, tokens::MENU_MIN_WIDTH);
        }
    }

    /// With Shift from the last one to this, with Ctrl one more or one less.
    fn pick(&mut self, ui: &Ui, desk: &mut Desk, layer: LayerId) {
        let (range, more) = (keys::fine(ui.ctx()), keys::in_steps(ui.ctx()));
        let Some(comp) = desk.app.comp().cloned() else { return };
        let all = all_layers(&desk.app, &comp);
        let place = |id: LayerId| all.iter().position(|l| l.id == id);
        if let (true, Some(a), Some(b)) = (range, self.anchor.and_then(place), place(layer)) {
            let between = all.get(a.min(b)..=a.max(b)).unwrap_or(&[]);
            let mut new: BTreeSet<_> = between.iter().filter(|l| !comp.is_locked(l)).map(|l| l.id).collect();
            if more {
                new.extend(desk.app.session.picked.iter().copied());
            }
            desk.app.pick(new);
            desk.app.session.active = Some(layer);
        } else {
            self.anchor = Some(layer);
            desk.app.pick_one(Some(layer), more);
        }
    }

    fn carry(&mut self, ui: &Ui, desk: &mut Desk, onto: Option<Onto>) {
        if !self.carried {
            return;
        }
        let picked = desk.app.targets();
        if keys::cancelled(ui.ctx()) || picked.is_empty() {
            self.carried = false;
            return;
        }
        if ui.input(|i| i.pointer.primary_down()) {
            if let Some(at) = ui.ctx().pointer_latest_pos() {
                let words = match picked.as_slice() {
                    [one] => app_labels::thing(desk.app.store.project(), Thing::Layer(*one)),
                    more => app_labels::text("timeline.count_layers").replacen("{}", &more.len().to_string(), 1),
                };
                landing::carried(&landing::over_all(ui.ctx()), at, "command.layer.precompose", &words);
            }
            return;
        }
        self.carried = false;
        match onto {
            Some(Onto::Group(group)) => {
                desk.app.session.timeline.group = Some(group);
                let done = desk.app.add_to_group(&picked);
                desk.check(done);
            }
            Some(Onto::New) => desk.run("layer.group_new"),
            None => {}
        }
    }
}

fn title(ui: &Ui, rect: Rect, words: &str) {
    let at = rect.left_center() + vec2(tokens::SPACE_2, 0.0);
    text(ui.painter(), at, Align2::LEFT_CENTER, app_labels::text(words), Type::LabelStrong, tokens::TEXT_MUTED);
    bottom_line(ui.painter(), rect, tokens::border());
}

fn drop_here(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::ACCENT, tokens::TINT));
    dashed(ui.painter(), rect, tokens::ACCENT);
}

/// Out of the group it is under, or into the one that is alone.
fn row_button(ui: &Ui, desk: &mut Desk, at: (Id, Rect), layer: LayerId, of: Option<&LayerGroup>, hidden: bool) {
    let button = |sign: &str, words: &str| {
        tip(Button::new(sign).icon_size(tokens::ICON).show(ui, at.0, at.1), words, None).clicked()
    };
    if let Some(group) = of {
        if button("close", app_labels::text("menu.remove_from_group")) {
            let done = desk.app.take_from_group(group.id, &[layer]);
            desk.check(done);
        }
        return;
    }
    // Of several that are alone, the one he clicked last.
    let timeline = &desk.app.session.timeline;
    let alone = timeline.group.filter(|g| timeline.solo_groups.contains(g));
    let Some(group) = alone.or(timeline.solo_groups.last().copied()).filter(|_| hidden) else { return };
    let name = app_labels::thing(desk.app.store.project(), Thing::Group(group));
    if button("command.layer.group_add", &app_labels::text("timeline.add_to").replacen("{}", &name, 1)) {
        desk.app.session.timeline.group = Some(group);
        let done = desk.app.add_to_group(&[layer]);
        desk.check(done);
    }
}

/// After all panels.
pub fn menus(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), group_menu(), |m| {
        for id in ["layer.group_solo", "layer.group_select"] {
            m.command(desk, id);
        }
        m.line();
        for id in ["layer.group_add", "layer.group_remove"] {
            m.command(desk, id);
        }
        m.line();
        m.command(desk, "layer.group_rename");
        m.command_row(desk, "layer.group_delete", &Row { danger: true, ..Row::default() });
    });
    let of = ui.ctx().data(|d| d.get_temp::<Option<(GroupId, LayerId)>>(layer_menu())).flatten();
    menu::show(ui.ctx(), layer_menu(), |m| {
        if let Some((group, layer)) = of {
            let words = app_labels::text("menu.remove_from_group");
            if m.row(&Row { words, ..Row::default() }) == Pointed::Chosen {
                let done = desk.app.take_from_group(group, &[layer]);
                desk.check(done);
            }
            return;
        }
        m.command(desk, "layer.group_new");
        let Some(comp) = desk.app.comp().cloned().filter(|c| !c.groups.is_empty()) else { return };
        m.line();
        m.heading(app_labels::text("menu.add_to"));
        let picked = desk.app.targets();
        for group in &comp.groups {
            let words = app_labels::thing(desk.app.store.project(), Thing::Group(group.id));
            let grey = picked.iter().all(|l| group.layers.contains(l));
            if m.row(&Row { words: &words, grey, ..Row::default() }) == Pointed::Chosen {
                desk.app.session.timeline.group = Some(group.id);
                let done = desk.app.add_to_group(&picked);
                desk.check(done);
            }
        }
    });
}
