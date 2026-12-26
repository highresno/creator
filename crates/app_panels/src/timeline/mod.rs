//! Clips on tracks, over time. Each picture: the rows that are there ([`rows`]), where they and the clips are ([`sight`]),
//! what the pointer does with them ([`hand`]), and then everything is drawn from that.

mod clips;
mod covered;
mod curves;
mod cutout_rows;
mod groups;
mod hand;
mod head;
mod markers;
mod names;
mod overlay;
mod parts;
mod rows;
mod ruler;
mod searches;
mod sight;
mod solo;
mod time_row;
mod values;
mod view;
mod volume;
mod waves;
mod ways;

use crate::{layer_menus, media_drop};
use app_commands::cuts::Cut;
use app_commands::timeline::{Aim, Over};
use app_commands::value_rows::{ValueRow, has_speaker};
use app_commands::{Mode, TimelineTool, ViewRequest};
use app_project::{Comp, CompId, LayerId, Span, Thing, TrackId};
use app_time::Frame;
use app_ui_kit::menu::{self, Row};
use app_ui_kit::paint::{dashed, dashes, hairline, standing_line};
use app_ui_kit::panel::{divider, inside, pulled, pulled_down};
use app_ui_kit::pointer::{self, Moved, moved};
use app_ui_kit::{
    Context, Desk, Id, PointerButton, Rect, Sense, Ui, buttons, cursors, fields, icons, keys, pie, pos2, rename,
    tokens, vec2,
};
use groups::Groups;
use hand::{Click, Hand, Wish};
use rows::{Holds, Rows};
use searches::Searches;
use sight::Hit;
pub(crate) use sight::Sight;
use std::collections::BTreeMap;
use std::sync::Arc;
use view::{View, nearest};

pub struct Timeline {
    view: View,
    /// He has moved it himself: it no longer follows the size of the panel.
    moved: bool,
    /// What everything was last fitted to: the comp, the room, how many tracks are in use, and how long the comp is.
    fitted: Option<(CompId, view::Room, usize, Span)>,
    /// Where the playhead was in the picture before this.
    followed: Option<(CompId, Frame)>,
    /// How high each track was in the picture before this, beside its own row, and whether it was open.
    open: Vec<(TrackId, Under)>,
    before_solo: solo::Before,
    hand: Hand,
    searches: Searches,
    pub(crate) groups: Groups,
    pub(crate) names_width: f32,
    /// Rows are on their way to another place.
    carries: bool,
    /// What a command wants, which needs to know where everything is.
    wishes: Vec<ViewRequest>,
    /// How high the rows with sound and those with a time were before he took hold of the edge of one.
    heights: Option<[BTreeMap<LayerId, f32>; 2]>,
    /// A speed or a place in the film he types in the row with the time of a clip.
    typed: Option<time_row::Typed>,
}

/// How high the rows of values under a track are together, and how many layers it has when it is open.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Under {
    values: f32,
    layers: usize,
}

impl Under {
    fn of(list: &[Holds], number: usize) -> Self {
        let own = || list.iter().filter(|h| h.number() == number);
        Self {
            values: own().filter(|h| matches!(h, Holds::Values { .. })).map(|h| h.height(0.0)).sum(),
            layers: own().filter(|h| matches!(h, Holds::Layer { .. })).count(),
        }
    }

    /// How much higher that makes the track.
    fn height(self, row: f32) -> f32 {
        let (head, layer) = (tokens::HEAD_ROW.min(row), Holds::layer_height(row));
        let opened = if self.layers > 0 { head + self.layers as f32 * layer - row } else { 0.0 };
        self.values + opened
    }
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            view: View::default(),
            moved: false,
            fitted: None,
            followed: None,
            open: Vec::new(),
            before_solo: solo::Before::default(),
            hand: Hand::default(),
            searches: Searches::default(),
            groups: Groups::default(),
            names_width: tokens::NAMES_WIDTH,
            carries: false,
            wishes: Vec::new(),
            heights: None,
            typed: None,
        }
    }
}

fn pie_id() -> Id {
    Id::unique("timeline_tools")
}

fn on_clip() -> Id {
    Id::unique("clip_menu")
}

fn on_nothing() -> Id {
    Id::unique("timeline_menu")
}

/// Where the parts of the panel are.
struct Parts {
    clock: Rect,
    ruler: Rect,
    names: Rect,
    clips: Rect,
    groups: Option<Rect>,
}

/// With nothing open it is a place to drop what a new comp is made from.
fn empty(ui: &mut Ui, desk: &mut Desk, body: Rect) {
    dashed(ui.painter(), body, tokens::BORDER_CONTROL);
    icons::icon(ui.painter(), &icons::of_command("comp.switch"), body.center(), tokens::TILE, tokens::TEXT_MUTED);
    let over = ui.interact(body, ui.scope_id().with("empty"), Sense::hover());
    buttons::tip(over, app_labels::text("timeline.drop_for_comp"), None);
    media_drop::into_new_comp(ui, desk, body);
}

impl Timeline {
    pub fn fit(&mut self) {
        self.moved = false;
        self.fitted = None;
    }

    /// What a command wants him to see or do here.
    /// He looks for a value.
    pub fn is_searching(ctx: &Context) -> bool {
        Searches::is_open(ctx)
    }

    pub fn ask(&mut self, request: ViewRequest) {
        self.wishes.push(request);
    }

    pub fn head(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        head::show(ui, desk, rect, &mut self.searches);
    }

    fn parts(&self, desk: &Desk, body: Rect) -> Parts {
        let open = desk.app.session.timeline.show_groups;
        let edge = if open { body.right() - self.groups.room(body).round() } else { body.right() };
        let (main, side) = body.split_left_right_at_x(edge);
        let (top, rows) = main.split_top_bottom_at_y(main.top() + tokens::CONTROL);
        let most = (main.width() * tokens::NAMES_MOST).max(tokens::NAMES_LEAST);
        let edge = main.left() + self.names_width.clamp(tokens::NAMES_LEAST, most).min(main.width()).round();
        let (clock, ruler) = top.split_left_right_at_x(edge);
        let (names, clips) = rows.split_left_right_at_x(edge);
        let has_room = side.width() >= tokens::CONTROL;
        Parts { clock, ruler, names, clips, groups: (open && has_room).then_some(side) }
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect) {
        ui.painter().rect_filled(body, tokens::SQUARE, tokens::bg());
        let Some(comp) = desk.app.comp().cloned() else { return empty(ui, desk, body) };
        desk.app.tidy_timeline();
        let parts = self.parts(desk, body);
        self.look(ui, desk, &comp, &parts);
        // Names lie over the clips when their column is narrow, so what is wide is taken first.
        let clips = ui.interact(parts.clips, ui.scope_id().with("clips"), Sense::click_and_drag());
        let mut rows = Rows::lay(rows::list(&desk.app, &comp), &self.view);
        self.carries = names::sort(ui, desk, &comp, &mut rows, parts.names);
        parts::sort(ui, desk, &comp, &mut rows, parts.names);
        let places = [parts.ruler, parts.clips];
        let sight = Sight::new(&desk.app, &comp, self.view, rows.clone(), places, self.hand.cut());
        self.begin_wishes(ui, desk, &sight);
        let pointer = ui.ctx().pointer_latest_pos();
        let on_top = |rect: Rect| ui.rect_contains_pointer(rect) && !menu::any_open(ui.ctx());
        let on_marker = pointer.is_some_and(|at| on_top(parts.ruler) && sight.hit(&desk.app, at) != Hit::Nothing);
        let free = !pie::any_open(ui.ctx());
        let over = free && (on_top(parts.clips) || on_marker);
        aim(ui, desk, &sight, &parts, over);
        // A button, a field or a divider that lies on top takes the press.
        let other = ui.ctx().dragged_id().is_some_and(|id| id != clips.id);
        let pressed = clips.is_pointer_button_down_on() && !other;
        let click = self.hand.follow(ui.ctx(), desk, &sight, (body, over && (pressed || on_marker)));
        if let Some(click) = click {
            clicked(ui, desk, &sight, &click);
            self.typed = clicked_time(desk, &sight, &click);
        }
        if let Some(at) = keys::menu_wanted(&clips) {
            open_menu(ui, desk, &sight, at);
        }
        // What was just done is in this picture too.
        let comp = desk.app.comp().cloned().unwrap_or(comp);
        let sight = Sight::new(&desk.app, &comp, self.view, rows, places, self.hand.cut());
        inside(ui, parts.clips, "clips", |ui| self.clips(ui, desk, &sight, over));
        inside(ui, parts.names, "names", |ui| self.names(ui, desk, &sight, parts.names));
        inside(ui, parts.ruler, "ruler", |ui| ruler::show(ui, desk, &sight, self.hand.is_busy()));
        inside(ui, parts.clock, "clock", |ui| ruler::clock(ui, desk, &comp, parts.clock, &self.hand));
        let seen = parts.ruler.union(parts.clips);
        inside(ui, seen, "playhead", |ui| {
            let at = sight.at(desk.app.session.frame).round();
            standing_line(ui.painter(), at, seen.top(), seen.bottom(), tokens::accent());
        });
        self.names_edge(ui, &parts);
        inside(ui, parts.names.union(parts.clips), "heights", |ui| self.heights(ui, desk, &sight));
        inside(ui, body, "solo", |ui| solo::show(ui, desk, body, parts.clips));
        if let Some(rect) = parts.groups {
            inside(ui, rect, "groups", |ui| self.groups.show(ui, desk, &comp, rect));
        }
        if self.hand.is_modal() {
            desk.app.session.hangs = true;
            pointer::shield(ui.ctx(), seen);
        }
        if let Some(typed) = &mut self.typed {
            let goes_on = inside(ui, body, "typed", |ui| time_row::typing(ui, desk, typed));
            self.typed.take_if(|_| !goes_on);
        }
        self.tool_box(ui, desk, over);
        self.floating(ui, desk);
    }

    /// Wheel, middle button, the size of the panel and solo decide where he looks.
    fn look(&mut self, ui: &Ui, desk: &mut Desk, comp: &Arc<Comp>, parts: &Parts) {
        let room = [parts.clips.width(), parts.clips.height()];
        self.navigate(ui, desk, comp, parts);
        self.follow(ui, desk, comp, room[0]);
        self.keep_in_place(desk, comp, room[1]);
        let solo = desk.app.session.timeline.solo.layers.clone();
        match self.before_solo.turned(&solo, self.view, self.moved) {
            Some(solo::Turned::On) => {
                self.show_layers(desk, comp, room, |l| solo.contains(&l));
            }
            Some(solo::Turned::Off(view, moved)) => (self.view, self.moved) = (view, moved),
            None => {}
        }
        if self.fitted.is_some_and(|(id, ..)| id != comp.id) {
            self.fit();
        }
        // Nothing moves away from under his hand.
        let held = self.hand.doing().is_some() || self.carries || desk.app.store.is_dragging();
        let used = view::used_tracks(comp);
        let wanted = Some((comp.id, room, used, comp.range));
        if held {
            self.fitted = wanted;
        } else if self.moved {
            self.view.row = view::row_height(comp, self.view.scale, room);
        } else if self.fitted != wanted {
            let same_room = self.fitted.is_some_and(|(_, before, _, range)| (before, range) == (room, comp.range));
            self.fitted = wanted;
            let list = rows::list(&desk.app, comp);
            // A track more or less moves nothing, as long as he sees all of them.
            let sees_all = self.view.base >= rows::reach(&list, self.view.row, |n| n < used)[1];
            if !(same_room && sees_all) {
                let listed = comp.layers().filter(|l| desk.app.is_listed(l.id));
                let time = view::extent(comp, listed.map(AsRef::as_ref));
                self.view.show(comp, time, room, |row| rows::reach(&list, row, |n| n < used));
            }
        }
        if std::mem::take(&mut self.searches.show_picked) {
            self.show_picked(desk, comp, room);
        }
        if let Some(thing) = rename::wanted(ui.ctx()) {
            // It is written on the clip, or in its row where the clip lies under others.
            let layer = if let Thing::Layer(id) = thing { comp.layer(id) } else { None };
            if let Some(layer) = layer.filter(|l| covered::is_hidden(comp, l)) {
                desk.app.open_tracks(&[layer.track], true);
            }
            self.reveal(desk, comp, parts, thing);
        }
    }

    /// The view turns like a page when the playhead goes out of it. He may look elsewhere while it plays, and a hand on
    /// the mouse is never moved away from.
    fn follow(&mut self, ui: &Ui, desk: &Desk, comp: &Comp, width: f32) {
        let frame = desk.app.session.frame;
        let (is_playing, before) = (desk.app.session.playing, self.followed.replace((comp.id, frame)));
        let Some((_, before)) = before.filter(|(id, before)| *id == comp.id && *before != frame) else { return };
        let is_seen = |f: Frame| (0.0..=width).contains(&self.view.x(f.0 as f64));
        let looks_elsewhere = is_playing && !is_seen(before);
        if is_seen(frame) || looks_elsewhere || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        let (margin, at) = (f64::from(tokens::TIME_MARGIN) / self.view.scale, frame.0 as f64);
        self.view.first = if frame > before || is_playing {
            at - margin
        } else {
            // He goes back: what comes before it is seen, but not what is before the comp.
            let page = f64::from(width) / self.view.scale;
            (at + margin - page).max(frame.min(comp.range.start).0 as f64 - margin)
        };
        self.moved = true;
    }

    /// Rows of layers and of values open downwards: the track or the clip they belong to stays where it is. Of several, the active one. It only goes
    /// up when they would not be seen under it.
    fn keep_in_place(&mut self, desk: &Desk, comp: &Comp, height: f32) {
        let list = rows::list(&desk.app, comp);
        let now: Vec<_> = comp.tracks.iter().enumerate().map(|(n, t)| (t.id, Under::of(&list, n))).collect();
        let before = std::mem::replace(&mut self.open, now);
        if before.iter().map(|b| b.0).ne(self.open.iter().map(|b| b.0)) {
            return;
        }
        let changed = |n: &usize| before.get(*n) != self.open.get(*n);
        let active = desk.app.session.active.and_then(|l| comp.layer(l)).map(|l| l.track);
        let active = comp.tracks.iter().position(|t| Some(t.id) == active).filter(changed);
        let Some(still) = active.or_else(|| (0..before.len()).rev().find(changed)) else { return };
        let row = self.view.row;
        let up_to =
            |all: &[(TrackId, Under)]| all.iter().take(still + 1).map(|(_, under)| under.height(row)).sum::<f32>();
        let more = up_to(&self.open) - up_to(&before);
        self.view.base += more;
        let [bottom, top] = rows::reach(&list, self.view.row, |n| n == still).map(|up| self.view.base - up);
        if more > 0.0 && bottom > height {
            self.view.base -= (bottom - height).min(top.max(0.0));
        }
    }

    fn show_layers(&mut self, desk: &Desk, comp: &Comp, room: view::Room, on: impl Fn(app_project::LayerId) -> bool) {
        let layers: Vec<_> = comp.layers().filter(|l| on(l.id)).collect();
        // Picked keyframes may lie outside their clips.
        let keys = desk.app.picked_keys();
        let Some(start) = layers.iter().map(|l| l.span.start).chain(keys.iter().map(|k| k.frame)).min() else { return };
        let end = layers.iter().map(|l| l.span.end).chain(keys.iter().map(|k| k.frame)).max().unwrap_or(start);
        let list = rows::list(&desk.app, comp);
        let track = |n: usize| comp.tracks.get(n).is_some_and(|t| layers.iter().any(|l| l.track == t.id));
        self.view.show(comp, Span { start, end }, room, |row| rows::reach(&list, row, track));
        self.moved = true;
    }

    /// Picked clips and keyframes, else everything.
    fn show_picked(&mut self, desk: &Desk, comp: &Comp, room: view::Room) {
        let picked = &desk.app.session.picked;
        if picked.is_empty() {
            self.fit();
        } else {
            self.show_layers(desk, comp, room, |l| picked.contains(&l));
        }
    }

    /// A name he is to type is brought into view.
    fn reveal(&mut self, desk: &Desk, comp: &Comp, parts: &Parts, thing: Thing) {
        let project = desk.app.store.project();
        let marker = match thing {
            Thing::Marker(id) => project.marker(id),
            _ => None,
        };
        let layer = match thing {
            Thing::Layer(id) => comp.layer(id),
            _ => marker.and_then(|(_, layer)| layer),
        };
        let track = match thing {
            Thing::Track(id) => Some(id),
            _ => layer.map(|l| l.track),
        };
        let number = track.and_then(|id| comp.tracks.iter().position(|t| t.id == id));
        let laid = Rows::lay(rows::list(&desk.app, comp), &self.view);
        let (margin, high) = (tokens::TIME_MARGIN, parts.clips.height());
        let row = number.and_then(|n| layer.and_then(|l| laid.of_layer(n, l.id)).or_else(|| laid.of_track(n)));
        if let Some(row) = row {
            if row.top < 0.0 {
                self.view.base += margin - row.top;
                self.moved = true;
            } else if row.top + row.height > high {
                self.view.base -= row.top + row.height - high + margin;
                self.moved = true;
            }
        }
        // The name of a marker stands at its first frame, that of a clip as long as something of it is seen.
        let span = marker.map(|(m, _)| Span { start: m.frame, end: m.frame }).or(layer.map(|l| l.span));
        if let Some(span) = span {
            let (start, end) = (self.view.x(span.start.0 as f64), self.view.x(span.end.0 as f64));
            let least = if marker.is_some() { 0.0 } else { tokens::RENAME_LEAST };
            if end < least || start > parts.clips.width() - tokens::RENAME_LEAST {
                self.view.first = span.start.0 as f64 - f64::from(margin) / self.view.scale;
                self.moved = true;
            }
        }
    }

    fn navigate(&mut self, ui: &Ui, desk: &mut Desk, comp: &Comp, parts: &Parts) {
        let seen = parts.ruler.union(parts.clips);
        match moved(ui, seen).or_else(|| moved(ui, parts.names)) {
            Some(Moved::Zoom(times, at)) => {
                let before = self.view.row;
                self.view.zoom(times, (at.x - seen.left()).max(0.0));
                if self.hand.doing().is_none() {
                    self.view.row =
                        view::row_height(comp, self.view.scale, [parts.clips.width(), parts.clips.height()]);
                }
                // What is under the pointer stays there, also up and down.
                let y = at.y - parts.clips.top();
                let up = rows::scaled(&rows::list(&desk.app, comp), self.view.base - y, [before, self.view.row]);
                self.view.base = y + up;
                self.moved = true;
            }
            Some(Moved::Pan(by)) => {
                self.view.first -= f64::from(by.x) / self.view.scale;
                self.view.base += by.y;
                self.hand.looks(by.y);
                self.moved = true;
            }
            Some(Moved::Time(frames)) => crate::viewer::step_time(desk, frames),
            None => {}
        }
    }

    fn begin_wishes(&mut self, ui: &Ui, desk: &mut Desk, sight: &Sight) {
        let by_pointer = ui.ctx().pointer_latest_pos().unwrap_or(sight.room.center());
        for wish in std::mem::take(&mut self.wishes) {
            match wish {
                ViewRequest::MoveWithPointer => self.hand.start(ui.ctx(), desk, sight, Wish::Move),
                ViewRequest::CopyWithPointer => self.hand.start(ui.ctx(), desk, sight, Wish::Copy),
                ViewRequest::ScaleKeys => self.hand.start(ui.ctx(), desk, sight, Wish::Scale),
                ViewRequest::FrameSelected(_) => {
                    self.show_picked(desk, &sight.comp, [sight.room.width(), sight.room.height()]);
                    ui.ctx().request_repaint();
                }
                ViewRequest::SearchValues => self.searches.open(ui.ctx(), by_pointer),
                ViewRequest::GoToMarker => menu::open(ui.ctx(), markers::list_id(), by_pointer, tokens::PARENT_LIST),
                ViewRequest::MarkerColors => {
                    menu::open(ui.ctx(), markers::colors_id(), by_pointer, tokens::MENU_MIN_WIDTH);
                }
                ViewRequest::TypeTime(layer, on) => self.typed = time_row::type_at(desk, sight, layer, on),
                ViewRequest::TrackColors => names::open_colors(ui.ctx(), by_pointer),
                ViewRequest::OpenTools(_) => pie::open(ui.ctx(), pie_id(), by_pointer),
                _ => {}
            }
        }
    }

    fn clips(&mut self, ui: &mut Ui, desk: &mut Desk, sight: &Sight, over: bool) {
        grounds(ui, sight);
        zero(ui, sight);
        let lit = self.lit(ui, desk, sight, over);
        values::lanes(ui, desk, sight, &lit);
        time_row::draw(ui, desk, sight, &self.hand, lit.time.as_ref());
        let (picked, others): (Vec<_>, Vec<_>) = sight.clips.iter().partition(|c| c.picked);
        clips::heads(ui, desk, sight);
        others.into_iter().for_each(|c| clips::draw(ui, desk, sight, c, &lit));
        ruler::outside(ui.painter(), sight, sight.room);
        picked.into_iter().for_each(|c| clips::draw(ui, desk, sight, c, &lit));
        clips::covered(ui, desk, sight);
        markers::lines(ui, desk, sight);
        overlay::gaps(ui, &desk.app, sight);
        overlay::draw(ui, sight, &self.hand);
        volume::says(ui, desk, sight, &self.hand, &lit);
        if media_drop::over_clips(ui, desk, sight) {
            self.fit();
        }
        let at = ui.ctx().pointer_latest_pos().filter(|_| over && self.hand.doing().is_none());
        if let Some(at) = at.filter(|_| desk.app.session.timeline.tool == TimelineTool::Razor)
            && let Some((frame, layers)) = hand::razor(ui.ctx(), &desk.app, sight, at)
        {
            for clip in layers.iter().filter_map(|l| sight.clip(*l)) {
                clips::razor_line(ui.painter(), sight.at(frame), clip.rect);
            }
        }
    }

    /// What the pointer lights up, and which clips show the time of their source.
    fn lit(&self, ui: &Ui, desk: &Desk, sight: &Sight, over: bool) -> clips::Lit {
        let mut lit = clips::Lit::default();
        if let Some(hand::Doing::Cut { layers, cut, plan, .. }) = self.hand.doing() {
            lit.ruled = match cut {
                // From the start, also those that can not go further.
                Cut::Trim(_) => layers.iter().copied().collect(),
                _ => plan.iter().map(|b| b.layer).collect(),
            };
            return lit;
        }
        let at = ui.ctx().pointer_latest_pos().filter(|_| over && self.hand.doing().is_none());
        let Some(at) = at else { return lit };
        let hit = sight.hit(&desk.app, at);
        let tool = desk.app.session.timeline.tool;
        match &hit {
            Hit::Key { key, .. } => lit.key = Some(*key),
            Hit::Fix { keys, .. } => lit.fix = keys.first().copied(),
            Hit::Time(..) | Hit::Soft(..) => lit.time = Some(hit.clone()),
            Hit::Line { at, frame, .. } if tool == TimelineTool::Select => lit.line = Some((at.clone(), *frame)),
            _ => {}
        }
        if let (TimelineTool::Select, Hit::End(layer, end)) = (tool, &hit) {
            lit.end = Some((*layer, *end));
        }
        let Some(clip) = sight.clip_at(at).filter(|c| !c.locked) else { return lit };
        let layer = clip.layer.id;
        lit.over = Some(layer);
        if tool.cuts() {
            lit.ruled.insert(layer);
        }
        if matches!(tool, TimelineTool::Ripple | TimelineTool::Roll) {
            lit.end = Some((layer, hand::nearer_end(sight, clip.layer.span, at.x)));
        }
        lit
    }

    fn names(&mut self, ui: &mut Ui, desk: &mut Desk, sight: &Sight, room: Rect) {
        names::draw(ui, desk, sight, room, false);
        names::draw(ui, desk, sight, room, true);
    }

    fn names_edge(&mut self, ui: &Ui, parts: &Parts) {
        let edge = parts.names.right();
        standing_line(ui.painter(), edge - tokens::HAIRLINE, parts.clock.top(), parts.names.bottom(), tokens::border());
        let middle = pos2(edge, parts.names.center().y);
        let line = Rect::from_center_size(middle, vec2(tokens::SPACE_1, parts.names.height()));
        let id = ui.scope_id().with("names_edge");
        let response = divider(ui, id, line, ui.ctx().is_being_dragged(id));
        self.names_width = pulled(&response, self.names_width, 1.0).max(tokens::NAMES_LEAST);
    }

    /// The lower edge of each row with sound or with a time, which makes it higher.
    fn heights(&mut self, ui: &Ui, desk: &mut Desk, sight: &Sight) {
        // Asked last: it takes the right button, which would else open a menu.
        if let Some(before) = self.heights.take_if(|_| keys::cancelled(ui.ctx())) {
            // They need not have been alike.
            let timeline = &mut desk.app.session.timeline;
            [timeline.heights, timeline.time_heights] = before;
        }
        let mut held = false;
        for row in &sight.rows.all {
            let Holds::Values { layer, row: value, height, .. } = &row.holds else { continue };
            let least = match value {
                ValueRow::Time => tokens::TIME_ROW_LEAST,
                ValueRow::Value { at, .. } => {
                    let project = desk.app.store.project();
                    if !sight.comp.layer(*layer).is_some_and(|l| has_speaker(project, l, at)) {
                        continue;
                    }
                    tokens::SUB_ROW
                }
                ValueRow::Group { .. } => continue,
            };
            let most = if *value == ValueRow::Time { tokens::TIME_ROW_MOST } else { tokens::SOUND_ROW_MOST };
            let (across, bottom) = (ui.clip_rect().x_range(), sight.strip(row).bottom());
            let half = tokens::SPACE_1 / 2.0;
            let id = ui.scope_id().with(("height", layer, *value == ValueRow::Time));
            let line = Rect::from_x_y_ranges(across, bottom - half..=bottom + half);
            let response = divider(ui, id, line, ui.ctx().is_being_dragged(id));
            if response.drag_started_by(PointerButton::Primary) {
                let timeline = &desk.app.session.timeline;
                self.heights = Some([timeline.heights.clone(), timeline.time_heights.clone()]);
                if desk.app.session.picked.contains(layer) {
                    // Of several this is the one that stays in its place.
                    desk.app.session.active = Some(*layer);
                }
            }
            let new = pulled_down(&response, *height);
            if response.dragged() {
                held = true;
                if self.heights.is_some() {
                    let new = new.round().clamp(least, most);
                    desk.app.set_row_height(*layer, value, new);
                }
            }
        }
        if !held {
            self.heights = None;
        }
    }

    /// The sign of the tool beside the pointer. Selection has none.
    fn tool_box(&self, ui: &Ui, desk: &Desk, over: bool) {
        let tool = desk.app.session.timeline.tool;
        if over && desk.app.session.eased.picking {
            return cursors::tool_box(ui.ctx(), &icons::of_command("ease.pick"));
        }
        if over && tool != TimelineTool::Select && !self.hand.is_modal() {
            cursors::tool_box(ui.ctx(), &icons::of_command(tool.command()));
        }
    }

    /// Menus and lists, which lie over everything.
    fn floating(&mut self, ui: &Ui, desk: &mut Desk) {
        let slots: Vec<pie::Slot> = TimelineTool::ALL.iter().map(|t| vec![t.command()]).collect();
        let now = desk.app.session.timeline.tool.command();
        pie::show(ui.ctx(), desk, pie_id(), &slots, now);
        let keys = desk.app.mode() == Mode::Composite;
        menu::show(ui.ctx(), on_clip(), |m| {
            layer_menus::rows(m, desk, keys, &["timeline.frame_selected"], [time_row::OF_CLIP, &[]])
        });
        menu::show(ui.ctx(), on_nothing(), |m| {
            const NEW: [&str; 6] = [
                "layer.new_adjustment",
                "layer.new_empty",
                "layer.new_solid",
                "layer.new_vector",
                "text.new",
                "layer.new_camera",
            ];
            if !desk.app.gaps_to_close().is_empty() {
                m.command(desk, "layer.close_gap");
                m.line();
            }
            NEW.iter().for_each(|id| m.command(desk, id));
            m.line();
            m.command(desk, "layer.paste");
            m.line();
            m.command_row(desk, "timeline.frame_all", &Row::default());
            m.command(desk, "timeline.frame_selected");
        });
        names::menus(ui, desk);
        values::menus(ui, desk);
        markers::menus(ui, desk);
        ruler::menus(ui, desk);
        groups::menus(ui, desk);
        self.searches.list(ui, desk);
    }
}

/// What the commands and keys work on: the track and the time under the pointer.
fn aim(ui: &Ui, desk: &mut Desk, sight: &Sight, parts: &Parts, over: bool) {
    if menu::any_open(ui.ctx()) || pie::any_open(ui.ctx()) {
        return;
    }
    let at = ui.ctx().pointer_latest_pos();
    let in_part = |rect: Rect| at.filter(|at| rect.contains(*at) && ui.rect_contains_pointer(rect));
    let track = |y: f32| sight.number_at(y).and_then(|n| sight.comp.tracks.get(n)).map(|t| t.id);
    let app = &mut desk.app;
    app.session.timeline.aim = if let Some(at) = in_part(parts.clips).or(in_part(parts.names)) {
        let frame = Frame(sight.frame(at.x.max(parts.clips.left())).floor() as i64);
        Some(Aim { over: Over::Rows, track: track(at.y), frame })
    } else if let Some(at) = in_part(parts.ruler) {
        Some(Aim { over: Over::Ruler, track: None, frame: nearest(sight.frame(at.x)) })
    } else {
        // Over the lower list, keys are about the layers.
        let upper = parts.groups.map(|r| r.with_max_y(r.center().y));
        upper.and_then(in_part).map(|_| Aim { over: Over::Groups, track: None, frame: app.session.frame })
    };
    if let Some(at) = at.filter(|_| over) {
        let of_row = sight.rows.at(at.y - sight.room.top()).and_then(|r| r.holds.layer());
        let layer = sight.clip_at(at).map(|c| c.layer.id).or(of_row);
        app.session.pointed.layer = layer.or(app.session.pointed.layer);
        volume::point_at(app, sight, at);
        time_row::point_at(app, sight, at);
    }
}

/// Twice on a keyframe or a marker goes there, twice on a comp opens it, twice on the picture of a solid or of shapes
/// picks their colour.
fn clicked(ui: &Ui, desk: &mut Desk, sight: &Sight, click: &Click) {
    let Some(before) = &click.twice else { return };
    match click.hit {
        Hit::Key { frame, .. } | Hit::Fix { frame, .. } => {
            desk.app.session.playing = false;
            desk.app.go_to(frame);
        }
        Hit::Marker(marker) if desk.app.session.pointed.name.is_none() => markers::go(desk, marker),
        Hit::Clip(layer) if desk.app.session.pointed.name.is_none() => {
            if desk.app.session.timeline.tool != TimelineTool::Select {
                return;
            }
            let clip = sight.clip_at(click.at).filter(|c| c.layer.id == layer);
            let thumb = clip.and_then(|c| clips::thumb_place(c, sight.view.row));
            match thumb.filter(|r| r.contains(click.at)) {
                Some(thumb) if !desk.app.inks(layer).is_empty() => {
                    // The first click of the two picked only this one: all that were picked get the colour.
                    if before.layers.contains(&layer) {
                        desk.app.pick_again(before);
                    }
                    let id = ui.scope_id().with(("clip_color", layer));
                    fields::pick_ink(ui.ctx(), desk, desk.app.inks(layer), id, thumb);
                }
                _ => desk.app.enter(layer),
            }
        }
        _ => {}
    }
}

/// A click on a speed, twice on a point, or on what makes the film go on, opens a field.
fn clicked_time(desk: &Desk, sight: &Sight, click: &Click) -> Option<time_row::Typed> {
    let Hit::Time(layer, on) = click.hit else { return None };
    let is_meant = match on {
        app_commands::OnTime::Speed(_) | app_commands::OnTime::End => true,
        app_commands::OnTime::Point(_) => click.twice.is_some(),
        _ => false,
    };
    is_meant.then(|| time_row::type_at(desk, sight, layer, on)).flatten()
}

/// The right button picks what it is on when that was not picked, so the menu works on what he pointed at.
fn open_menu(ui: &Ui, desk: &mut Desk, sight: &Sight, at: app_ui_kit::Pos2) {
    match sight.under(&desk.app, at) {
        Hit::Marker(marker) | Hit::MarkerEnd(marker) => markers::open_menu(ui, desk, marker, at),
        Hit::Clip(_) | Hit::End(..) | Hit::Key { .. } if sight.clip_at(at).is_some() => {
            let clip = sight.clip_at(at).filter(|c| !c.picked).map(|c| c.layer.id);
            if clip.is_some() {
                desk.app.pick_one(clip, false);
            }
            menu::open(ui.ctx(), on_clip(), at, tokens::MENU_MIN_WIDTH);
        }
        hit @ (Hit::Key { .. }
        | Hit::Fix { .. }
        | Hit::Way { .. }
        | Hit::Line { .. }
        | Hit::Time(..)
        | Hit::Soft(..)
        | Hit::Row(_)) => {
            let row = sight.rows.at(at.y - sight.room.top());
            if let Some(Holds::Values { layer, row, .. }) = row.map(|r| &r.holds) {
                let on = match hit {
                    Hit::Key { key, .. } => {
                        if !desk.app.session.keys.contains(&key) {
                            desk.app.pick_key(*layer, key, false);
                        }
                        values::On::Key
                    }
                    Hit::Fix { keys, .. } => {
                        if !keys.iter().all(|k| desk.app.session.keys.contains(k)) {
                            for (n, key) in keys.iter().enumerate() {
                                desk.app.pick_key(*layer, *key, n > 0);
                            }
                        }
                        values::On::Key
                    }
                    Hit::Way { at, keys, .. } => {
                        if !keys.iter().all(|k| desk.app.session.keys.contains(k)) {
                            desk.app.pick_way(*layer, &at, keys, false);
                        }
                        values::On::Way
                    }
                    Hit::Line { frame, .. } => values::On::Line(frame),
                    Hit::Time(_, app_commands::OnTime::Point(id)) | Hit::Soft(_, id) => {
                        if !desk.app.session.timeline.times.contains(&(*layer, id)) {
                            desk.app.pick_time(*layer, id, false);
                        }
                        values::On::Key
                    }
                    _ => values::On::Row,
                };
                values::open_menu(ui, *layer, row.clone(), on, at);
            }
        }
        Hit::Locked => {}
        Hit::Gap(gap) => {
            // What is new goes over the clip he has picked, so that stays picked.
            if desk.app.session.picked.is_empty() && !desk.app.picked_gaps().contains(&gap) {
                desk.app.pick_gap(gap, false);
            }
            menu::open(ui.ctx(), on_nothing(), at, tokens::MENU_MIN_WIDTH);
        }
        _ => menu::open(ui.ctx(), on_nothing(), at, tokens::MENU_MIN_WIDTH),
    }
}

/// The ground of each track behind its clips.
fn grounds(ui: &Ui, sight: &Sight) {
    for row in &sight.rows.all {
        let used = match &row.holds {
            Holds::Clips { used, .. } => *used,
            Holds::Head { .. } | Holds::Layer { .. } => true,
            Holds::Values { .. } => continue,
        };
        let strip = sight.strip(row);
        if !strip.intersects(sight.room) {
            continue;
        }
        let track = sight.comp.tracks.get(row.holds.number());
        let ground = names::colored(track, tokens::TRACK_COLOR, tokens::bg());
        ui.painter().rect_filled(strip, tokens::SQUARE, ground);
        let line = if used { tokens::border() } else { tokens::faded(tokens::border(), tokens::EMPTY_LINE) };
        app_ui_kit::paint::bottom_line(ui.painter(), strip, line);
    }
}

/// The dashed line at 0 seconds.
fn zero(ui: &Ui, sight: &Sight) {
    let x = sight.at(Frame(0)).round() + tokens::HAIRLINE / 2.0;
    dashes(ui.painter(), pos2(x, sight.room.top()), pos2(x, sight.room.bottom()), hairline(tokens::ZERO_LINE));
}
