//! The whole timeline small: every layer as a box of its colour, in the rows the timeline has, with a frame around what
//! he sees of it now. A click goes to a layer, and pulling moves the timeline.

use super::groups::Groups;
use super::rows::{self, Holds};
use super::side::Ask;
use super::view::{self, Room, View};
use super::{clips, on_clip, on_nothing};
use app_project::{Comp, Layer, LayerId, Span, Thing};
use app_ui_kit::buttons::tip;
use app_ui_kit::paint::{frame, standing_line};
use app_ui_kit::{Desk, PointerButton, Pos2, Rect, Response, Sense, Ui, Vec2, keys, menu, pos2, scroll, tokens, vec2};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Default)]
pub struct Map {
    /// He holds it: the middle of what he saw when he took it, from the corner of the map, and that view.
    held: Option<(Vec2, Seen)>,
    /// What was seen in the picture before this. When that changes, the frame is brought into view.
    before: Option<View>,
}

/// What he sees of the timeline.
#[derive(Debug, Clone, Copy)]
pub struct Seen {
    pub view: View,
    pub room: Room,
    /// He has moved it himself.
    pub moved: bool,
}

/// Where everything is in the map.
struct Small {
    rows: Vec<Holds>,
    /// How high the timeline has its tracks.
    row: f32,
    /// How high a layer is here.
    unit: f32,
    time: Span,
    room: Rect,
}

struct Tile {
    layer: Arc<Layer>,
    rect: Rect,
}

/// How high a row is beside a layer.
fn share(holds: &Holds) -> f32 {
    match holds {
        Holds::Clips { .. } | Holds::Layer { .. } => 1.0,
        Holds::Head { .. } => tokens::MAP_HEAD,
        Holds::Values { .. } => tokens::MAP_VALUES,
    }
}

impl Small {
    fn high(&self) -> f32 {
        self.rows.iter().map(share).sum::<f32>() * self.unit
    }

    fn x(&self, frame: f64) -> f32 {
        let part = (frame - self.time.start.0 as f64) / self.length();
        self.room.left() + part as f32 * self.room.width()
    }

    fn frame(&self, x: f32) -> f64 {
        f64::from((x - self.room.left()) / self.room.width()) * self.length() + self.time.start.0 as f64
    }

    fn length(&self) -> f64 {
        (self.time.end - self.time.start).0.max(1) as f64
    }

    /// `up` = so far up from the lowest row in the timeline.
    fn y(&self, up: f32) -> f32 {
        let small = |h: &Holds| share(h) * self.unit;
        self.room.bottom() - rows::same_place(&self.rows, up, [&|h| h.height(self.row), &small], self.unit / self.row)
    }

    fn up(&self, y: f32) -> f32 {
        let small = |h: &Holds| share(h) * self.unit;
        let up = self.room.bottom() - y;
        rows::same_place(&self.rows, up, [&small, &|h| h.height(self.row)], self.row / self.unit)
    }

    /// The place in the timeline here, as [`Ask::Look`] has it.
    fn place(&self, at: Pos2) -> Ask {
        Ask::Look([self.frame(at.x), f64::from(self.up(at.y))])
    }

    /// What is seen of the timeline, no larger than the map.
    fn seen(&self, view: &View, [w, h]: Room) -> Rect {
        let across = [view.first, view.frame(w)].map(|f| self.x(f));
        let down = [view.base, view.base - h].map(|up| self.y(up));
        Rect::from_x_y_ranges(across[0]..=across[1], down[0]..=down[1]).intersect(self.room.expand(tokens::HAIRLINE))
    }

    /// Every layer, those in front last. One that solo hides stands on its track.
    fn tiles(&self, comp: &Comp) -> Vec<Tile> {
        let (mut of_layer, mut of_track) = (BTreeMap::new(), BTreeMap::new());
        let mut bottom = self.room.bottom();
        for holds in &self.rows {
            let top = bottom - share(holds) * self.unit;
            match holds {
                Holds::Layer { layer, .. } => drop(of_layer.insert(*layer, [top, bottom])),
                Holds::Clips { number, .. } | Holds::Head { number, .. } => {
                    of_track.insert(*number, [top, bottom]);
                }
                Holds::Values { .. } => {}
            }
            bottom = top;
        }
        let (mut out, mut tracks) = (Vec::new(), comp.by_track());
        for (number, track) in comp.tracks.iter().enumerate() {
            for layer in tracks.remove(&track.id).unwrap_or_default() {
                let Some([top, bottom]) = of_layer.get(&layer.id).or_else(|| of_track.get(&number)) else { continue };
                let [left, right] = [layer.span.start, layer.span.end].map(|f| self.x(f.0 as f64));
                let rect = Rect::from_min_max(pos2(left, *top), pos2(right.max(left + 2.0), *bottom));
                out.push(Tile { layer: Arc::clone(layer), rect });
            }
        }
        out
    }
}

impl Map {
    /// `groups` has the list of the same layers, and picks from it.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        comp: &Comp,
        now: Seen,
        groups: &mut Groups,
        page: Rect,
    ) -> Option<Ask> {
        let Seen { view, room, .. } = now;
        let mut rows = rows::list(&desk.app, comp);
        let used = view::used_tracks(comp);
        rows.retain(|h| h.number() < used);
        let inner = page.shrink(tokens::SPACE_2);
        let [least, most] = tokens::MAP_ROW;
        let unit = (inner.height() / rows.iter().map(share).sum::<f32>().max(1.0)).clamp(least, most);
        let time = view::extent(comp, comp.layers().map(AsRef::as_ref));
        let mut small = Small { rows, row: view.row, unit, time, room: inner };
        let high = small.high();
        scroll::down(ui, "map", |ui| {
            let size = vec2(page.width(), (high + 2.0 * tokens::SPACE_2).max(page.height()));
            let (space, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
            let corner = space.left_top() + vec2(tokens::SPACE_2, tokens::SPACE_2);
            small.room = Rect::from_min_size(corner, vec2(inner.width().max(1.0), high));
            let tiles = small.tiles(comp);
            let seen = small.seen(&view, room);
            if self.before.replace(view) != Some(view) {
                ui.scroll_to_rect(seen, None);
            }
            let hovered = response.hover_pos().filter(|_| self.held.is_none() && !menu::any_open(ui.ctx()));
            let over = hovered.and_then(|at| under(&tiles, at));
            draw(ui, desk, comp, &tiles, over.map(|t| t.layer.id));
            let playhead = small.x(desk.app.session.frame.0 as f64).round();
            standing_line(ui.painter(), playhead, space.top(), space.bottom(), tokens::accent());
            ui.painter().rect_filled(seen, tokens::SQUARE, tokens::faded(tokens::TEXT, tokens::MAP_SEEN));
            frame(ui.painter(), seen, tokens::SQUARE, tokens::TEXT);
            if let Some(tile) = over {
                let id = ui.scope_id().with(("tile", tile.layer.id));
                let name = app_labels::thing(desk.app.store.project(), Thing::Layer(tile.layer.id));
                tip(ui.interact(tile.rect, id, Sense::hover()), &name, None);
            }
            if let Some(at) = keys::menu_wanted(&response) {
                open_menu(ui, desk, comp, under(&tiles, at), at);
            }
            let clicked = response.interact_pointer_pos().filter(|_| response.clicked());
            let Some(at) = clicked else { return self.pull(ui, &small, &response, now, seen) };
            let Some(tile) = under(&tiles, at) else { return Some(small.place(at)) };
            let layer = tile.layer.id;
            if comp.is_locked(&tile.layer) {
                return Some(Ask::Layer(layer, Some(small.frame(at.x))));
            }
            groups.click(ui, desk, layer);
            groups.went.take().map(|l| Ask::Layer(l, Some(small.frame(at.x))))
        })
    }

    /// Taken beside the frame, the timeline comes to the pointer first.
    fn pull(&mut self, ui: &Ui, small: &Small, response: &Response, before: Seen, seen: Rect) -> Option<Ask> {
        let Seen { view, room: [w, h], .. } = before;
        let (from, now) = ui.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos()));
        if response.drag_started_by(PointerButton::Primary)
            && let Some(from) = from
        {
            let middle = pos2(small.x(view.frame(w / 2.0)), small.y(view.base - h / 2.0));
            let middle = if seen.contains(from) { middle } else { from };
            self.held = Some((middle - small.room.left_top(), before));
        }
        let (middle, before) = self.held?;
        if keys::cancelled(ui.ctx()) {
            self.held = None;
            return Some(Ask::Back(before.view, before.moved));
        }
        if !response.dragged_by(PointerButton::Primary) {
            self.held = None;
            return None;
        }
        // From where he took it, so that a map that scrolls under his hand does not run away with him.
        from.zip(now).map(|(from, now)| small.place(small.room.left_top() + middle + (now - from)))
    }
}

/// The layer in front there.
fn under(tiles: &[Tile], at: Pos2) -> Option<&Tile> {
    let near = |t: &&Tile| t.rect.expand2(vec2(tokens::HAIRLINE, 0.0)).contains(at);
    tiles.iter().rev().find(|t| t.rect.contains(at)).or_else(|| tiles.iter().rev().find(near))
}

fn draw(ui: &Ui, desk: &Desk, comp: &Comp, tiles: &[Tile], over: Option<LayerId>) {
    let is_picked = |t: &&Tile| desk.app.session.picked.contains(&t.layer.id);
    let (picked, others): (Vec<_>, Vec<_>) = tiles.iter().partition(is_picked);
    for (tile, picked) in others.iter().map(|t| (t, false)).chain(picked.iter().map(|t| (t, true))) {
        let (layer, rect) = (&tile.layer, tile.rect.shrink(tokens::HAIRLINE / 2.0));
        if !rect.intersects(ui.clip_rect()) {
            continue;
        }
        let plain = if picked { tokens::accent() } else { tokens::TEXT_MUTED };
        let color = clips::color_of(ui.ctx(), desk, layer).unwrap_or(plain);
        let full = picked || over == Some(layer.id);
        let color = if full { color } else { tokens::mix(color, tokens::MAP_FILL, tokens::surface()) };
        let color = match () {
            () if !desk.app.is_listed(layer.id) => tokens::faded(color, tokens::MAP_HIDDEN),
            () if comp.is_muted(layer) => tokens::faded(color, tokens::DISABLED),
            () => color,
        };
        ui.painter().rect_filled(rect, tokens::SQUARE, color);
        if picked {
            let edge = if desk.app.session.active == Some(layer.id) { tokens::TEXT } else { tokens::accent() };
            frame(ui.painter(), rect, tokens::SQUARE, edge);
        }
    }
}

/// The same menus as over the clips.
fn open_menu(ui: &Ui, desk: &mut Desk, comp: &Comp, on: Option<&Tile>, at: Pos2) {
    let Some(tile) = on else { return menu::open(ui.ctx(), on_nothing(), at, tokens::MENU_MIN_WIDTH) };
    if comp.is_locked(&tile.layer) {
        return;
    }
    if !desk.app.session.picked.contains(&tile.layer.id) {
        desk.app.pick_one(Some(tile.layer.id), false);
    }
    menu::open(ui.ctx(), on_clip(), at, tokens::MENU_MIN_WIDTH);
}
