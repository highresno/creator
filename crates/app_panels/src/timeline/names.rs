//! The column with the names: a row for each track, with its switches, and under it the rows of its layers when it is
//! open, and those of values.

use super::rows::{Block, Holds, Row, Rows, on_track};
use super::sight::{Clip, Sight};
use super::{on_clip, values};
use crate::layer_menus::{Colored, colors};
use app_commands::{Mode, Switch};
use app_project::{Between, Comp, LayerId, Thing, Track};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::menu;
use app_ui_kit::paint::{bottom_line, text_in};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Color32, Desk, Id, LayerId as Above, Order, PointerButton, Rect, Sense, Ui, UiBuilder, keys, pos2, rename,
    vec2,
};

fn list() -> Id {
    Id::unique("tracks_by_name")
}

pub fn colors_id() -> Id {
    Id::unique("track_colors")
}

/// While rows are sorted: moves every one to where it is now. Gives whether something is on its way.
pub fn sort(ui: &mut Ui, desk: &mut Desk, comp: &Comp, rows: &mut Rows, room: Rect) -> bool {
    let blocks = rows.blocks();
    let places: Vec<_> = blocks.iter().map(|b| rows.place_of(room, *b)).collect();
    // What shows where they land lies over the rows, which are drawn later.
    let over = Above::new(Order::Middle, list());
    let mut above = ui.new_child(UiBuilder::new().max_rect(room).layer_id(over));
    above.shrink_clip_rect(room);
    let was = reorder::carried(ui.ctx(), list()).unwrap_or_default();
    let order = reorder::run(&above, list(), Along::Y, &places);
    for (i, ((block, from), to)) in blocks.iter().zip(&places).zip(&order.places).enumerate() {
        rows.slide(*block, to.top() - from.top(), order.carried.contains(&i));
    }
    if let Some(dropped) = order.dropped {
        // What he let go of lies under this one now.
        let first = dropped.iter().position(|i| was.contains(i)).and_then(|at| at.checked_sub(1));
        let over = first.and_then(|at| dropped.get(at)).and_then(|i| blocks.get(*i)).copied();
        let moved: Vec<_> = was.iter().filter_map(|i| blocks.get(*i)).copied().collect();
        drop_blocks(desk, comp, &moved, over);
    }
    !order.carried.is_empty()
}

/// Layers go where he let go of them. So do tracks between the rows of another one; else they change places.
fn drop_blocks(desk: &mut Desk, comp: &Comp, moved: &[Block], over: Option<Block>) {
    let track = |n: usize| comp.tracks.get(n);
    let to = match over {
        None => Between::Tracks(comp.tracks.len()),
        Some(Block::Track(n) | Block::Under(n)) => Between::Tracks(n),
        Some(Block::Head(n) | Block::Layer(n, _)) => {
            let Some(track) = track(n) else { return };
            let stack = comp.stack(track.id);
            let own = |l: &&std::sync::Arc<app_project::Layer>| over == Some(Block::Layer(n, l.id));
            match track.locked {
                true => Between::Tracks(n),
                false => Between::Layers(track.id, stack.iter().position(own).unwrap_or(stack.len())),
            }
        }
    };
    let whole: Vec<_> = moved
        .iter()
        .filter_map(|b| if let Block::Track(n) | Block::Head(n) = b { track(*n) } else { None })
        .filter(|t| !t.locked)
        .map(|t| t.id)
        .collect();
    let has_track = |n: usize| track(n).is_some_and(|t| whole.contains(&t.id));
    let done = match to {
        Between::Tracks(under) if moved.iter().all(|b| has_track(b.number())) => {
            // Its place among those that stay.
            let at = comp.tracks.iter().take(under).filter(|t| !whole.contains(&t.id)).count();
            desk.app.reorder_tracks(&whole, at)
        }
        _ => {
            let mut layers: Vec<LayerId> = whole.iter().flat_map(|t| comp.stack(*t)).map(|l| l.id).collect();
            layers.extend(moved.iter().filter_map(|b| if let Block::Layer(_, l) = b { Some(*l) } else { None }));
            // The picked ones on tracks that are closed have no row to carry, and come along all the same.
            let picked = desk.app.targets();
            if layers.iter().any(|l| picked.contains(l)) {
                layers.extend(picked);
            }
            layers.sort_unstable();
            layers.dedup();
            desk.app.put_layers(&layers, to)
        }
    };
    desk.check(done);
}

/// The colour of a track over its ground: strong on the track, faint on the rows of values.
pub fn colored(track: Option<&Track>, amount: f32, under: Color32) -> Color32 {
    let color = track.and_then(|t| t.color.as_deref()).and_then(tokens::label);
    color.map_or(under, |color| tokens::mix(color, amount, under))
}

/// `front` = only the rows that are carried, which are drawn last.
pub fn draw(ui: &mut Ui, desk: &mut Desk, sight: &Sight, room: Rect, front: bool) {
    let picked = desk.app.picked_tracks();
    for row in sight.rows.all.iter().filter(|r| r.carried == front) {
        let rect = sight.strip(row).with_min_x(room.left()).with_max_x(room.right());
        if !rect.intersects(room) {
            continue;
        }
        let track = sight.comp.tracks.get(row.holds.number());
        let on = track.is_some_and(|t| picked.contains(&t.id));
        match &row.holds {
            Holds::Clips { used, .. } => name(ui, desk, sight, (row, track, *used, on), rect),
            Holds::Head { .. } => name(ui, desk, sight, (row, track, true, on), rect),
            Holds::Layer { layer, .. } => {
                if let Some(clip) = sight.clip(*layer) {
                    of_layer(ui, desk, sight, (row, track, clip), rect);
                }
            }
            Holds::Values { layer, row, .. } => {
                let ground = colored(track, tokens::TRACK_COLOR_ROW, tokens::surface());
                ui.painter().rect_filled(rect, tokens::SQUARE, ground);
                bottom_line(ui.painter(), rect, tokens::border());
                if let Some(clip) = sight.clip(*layer) {
                    values::name(ui, desk, sight, clip, row, rect);
                }
            }
        }
    }
}

/// Lets the row of a block be dragged, with the others that come along.
fn grab(sight: &Sight, response: &app_ui_kit::Response, own: Block, comes: impl Fn(Block) -> bool) {
    let blocks = sight.rows.blocks();
    let Some(index) = blocks.iter().position(|b| *b == own) else { return };
    let along: Vec<_> = (0..blocks.len()).filter(|i| blocks.get(*i).is_some_and(|b| comes(*b))).collect();
    reorder::grab(list(), response, index, &along);
}

/// The ground of a name, brighter when it is picked.
fn ground(ui: &Ui, track: Option<&Track>, on: bool, rect: Rect) {
    let under = if on { tokens::surface_raised() } else { tokens::surface() };
    let under = if on { tokens::mix(tokens::accent(), tokens::TRACK_SELECTED_FILL, under) } else { under };
    ui.painter().rect_filled(rect, tokens::SQUARE, colored(track, tokens::TRACK_COLOR, under));
}

fn picked_line(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect.with_max_x(rect.left() + 2.0), tokens::SQUARE, tokens::accent());
}

/// A button in the row, so far from its right end.
fn button_at(rect: Rect, right: f32) -> Rect {
    Rect::from_center_size(pos2(rect.right() - right, rect.center().y - 0.5), vec2(20.0, 20.0))
}

/// From the left edge to the name: the arrow of a track with several layers stands there.
const ARROW: f32 = tokens::SPACE_1 + tokens::ICON_SMALL + tokens::SPACE_1;

fn name(
    ui: &mut Ui,
    desk: &mut Desk,
    sight: &Sight,
    (row, track, used, on): (&Row, Option<&Track>, bool, bool),
    rect: Rect,
) {
    let number = row.holds.number();
    let response = ui.interact(rect, ui.scope_id().with(("track", number)), Sense::click_and_drag());
    if used || on {
        ground(ui, track, on, rect);
    } else if track.is_some_and(|t| t.color.is_some()) {
        ui.painter().rect_filled(rect, tokens::SQUARE, colored(track, tokens::TRACK_COLOR, tokens::bg()));
    }
    let line = if used { tokens::border() } else { tokens::faded(tokens::border(), tokens::EMPTY_LINE) };
    bottom_line(ui.painter(), rect, line);
    if on {
        picked_line(ui, rect);
    }
    let words = rect.with_min_x(rect.left() + ARROW).with_max_x(rect.right() - 60.0);
    let Some(track) = track else {
        let words_of = format!("{}{}", app_labels::text("name.track"), number + 1);
        text_in(ui.painter(), words, Align2::LEFT_CENTER, &words_of, Type::Label, tokens::TEXT);
        return;
    };
    if used || track.muted || track.locked {
        switches(ui, desk, track, rect);
    }
    let is_open = matches!(row.holds, Holds::Head { .. });
    let layers = on_track(&desk.app, &sight.comp, track.id);
    if is_open || layers.len() > 1 {
        arrow(ui, desk, track, is_open, rect);
    }
    // One that holds a single layer is that layer, as in After Effects, until he gives the track a name.
    let single =
        layers.first().filter(|_| layers.len() == 1 && track.name.is_none() && desk.app.mode() == Mode::Composite);
    let own = Thing::Track(track.id);
    let named = single.filter(|_| !rename::is_renaming(ui.ctx(), own)).map_or(own, |l| Thing::Layer(l.id));
    rename::name(ui, desk, named, words, Type::Label, tokens::TEXT);
    let more = keys::adds_to_pick(ui.ctx());
    if response.clicked() || (response.drag_started_by(PointerButton::Primary) && !on) {
        desk.app.pick_tracks(&[track.id], more);
    }
    if !track.locked {
        let all = desk.app.tracks_with(track.id);
        let moves = |n: usize| sight.comp.tracks.get(n).is_some_and(|t| !t.locked && all.contains(&t.id));
        let own = if is_open { Block::Head(number) } else { Block::Track(number) };
        grab(sight, &response, own, |b| moves(b.number()) && !matches!(b, Block::Under(_)));
    }
    if let Some(at) = keys::menu_wanted(&response) {
        if !on {
            desk.app.pick_tracks(&[track.id], false);
        }
        menu::open(ui.ctx(), colors_id(), at, tokens::MENU_MIN_WIDTH);
        ui.ctx().data_mut(|d| d.insert_temp(colors_id(), Some(track.id)));
    }
}

/// Opens the track to a row for each layer, or closes it.
fn arrow(ui: &Ui, desk: &mut Desk, track: &Track, is_open: bool, rect: Rect) {
    let middle = pos2(rect.left() + tokens::SPACE_1 + tokens::ICON_SMALL / 2.0, rect.center().y - 0.5);
    let place = Rect::from_center_size(middle, vec2(tokens::ICON_SMALL + tokens::SPACE_1, 20.0));
    let sign = Button::new(if is_open { "chevron_down" } else { "chevron_right" }).icon_size(tokens::ICON_SMALL);
    let response = sign.show(ui, ui.scope_id().with(("open", track.id)), place);
    let words = if is_open { "timeline.close_track" } else { "timeline.open_track" };
    if tip(response, app_labels::text(words), None).clicked() {
        desk.app.toggle_open(track.id);
    }
}

/// The row of one layer of an open track.
fn of_layer(
    ui: &mut Ui,
    desk: &mut Desk,
    sight: &Sight,
    (row, track, clip): (&Row, Option<&Track>, &Clip),
    rect: Rect,
) {
    let layer = clip.layer.id;
    let response = ui.interact(rect, ui.scope_id().with(("layer", layer)), Sense::click_and_drag());
    ground(ui, track, clip.picked, rect);
    bottom_line(ui.painter(), rect, tokens::border());
    if clip.picked {
        picked_line(ui, rect);
    }
    let middle = rect.left() + tokens::SPACE_1 + tokens::ICON_SMALL / 2.0;
    app_ui_kit::paint::standing_line(ui.painter(), middle, rect.top(), rect.bottom(), tokens::border());
    let muted = clip.layer.muted;
    let sign = Button::new(if muted { "eye_off" } else { "eye" }).on(muted).icon_size(tokens::ICON_SMALL);
    let eye = sign.show(ui, ui.scope_id().with(("layer_eye", layer)), button_at(rect, 19.0));
    let words = app_labels::text(if muted { "timeline.show_layer" } else { "timeline.hide_layer" });
    if tip(eye, words, None).clicked() && !clip.locked {
        let done = desk.app.toggle_layer(layer);
        desk.check(done);
    }
    let words = rect.with_min_x(rect.left() + ARROW + tokens::SPACE_2).with_max_x(rect.right() - 34.0);
    let color = if clip.muted { tokens::faded(tokens::TEXT, tokens::DISABLED) } else { tokens::TEXT };
    rename::name(ui, desk, Thing::Layer(layer), words, Type::Small, color);
    if clip.locked {
        return;
    }
    if response.clicked() || (response.drag_started_by(PointerButton::Primary) && !clip.picked) {
        desk.app.pick_one(Some(layer), keys::adds_to_pick(ui.ctx()));
    }
    let picked = desk.app.targets();
    let comes = |b: Block| matches!(b, Block::Layer(_, l) if l == layer || clip.picked && picked.contains(&l));
    grab(sight, &response, Block::Layer(row.holds.number(), layer), comes);
    if let Some(at) = keys::menu_wanted(&response) {
        if !clip.picked {
            desk.app.pick_one(Some(layer), false);
        }
        menu::open(ui.ctx(), on_clip(), at, tokens::MENU_MIN_WIDTH);
    }
}

/// Hide and lock, for all picked tracks when this is one of them.
fn switches(ui: &Ui, desk: &mut Desk, track: &Track, rect: Rect) {
    let both = [
        (Switch::Hidden, if track.muted { "eye_off" } else { "eye" }, 43.0),
        (Switch::Locked, if track.locked { "locked" } else { "unlocked" }, 19.0),
    ];
    for (switch, sign, right) in both {
        let on = switch.read(track);
        let words = match (switch, on) {
            (Switch::Hidden, true) => "timeline.show_track",
            (Switch::Hidden, false) => "timeline.hide_track",
            (Switch::Locked, true) => "timeline.unlock_track",
            (Switch::Locked, false) => "timeline.lock_track",
        };
        let sign = Button::new(sign).on(on).icon_size(tokens::ICON_SMALL);
        let response = sign.show(ui, ui.scope_id().with((words, track.id)), button_at(rect, right));
        if tip(response, app_labels::text(words), None).clicked() {
            let done = desk.app.toggle_track(track.id, switch);
            desk.check(done);
        }
    }
}

/// The colours alone, for the picked tracks.
pub fn open_colors(ctx: &app_ui_kit::Context, at: app_ui_kit::Pos2) {
    ctx.data_mut(|d| d.insert_temp(colors_id(), None::<app_project::TrackId>));
    menu::open(ctx, colors_id(), at, tokens::MENU_MIN_WIDTH);
}

/// After all panels: the menu of a track, and the list of colours a command asks for.
pub fn menus(ui: &Ui, desk: &mut Desk) {
    let of_track = ui.ctx().data(|d| d.get_temp::<Option<app_project::TrackId>>(colors_id())).flatten();
    menu::show(ui.ctx(), colors_id(), |m| {
        let picked = desk.app.picked_tracks();
        if of_track.is_some() {
            m.command(desk, "track.open");
            m.command(desk, "track.rename");
            if picked.len() > 1 {
                m.command(desk, "name.number");
            }
            m.line();
        }
        let comp = desk.app.comp();
        let now = comp.and_then(|c| c.track(of_track.or(picked.first().copied())?)?.color.clone());
        colors(ui.ctx(), m, desk, Colored::Tracks, now.as_deref());
    });
}
