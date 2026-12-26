//! The assets as small pictures that fill the width, and what a click, a drag and the right button do to them.

use super::menus::Which;
use super::{Assets, kind_icon, named, on_their_way, picture};
use crate::beside::quiet_icon;
use crate::media::grid::{Tiles, edge, name_under, next_tile, picture_in, scrub, time_along};
use crate::media::thumbs;
use crate::picking_box::Boxed;
use app_commands::Pick;
use app_commands::media::{places_of, short_time};
use app_ui_kit::pointer::{Listed, listed};
use app_ui_kit::tokens::Type;
use app_ui_kit::{
    Align2, Desk, PointerButton, Rect, Response, Sense, Ui, Vec2, carry, keys, paint, rename, tokens, vec2,
};
use std::sync::Arc;

impl Assets {
    pub(super) fn middle(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.ground(ui, desk, rect);
        self.move_around(ui, desk, rect);
        let tiles = tiles(desk, rect);
        for (n, number) in self.seen.clone().iter().enumerate() {
            let place = tiles.place(n).translate(rect.min.to_vec2() - self.scrolled());
            if place.bottom() >= rect.top() && place.top() <= rect.bottom() {
                self.tile(ui, desk, number, place);
            }
        }
        if let Some(boxed) = self.boxed.take() {
            let mut picked = std::mem::take(&mut desk.app.session.assets.picked);
            let of_all = self.seen.iter().enumerate();
            self.boxed = boxed.draw(ui, rect, self.scrolled(), &mut picked, |drawn| {
                of_all
                    .filter(|(n, _)| tiles.place(*n).intersects(drawn))
                    .map(|(_, number)| Arc::clone(number))
                    .collect()
            });
            desk.app.session.assets.picked = picked;
        }
        if self.seen.is_empty() {
            let is_search = !desk.app.session.assets.words.trim().is_empty();
            quiet_icon(ui, rect, if is_search { "search" } else { "panel_assets" }, tokens::ICON_EMPTY);
        }
    }

    fn scrolled(&self) -> Vec2 {
        vec2(0.0, self.moved)
    }

    fn ground(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let response = ui.interact(rect, ui.scope_id().with("background"), Sense::click_and_drag());
        let began = Boxed::begin(ui, &response, self.scrolled(), &desk.app.session.assets.picked);
        self.boxed = began.or(self.boxed.take());
        if response.clicked() && !keys::adds_to_pick(ui.ctx()) {
            desk.app.session.assets.picked.clear();
        }
        if let Some(at) = keys::menu_wanted(&response) {
            self.menus.open(ui.ctx(), Which::Empty, at);
        }
    }

    /// The wheel and the middle button.
    fn move_around(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        match listed(ui, rect) {
            Some(Listed::By(by)) => self.moved -= by.y,
            Some(Listed::Size(notches, _)) => {
                let view = &mut desk.app.session.assets.view;
                view.tile = next_tile(rect.width(), view.tile, notches > 0.0).unwrap_or(view.tile);
            }
            None => {}
        }
        if let Some(n) = self.reveal.take().and_then(|wanted| self.seen.iter().position(|n| *n == wanted)) {
            let place = tiles(desk, rect).place(n);
            let lowest = place.bottom() + tokens::SPACE_3 - rect.height();
            self.moved = self.moved.max(lowest).min(place.top() - tokens::SPACE_3);
        }
        let most = tiles(desk, rect).height(self.seen.len()) - rect.height();
        self.moved = self.moved.clamp(0.0, most.max(0.0));
    }

    fn tile(&mut self, ui: &mut Ui, desk: &mut Desk, number: &Arc<str>, place: Rect) {
        let Some(kept) = desk.app.library.get(number).cloned() else { return };
        let response = ui.interact(place, ui.scope_id().with(("tile", number)), Sense::click_and_drag());
        let is_picked = desk.app.session.assets.picked.contains(number);
        let shown = picture_in(place);
        let time = kept.comp().map(|c| (c.fps.seconds(c.range.end - c.range.start), c.fps));
        let along = scrub(ui, time.is_some(), shown);
        picture::picture(ui.painter(), desk, number, &kept, shown, along);
        thumbs::sign(ui.painter(), shown, Align2::LEFT_BOTTOM, kind_icon(kept.kind()));
        if kept.about.favorite {
            thumbs::sign(ui.painter(), shown, Align2::RIGHT_TOP, "favorite");
        }
        if let Some((seconds, fps)) = time {
            let words = along.map_or_else(|| short_time(seconds), |t| time_along(seconds, fps, t));
            thumbs::words(ui.painter(), shown, Align2::RIGHT_BOTTOM, &words);
        }
        edge(ui, shown, is_picked, response.hovered());
        let color = if is_picked { tokens::accent() } else { tokens::TEXT };
        let (row, name) = (name_under(shown), kept.name());
        let writes = rename::is_writing_word(ui.ctx());
        if let Some(typed) = rename::word(ui, named(number), &name, row, Type::Label, color) {
            let done = desk.app.rename_asset(number, &typed);
            desk.check(done);
        }
        let on_name = writes || rename::is_writing_word(ui.ctx());
        if !on_name {
            let found = places_of(&app_commands::media::split(&desk.app.session.assets.words), &name);
            paint::text_found(ui.painter(), row, Align2::LEFT_CENTER, &name, (Type::Label, color), &found);
        }
        self.item(ui, desk, number, &response, on_name);
    }

    fn item(&mut self, ui: &Ui, desk: &mut Desk, number: &Arc<str>, response: &Response, on_name: bool) {
        if response.clicked() {
            let how = match (keys::fine(ui.ctx()), keys::in_steps(ui.ctx())) {
                (true, keep) => Pick::UpTo { keep },
                (false, true) => Pick::Toggle,
                (false, false) => Pick::Only,
            };
            desk.app.pick_asset(number, how, &self.seen);
        }
        let menu = keys::menu_wanted(response);
        let is_picked = desk.app.session.assets.picked.contains(number);
        if !is_picked && (menu.is_some() || response.drag_started_by(PointerButton::Primary)) {
            desk.app.pick_asset(number, Pick::Only, &[]);
        }
        if response.double_clicked() && !on_name && !keys::adds_to_pick(ui.ctx()) {
            desk.run("asset.insert");
        }
        if let Some(at) = menu {
            self.menus.open(ui.ctx(), Which::Items, at);
        }
        carry::take_assets(response, || on_their_way(desk, desk.app.picked_assets()));
    }
}

fn tiles(desk: &Desk, rect: Rect) -> Tiles {
    Tiles::new(rect.width(), desk.app.session.assets.view.tile, false)
}
