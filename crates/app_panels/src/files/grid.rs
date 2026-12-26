//! The files as small pictures, with the folders over them.

use super::{FilesWindow, face};
use crate::media::grid::{picture_in, scrub, time_along};
use crate::media::thumbs;
use crate::media::thumbs::has_time;
use app_browse::Item;
use app_commands::browse::Face;
use app_commands::media::{places_of, short_time, split};
use app_time::Fps;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Stroke, StrokeKind, Ui, icons, paint, pos2, vec2};
use std::sync::Arc;

impl FilesWindow {
    pub(super) fn folder_tile(&mut self, ui: &mut Ui, desk: &mut Desk, item: &Arc<Item>, place: Rect) {
        let place = place.round();
        let response = ui.interact(place, ui.scope_id().with(("folder", &item.path)), Sense::click_and_drag());
        let is_picked = desk.app.browse.open.as_ref().is_some_and(|o| o.picked.contains(&item.path));
        let (fill, edge) = match (is_picked, response.hovered()) {
            (true, _) => (tokens::mix(tokens::accent(), tokens::TINT, tokens::floating()), tokens::accent()),
            (_, true) => (tokens::surface_overlay(), tokens::BORDER_CONTROL),
            _ => (tokens::surface_raised(), tokens::border()),
        };
        ui.painter().rect_filled(place, tokens::RADIUS, fill);
        paint::frame(ui.painter(), place, tokens::RADIUS, edge);
        let sign = pos2(place.left() + tokens::SPACE_2 + tokens::ICON / 2.0, place.center().y);
        icons::icon(ui.painter(), "bin", sign, tokens::ICON, tokens::TEXT_MUTED);
        let name = place.with_min_x(sign.x + tokens::ICON / 2.0 + tokens::SPACE_2);
        self.tile_name(ui, desk, item, name.with_max_x(place.right() - tokens::SPACE_2), is_picked);
        self.act(ui, desk, item, &response, place);
    }

    pub(super) fn tile(&mut self, ui: &mut Ui, desk: &mut Desk, item: &Arc<Item>, place: Rect) {
        let response = ui.interact(place, ui.scope_id().with(("tile", &item.path)), Sense::click_and_drag());
        let Some(open) = &desk.app.browse.open else { return };
        let (is_picked, is_welcome) = (open.picked.contains(&item.path), open.what.takes(item));
        let picture = picture_in(place);
        ui.scope(|ui| {
            if !is_welcome {
                ui.set_opacity(tokens::DISABLED);
            }
            let known = desk.app.browse.faces.of(item);
            let entry = if let Face::Known(entry) = &known { Some(entry.clone()) } else { None };
            let along = entry.as_ref().filter(|_| self.carried.is_none()).and_then(|e| scrub(ui, has_time(e), picture));
            face::draw(ui.painter(), desk, item, &known, picture, along, false);
            if let Some(entry) = &entry {
                let time = along.map_or_else(
                    || short_time(entry.seconds),
                    |t| time_along(entry.seconds, entry.fps.unwrap_or(Fps::FPS_25), t),
                );
                thumbs::badges(ui.painter(), entry, picture, &time);
            }
            if is_picked {
                let line = Stroke::new(tokens::MARKED, tokens::accent());
                ui.painter().rect_stroke(picture.expand(1.0), tokens::RADIUS, line, StrokeKind::Outside);
            } else {
                let color = if response.hovered() { tokens::BORDER_CONTROL } else { tokens::border() };
                paint::frame(ui.painter(), picture, tokens::RADIUS, color);
            }
            let name = Rect::from_min_size(
                picture.left_bottom() + vec2(2.0, tokens::SPACE_1),
                vec2(place.width() - 4.0, tokens::BADGE),
            );
            self.tile_name(ui, desk, item, name, is_picked);
        });
        self.act(ui, desk, item, &response, place);
    }

    fn tile_name(&mut self, ui: &mut Ui, desk: &mut Desk, item: &Item, rect: Rect, is_picked: bool) {
        if self.name_field(ui, desk, item, rect) {
            return;
        }
        let words = desk.app.browse.open.as_ref().map(|o| split(o.typed())).unwrap_or_default();
        let color = if is_picked { tokens::accent() } else { tokens::TEXT };
        let marks = places_of(&words, &item.name);
        paint::text_found(ui.painter(), rect, Align2::LEFT_CENTER, &item.name, (Type::Label, color), &marks);
    }
}
