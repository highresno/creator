//! The column with the names: a row for each track, with its switches, and the rows of values under it.

use super::rows::{Holds, Rows};
use super::sight::Sight;
use super::values;
use crate::layer_menus::{Colored, colors};
use app_commands::Switch;
use app_project::{Comp, Thing, Track};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::menu;
use app_ui_kit::paint::{bottom_line, text_in};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Color32, Desk, Id, LayerId, Order, PointerButton, Rect, Sense, Ui, UiBuilder, keys, pos2, rename, vec2,
};

fn list() -> Id {
    Id::unique("tracks_by_name")
}

pub fn colors_id() -> Id {
    Id::unique("track_colors")
}

/// While tracks are sorted: moves every row to where it is now. `carried` = the tracks that are on their way, counted
/// from the lowest.
pub fn sort(ui: &mut Ui, desk: &mut Desk, comp: &Comp, rows: &mut Rows, room: Rect, carried: &mut Vec<usize>) {
    // From the top down, as they stand: each track with the values under it.
    let numbers: Vec<_> = (0..comp.tracks.len()).rev().collect();
    let block = |number: &usize| {
        let own = rows.all.iter().filter(|r| r.holds.number() == *number);
        let (top, bottom) = own.fold((f32::MAX, f32::MIN), |(a, b), r| (a.min(r.top), b.max(r.top + r.height)));
        Rect::from_min_max(pos2(room.left(), room.top() + top), pos2(room.right(), room.top() + bottom))
    };
    let blocks: Vec<_> = numbers.iter().map(block).collect();
    // What shows where they land lies over the rows, which are drawn later.
    let over = LayerId::new(Order::Middle, list());
    let mut above = ui.new_child(UiBuilder::new().max_rect(room).layer_id(over));
    above.shrink_clip_rect(room);
    let order = reorder::run(&above, list(), Along::Y, &blocks);
    for ((number, from), to) in numbers.iter().zip(&blocks).zip(&order.places) {
        rows.slide(*number, to.top() - from.top());
    }
    let moved = std::mem::replace(carried, order.carried.iter().filter_map(|i| numbers.get(*i).copied()).collect());
    if let Some(dropped) = order.dropped {
        let from_below = dropped.iter().rev().filter_map(|i| numbers.get(*i));
        // Its place among those that stay.
        let at = from_below.take_while(|n| !moved.contains(n)).count();
        let ids: Vec<_> = moved.iter().filter_map(|n| comp.tracks.get(*n)).map(|t| t.id).collect();
        let done = desk.app.reorder_tracks(&ids, at);
        desk.check(done);
    }
}

/// The colour of a track over its ground: strong on the track, faint on the rows of values.
pub fn colored(track: Option<&Track>, amount: f32, under: Color32) -> Color32 {
    let color = track.and_then(|t| t.color.as_deref()).and_then(tokens::label);
    color.map_or(under, |color| tokens::mix(color, amount, under))
}

/// `front` = only the tracks that are carried, which are drawn last.
pub fn draw(ui: &mut Ui, desk: &mut Desk, sight: &Sight, room: Rect, carried: &[usize], front: bool) {
    let picked = desk.app.picked_tracks();
    for row in &sight.rows.all {
        if carried.contains(&row.holds.number()) != front {
            continue;
        }
        let rect = sight.strip(row).with_min_x(room.left()).with_max_x(room.right());
        if !rect.intersects(room) {
            continue;
        }
        match &row.holds {
            Holds::Clips { number, track, used } => {
                let track = track.and_then(|id| sight.comp.track(id));
                let on = track.is_some_and(|t| picked.contains(&t.id));
                name(ui, desk, sight, (*number, track, *used, on), rect);
            }
            Holds::Values { number, layer, row } => {
                let track = sight.comp.tracks.get(*number);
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

fn name(
    ui: &mut Ui,
    desk: &mut Desk,
    sight: &Sight,
    (number, track, used, on): (usize, Option<&Track>, bool, bool),
    rect: Rect,
) {
    let response = ui.interact(rect, ui.scope_id().with(("track", number)), Sense::click_and_drag());
    if used || on {
        let under = if on { tokens::surface_raised() } else { tokens::surface() };
        let under = if on { tokens::mix(tokens::ACCENT, tokens::TRACK_SELECTED_FILL, under) } else { under };
        ui.painter().rect_filled(rect, tokens::SQUARE, colored(track, tokens::TRACK_COLOR, under));
    } else if track.is_some_and(|t| t.color.is_some()) {
        ui.painter().rect_filled(rect, tokens::SQUARE, colored(track, tokens::TRACK_COLOR, tokens::bg()));
    }
    let line = if used { tokens::border() } else { tokens::faded(tokens::border(), tokens::EMPTY_LINE) };
    bottom_line(ui.painter(), rect, line);
    if on {
        ui.painter().rect_filled(rect.with_max_x(rect.left() + 2.0), tokens::SQUARE, tokens::ACCENT);
    }
    let words = rect.with_min_x(rect.left() + tokens::SPACE_2).with_max_x(rect.right() - 60.0);
    let Some(track) = track else {
        let words_of = format!("{}{}", app_labels::text("name.track"), number + 1);
        text_in(ui.painter(), words, Align2::LEFT_CENTER, &words_of, Type::Label, tokens::TEXT);
        return;
    };
    if used || track.muted || track.locked {
        switches(ui, desk, track, rect);
    }
    rename::name(ui, desk, Thing::Track(track.id), words, Type::Label, tokens::TEXT);
    let more = keys::adds_to_pick(ui.ctx());
    if response.clicked() || (response.drag_started_by(PointerButton::Primary) && !on) {
        desk.app.pick_tracks(&[track.id], more);
    }
    if !track.locked {
        let moves = |n: &usize| sight.comp.tracks.get(*n).is_some_and(|t| !t.locked);
        let all = desk.app.tracks_with(track.id);
        let numbers = (0..sight.comp.tracks.len()).rev().filter(moves);
        let places: Vec<_> =
            numbers.filter(|n| sight.comp.tracks.get(*n).is_some_and(|t| all.contains(&t.id))).collect();
        let last = sight.comp.tracks.len() - 1;
        let from_top: Vec<_> = places.iter().map(|n| last - n).collect();
        reorder::grab(list(), &response, last - number, &from_top);
    }
    if let Some(at) = keys::menu_wanted(&response) {
        if !on {
            desk.app.pick_tracks(&[track.id], false);
        }
        menu::open(ui.ctx(), colors_id(), at, tokens::MENU_MIN_WIDTH);
        ui.ctx().data_mut(|d| d.insert_temp(colors_id(), Some(track.id)));
    }
}

/// Hide and lock, for all picked tracks when this is one of them.
fn switches(ui: &Ui, desk: &mut Desk, track: &Track, rect: Rect) {
    let button =
        |right: f32| Rect::from_center_size(pos2(rect.right() - right, rect.center().y - 0.5), vec2(20.0, 20.0));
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
        let response = sign.show(ui, ui.scope_id().with((words, track.id)), button(right));
        if tip(response, app_labels::text(words), None).clicked() {
            let done = desk.app.toggle_tracks(&desk.app.tracks_with(track.id), switch);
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
        if of_track.is_some() {
            m.command(desk, "track.rename");
            m.command(desk, "name.number");
            m.line();
        }
        let picked = desk.app.picked_tracks();
        let comp = desk.app.comp();
        let now = comp.and_then(|c| c.track(of_track.or(picked.first().copied())?)?.color.clone());
        colors(ui.ctx(), m, desk, Colored::Tracks, now.as_deref());
    });
}
