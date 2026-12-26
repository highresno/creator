//! Markers: a triangle on the bottom edge of the ruler or of a clip, with a bar when it has a length.

use super::sight::Sight;
use crate::layer_menus::{Colored, colors};
use app_commands::keys::key_of;
use app_project::{Marker, MarkerId, Thing};
use app_time::Fps;
use app_ui_kit::icons::icon;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{standing_line, text, text_in, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, keys, pos2, rename, vec2};
use std::collections::BTreeSet;

/// What the menu of a marker is about.
pub fn menu_id() -> Id {
    Id::unique("marker_menu")
}

pub fn colors_id() -> Id {
    Id::unique("marker_colors")
}

pub fn list_id() -> Id {
    Id::unique("marker_list")
}

fn color(marker: &Marker) -> Color32 {
    marker.color.as_deref().and_then(tokens::label).unwrap_or(tokens::accent())
}

/// `rect` = from its frame to its end. On a clip its name has no ground of its own.
pub fn draw(ui: &mut Ui, desk: &mut Desk, marker: &Marker, rect: Rect, on_clip: bool) {
    let picked = desk.app.session.timeline.markers.contains(&marker.id);
    let (sign, words) = if picked { (tokens::TEXT, tokens::TEXT) } else { (color(marker), tokens::TEXT_MUTED) };
    let words = if on_clip { tokens::TEXT } else { words };
    let (half, bottom, long) = (tokens::MARKER / 2.0, rect.bottom(), rect.width() > 0.0);
    if long {
        let bar = rect.with_min_y(bottom - tokens::MARKER_BAR);
        ui.painter().rect_filled(bar, tokens::SQUARE, tokens::faded(sign, tokens::MARKER_BAR_FILL));
    }
    let top = bottom - tokens::MARKER;
    let corners = vec![pos2(rect.left() - half, top), pos2(rect.left() + half, top), pos2(rect.left(), bottom)];
    ui.painter().add(Shape::convex_polygon(corners, sign, Stroke::NONE));
    if long || picked {
        let middle = if long { rect.right() } else { rect.left() + half + tokens::MARKER_HANDLE / 2.0 };
        standing_line(ui.painter(), middle - 0.5, rect.top() + 2.0, bottom, sign);
    }
    let place = Rect::from_min_size(
        pos2(rect.left() + half + 4.0, rect.top() - 2.0),
        vec2(tokens::MARKER_NAME, tokens::MARKER_HEIGHT - 2.0),
    );
    let thing = Thing::Marker(marker.id);
    if marker.name.is_none() && !rename::is_renaming(ui.ctx(), thing) {
        return;
    }
    if rename::over(ui, desk, thing, place, Type::Small) {
        return;
    }
    let name = app_labels::thing(desk.app.store.project(), thing);
    if !on_clip {
        let wide = width(ui.painter(), &name, Type::Small).min(tokens::MARKER_NAME) + 4.0;
        let under = place.with_max_x(place.left() + wide).translate(vec2(-2.0, 0.0));
        ui.painter().rect_filled(under, tokens::SQUARE, tokens::surface());
    }
    text_in(ui.painter(), place, Align2::LEFT_CENTER, &name, Type::Small, words);
}

/// The lines of the comp's markers through all tracks.
pub fn lines(ui: &Ui, desk: &Desk, sight: &Sight) {
    let (painter, room) = (ui.painter(), sight.room);
    for marker in &sight.comp.markers {
        let picked = desk.app.session.timeline.markers.contains(&marker.id);
        let color = if picked { tokens::TEXT } else { color(marker) };
        let (left, right) = (sight.at(marker.frame), sight.at(marker.end()));
        if right > left {
            let band = room.with_min_x(left).with_max_x(right);
            painter.rect_filled(band, tokens::SQUARE, tokens::faded(color, tokens::MARKER_BAND));
            standing_line(painter, right, room.top(), room.bottom(), tokens::faded(color, tokens::MARKER_LINE));
        }
        standing_line(painter, left, room.top(), room.bottom(), tokens::faded(color, tokens::MARKER_LINE));
    }
}

/// The right button on a marker: it is picked first, unless it already is, and so is the clip it is on. What the menu
/// says about clips is then about that one, or all picked ones.
pub fn open_menu(ui: &Ui, desk: &mut Desk, marker: MarkerId, at: Pos2) {
    let on = desk.app.store.project().marker(marker).and_then(|(_, layer)| layer.map(|l| l.id));
    if let Some(layer) = on.filter(|l| !desk.app.session.picked.contains(l)) {
        let markers = std::mem::take(&mut desk.app.session.timeline.markers);
        desk.app.pick_one(Some(layer), false);
        desk.app.session.timeline.markers = markers;
    }
    if !desk.app.session.timeline.markers.contains(&marker) {
        desk.app.pick_marker(marker, false);
    }
    ui.ctx().data_mut(|d| d.insert_temp(menu_id(), marker));
    menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
}

/// After all panels: the menu, the list of colours and the list of all markers.
pub fn menus(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), menu_id(), |m| {
        let Some(id) = ui.ctx().data(|d| d.get_temp::<MarkerId>(menu_id())) else { return };
        let words = app_labels::text("menu.rename");
        let row = Row { words, icon: Some("rename"), key: key_of("marker.rename"), ..Row::default() };
        if m.row(&row) == Pointed::Chosen {
            rename::start(ui.ctx(), desk, Thing::Marker(id));
        }
        m.submenu(&Row { words: app_labels::text("menu.label"), ..Row::default() }, |m| pick_color(ui, desk, m));
        if m.row(&Row { words: app_labels::text("menu.go_here"), ..Row::default() }) == Pointed::Chosen {
            go(desk, id);
        }
        m.command(desk, "marker.range");
        let picked = desk.app.picked_markers();
        let long = picked.iter().any(|m| m.length > app_time::Frame(0));
        let row = Row { words: app_labels::text("menu.remove_length"), grey: !long, ..Row::default() };
        if m.row(&row) == Pointed::Chosen {
            let done = desk.app.clear_marker_length(&picked.iter().map(|m| m.id).collect::<Vec<_>>());
            desk.check(done);
        }
        m.line();
        let red = Row { danger: true, ..Row::default() };
        m.command_row(desk, "marker.delete", &red);
        let on_clip = desk.app.store.project().marker(id).is_some_and(|(_, layer)| layer.is_some());
        m.command_row(desk, if on_clip { "marker.delete_clips" } else { "marker.delete_comp" }, &red);
    });
    menu::show(ui.ctx(), colors_id(), |m| pick_color(ui, desk, m));
    menu::show(ui.ctx(), list_id(), |m| {
        let Some(fps) = desk.app.comp().map(|c| c.fps) else { return };
        for marker in desk.app.shown_markers() {
            let [own, on] = words(desk, marker.id);
            let time = app_time::format_timecode(marker.frame, fps);
            let swatch = marker.color.as_deref().and_then(tokens::label);
            let words = own + &on;
            if m.row(&Row { words: &words, swatch, key: Some(&time), ..Row::default() }) == Pointed::Chosen {
                desk.app.pick_marker(marker.id, false);
                go(desk, marker.id);
            }
        }
    });
}

/// What a marker is called in a list, and what it stands on when that is a layer.
fn words(desk: &Desk, marker: MarkerId) -> [String; 2] {
    let project = desk.app.store.project();
    let own = app_labels::thing(project, Thing::Marker(marker));
    let own = if own.is_empty() { app_labels::text("name.marker").to_owned() } else { own };
    let layer = project.marker(marker).and_then(|(_, layer)| layer.map(|l| l.id));
    let on = layer.map(|l| format!(" \u{b7} {}", app_labels::thing(project, Thing::Layer(l))));
    [own, on.unwrap_or_default()]
}

/// All markers under each other, in the order of time. Gives the one he clicked.
pub fn list(ui: &mut Ui, desk: &mut Desk, fps: Fps) -> Option<MarkerId> {
    let (row, all) = (tokens::CONTROL_SMALL, desk.app.all_markers());
    let shown: BTreeSet<_> = desk.app.shown_markers().iter().map(|m| m.id).collect();
    let size = vec2(ui.available_width(), row * all.len() as f32);
    let (space, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut went = None;
    for (n, marker) in all.iter().enumerate() {
        let rect = Rect::from_min_size(space.left_top() + vec2(0.0, row * n as f32), vec2(size.x, row));
        if !rect.intersects(ui.clip_rect()) {
            continue;
        }
        let response = ui.interact(rect, ui.scope_id().with(("marker", marker.id)), Sense::click());
        let picked = desk.app.session.timeline.markers.contains(&marker.id);
        if picked {
            ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::accent(), tokens::TINT));
        } else if response.hovered() {
            ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface_raised());
        }
        let shade = |c| if shown.contains(&marker.id) { c } else { tokens::faded(c, tokens::DISABLED) };
        let ink = shade(if picked { tokens::accent() } else { tokens::TEXT });
        let room = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        icon(
            ui.painter(),
            "command.km.marker",
            room.left_center() + vec2(tokens::ICON / 2.0, 0.0),
            tokens::ICON,
            shade(color(marker)),
        );
        let time = app_time::format_timecode(marker.frame, fps);
        text(ui.painter(), room.right_center(), Align2::RIGHT_CENTER, &time, Type::Number, tokens::TEXT_MUTED);
        let end = room.right() - width(ui.painter(), &time, Type::Number) - tokens::SPACE_2;
        let name = room.with_min_x(room.left() + tokens::ICON + tokens::SPACE_2).with_max_x(end);
        if !rename::over(ui, desk, Thing::Marker(marker.id), name, Type::Label) {
            let [own, on] = words(desk, marker.id);
            let after = text_in(ui.painter(), name, Align2::LEFT_CENTER, &own, Type::Label, ink).right();
            if after < name.right() {
                let rest = name.with_min_x(after);
                text_in(ui.painter(), rest, Align2::LEFT_CENTER, &on, Type::Label, tokens::TEXT_MUTED);
            }
        }
        if response.clicked() {
            desk.app.pick_marker(marker.id, keys::in_steps(ui.ctx()));
            // With Ctrl he may have let go of it.
            if desk.app.session.timeline.markers.contains(&marker.id) {
                go(desk, marker.id);
                went = Some(marker.id);
            }
        }
        if let Some(at) = keys::menu_wanted(&response) {
            open_menu(ui, desk, marker.id, at);
        }
    }
    went
}

fn pick_color(ui: &Ui, desk: &mut Desk, m: &mut menu::Menu<'_>) {
    let now = desk.app.picked_markers().first().and_then(|m| m.color.clone());
    colors(ui.ctx(), m, desk, Colored::Markers, now.as_deref());
}

/// The playhead to a marker.
pub fn go(desk: &mut Desk, marker: MarkerId) {
    let frame = desk.app.store.project().marker(marker).map(|(m, _)| m.frame);
    if let Some(frame) = frame {
        desk.app.session.playing = false;
        desk.app.go_to(frame);
    }
}
