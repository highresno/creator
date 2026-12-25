//! The bins, the smart bins and the places that are always there.

use super::Media;
use super::menus::Which;
use app_commands::MediaPlace;
use app_labels::{of, text};
use app_project::{BinId, Thing};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::tokens::Type;
use app_ui_kit::{
    Align2, Desk, Rect, Response, Sense, Ui, carry, icons, keys, paint, pos2, rename, scroll, tokens, vec2,
};

/// One row: a place to look in.
struct Row<'a> {
    place: MediaPlace,
    icon: &'a str,
    /// The left edge of the icon.
    from: f32,
}

const SMALL: f32 = 20.0;

impl Media {
    pub(super) fn side(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let ground = ui.interact(ui.max_rect(), ui.scope_id().with("ground"), Sense::click());
        if let Some(at) = keys::menu_wanted(&ground) {
            self.menus.open(ui.ctx(), Which::Side, at);
        }
        let mut inside = ui.new_child(app_ui_kit::UiBuilder::new().max_rect(room).id_salt("places"));
        inside.shrink_clip_rect(room.expand(tokens::HAIRLINE));
        let mut end = room.top();
        scroll::down(&mut inside, "places", |ui| {
            self.built_in(ui, desk);
            self.bins_head(ui, desk);
            self.bins(ui, desk, None, 0);
            let smart: Vec<_> = desk.app.store.project().smart_bins().map(|s| s.id).collect();
            if !smart.is_empty() {
                head(ui, text("media.smart_bins"));
            }
            for id in smart {
                let rect = next(ui);
                let place = MediaPlace::SmartBin(id);
                let row = Row { place, icon: "smart_bin", from: rect.left() + 5.0 };
                let response = self.place_row(ui, desk, &row, rect, rect.right());
                if let Some(at) = keys::menu_wanted(&response) {
                    self.menus.open(ui.ctx(), Which::Place(place), at);
                }
            }
            end = ui.cursor().top();
        });
        let empty = room.with_min_y(end.max(room.top()));
        if empty.is_positive() {
            self.bins_come_out(ui, desk, empty);
        }
    }

    /// Bins let go here come out of the bin they are in.
    fn bins_come_out(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let bins = carry::carried(ui.ctx()).filter(|t| t.iter().all(|t| matches!(t, Thing::Bin(_))));
        if bins.is_some() && carry::over(ui, rect).is_some() {
            lit(ui, rect);
            self.drop_in(ui, desk, rect, None);
        }
    }

    fn built_in(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let missing = self.seen.count(MediaPlace::Missing);
        let now = desk.app.media_places();
        let chosen = desk.app.session.media.view.places.clone();
        for place in MediaPlace::BUILT_IN {
            let shown = place == MediaPlace::All || chosen.contains(&place) || now.contains(&place);
            if !shown || (place == MediaPlace::Missing && missing == 0 && !now.contains(&place)) {
                continue;
            }
            let rect = next(ui);
            let is_all = place == MediaPlace::All;
            let more = is_all.then(|| small_at(rect.right() - 5.0, rect));
            let warns = is_all && missing > 0 && !chosen.contains(&MediaPlace::Missing);
            let icon = format!("media_place.{}", place.code());
            let row = Row { place, icon: &icon, from: rect.left() + 5.0 };
            let words = format!("{}  {missing}", text("media_place.missing"));
            let response = self.place_row(ui, desk, &row, rect, more.map_or(rect.right(), |m| m.left() + 4.0));
            if let Some(at) = more {
                let look = Button::new("chevron_down").icon_size(tokens::ICON_SMALL).color(tokens::TEXT_MUTED);
                if tip(look.show(ui, ui.scope_id().with("views"), at), text("media.views"), None).clicked() {
                    self.menus.open(ui.ctx(), Which::Views, rect.left_bottom() + vec2(0.0, 2.0));
                }
            }
            if warns {
                let count = self.seen.count(place).to_string();
                let left =
                    rect.right() - 5.0 - SMALL - tokens::SPACE_1 - paint::width(ui.painter(), &count, Type::Number);
                let at = small_at(left - tokens::SPACE_2, rect);
                let look = Button::new("warning").icon_size(tokens::ICON_SMALL).color(tokens::DANGER);
                if tip(look.show(ui, ui.scope_id().with("missing"), at), &words, None).clicked() {
                    desk.app.pick_place(MediaPlace::Missing, false);
                }
            }
            if let Some(at) = keys::menu_wanted(&response) {
                self.menus.open(ui.ctx(), Which::Views, at);
            }
        }
    }

    fn bins_head(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let rect = head(ui, text("media.bins"));
        let at = small_at(rect.right() - 4.0, rect);
        let look = Button::new("command.media.new_bin").icon_size(tokens::ICON_SMALL);
        if tip(look.show(ui, ui.scope_id().with("new_bin"), at), text("command.media.new_bin"), None).clicked() {
            let done = desk.app.new_bin(None);
            desk.check(done);
        }
        self.bins_come_out(ui, desk, rect);
    }

    fn bins(&mut self, ui: &mut Ui, desk: &mut Desk, parent: Option<BinId>, level: usize) {
        let project = desk.app.store.project().clone();
        for bin in project.bins().filter(|b| b.parent == parent) {
            let has_more = project.bins().any(|b| b.parent == Some(bin.id));
            let open = has_more && desk.app.session.media.open_bins.contains(&bin.id);
            let rect = next(ui);
            let place = MediaPlace::Bin(bin.id);
            let left = rect.left() + 5.0 + level as f32 * tokens::MEDIA_INDENT;
            let is_open = open || desk.app.media_places().contains(&place);
            let icon = if is_open { "bin_open" } else { "bin" };
            let row = Row { place, icon, from: left + tokens::MEDIA_INDENT + tokens::SPACE_2 };
            let response = self.place_row(ui, desk, &row, rect, rect.right());
            if response.clicked() && has_more && !keys::in_steps(ui.ctx()) {
                desk.app.session.media.open_bins.insert(bin.id);
            }
            if has_more {
                let at = Rect::from_min_size(pos2(left, rect.top()), vec2(tokens::MEDIA_INDENT, rect.height()));
                let turn = ui.interact(at.expand2(vec2(4.0, 0.0)), response.id.with("turn"), Sense::click());
                let icon = if open { "chevron_down" } else { "chevron_right" };
                icons::icon(ui.painter(), icon, at.center(), tokens::ICON_CLOSE, tokens::TEXT_MUTED);
                if turn.clicked() {
                    let bins = &mut desk.app.session.media.open_bins;
                    if !bins.remove(&bin.id) {
                        bins.insert(bin.id);
                    }
                }
            }
            if let Some(at) = keys::menu_wanted(&response) {
                self.menus.open(ui.ctx(), Which::Place(place), at);
            }
            carry::take(&response, || {
                let bins = picked_with(desk, Thing::Bin(bin.id));
                let words = match bins.as_slice() {
                    [one] => app_labels::thing(&project, *one),
                    all => format!("{} {}", all.len(), text("media.items")),
                };
                (bins, "bin".to_owned(), words)
            });
            if open {
                self.bins(ui, desk, Some(bin.id), level + 1);
            }
        }
    }

    /// `right` = where the room for the number ends.
    fn place_row(&mut self, ui: &mut Ui, desk: &mut Desk, row: &Row<'_>, rect: Rect, right: f32) -> Response {
        let id = ui.scope_id().with(("place", row.place));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let now = desk.app.media_places().contains(&row.place);
        if now {
            lit_with(ui, rect, tokens::TINT_EDGE);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
        }
        let missing = row.place == MediaPlace::Missing;
        let (sign, words) = match (missing, now) {
            (true, _) => (tokens::DANGER, tokens::DANGER),
            (_, true) => (tokens::accent(), tokens::TEXT),
            _ => (tokens::TEXT_MUTED, tokens::TEXT),
        };
        let icon = pos2(row.from + tokens::ICON / 2.0, rect.center().y);
        icons::icon(ui.painter(), row.icon, icon, tokens::ICON, sign);
        let count = self.seen.count(row.place).to_string();
        let end = pos2(right - tokens::SPACE_2 - tokens::HAIRLINE, rect.center().y);
        let count = paint::text(ui.painter(), end, Align2::RIGHT_CENTER, count, Type::Number, tokens::TEXT_MUTED);
        let name = Rect::from_min_max(
            pos2(row.from + tokens::ICON + tokens::SPACE_2, rect.top()),
            pos2(count.left() - tokens::SPACE_2, rect.bottom()),
        );
        match row.place.thing() {
            Some(thing) => rename::name(ui, desk, thing, name, Type::Label, words),
            None => {
                let own = of("media_place", row.place.code());
                paint::text_in(ui.painter(), name, Align2::LEFT_CENTER, own, Type::Label, words);
            }
        }
        if response.clicked() {
            desk.app.pick_place(row.place, keys::in_steps(ui.ctx()));
        }
        let to = match row.place {
            MediaPlace::Bin(bin) => Some(Some(bin)),
            MediaPlace::NoBin => Some(None),
            _ => None,
        };
        let welcome = |things: &[Thing]| to.is_some_and(|to| can_go(desk, things, to));
        if carry::carried(ui.ctx()).is_some_and(|t| welcome(&t)) && carry::over(ui, rect).is_some() {
            lit(ui, rect);
            self.drop_in(ui, desk, rect, to.flatten());
        } else if row.place == MediaPlace::All {
            self.bins_come_out(ui, desk, rect);
        }
        response
    }

    fn drop_in(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect, bin: Option<BinId>) {
        if let Some(things) = carry::dropped_on(ui, rect) {
            let done = desk.app.move_to_bin(&things, bin);
            desk.check(done);
        }
    }
}

/// The picked bins when this is one of them, else this alone.
pub fn picked_with(desk: &Desk, bin: Thing) -> Vec<Thing> {
    let picked = desk.app.picked_bins();
    if picked.contains(&bin) { picked } else { vec![bin] }
}

/// A bin can not go into itself, or into one that lies in it.
fn can_go(desk: &Desk, things: &[Thing], to: Option<BinId>) -> bool {
    let project = desk.app.store.project();
    let above = to.map(|b| project.bin_path(b).iter().map(|b| b.id).collect::<Vec<_>>()).unwrap_or_default();
    things.iter().all(|t| match t {
        Thing::Bin(bin) => to.is_some() && !above.contains(bin),
        _ => true,
    })
}

/// Room for a small button in a row, from `right` and to the left.
fn small_at(right: f32, row: Rect) -> Rect {
    Rect::from_center_size(pos2(right - SMALL / 2.0, row.center().y), vec2(SMALL, SMALL))
}

/// Room for the next row.
fn next(ui: &mut Ui) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), tokens::MEDIA_ROW), Sense::hover()).0
}

fn head(ui: &mut Ui, words: &str) -> Rect {
    ui.add_space(tokens::SPACE_2);
    let rect = next(ui);
    let inside = rect.with_min_x(rect.left() + tokens::SPACE_2);
    paint::text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Small, tokens::TEXT_MUTED);
    rect
}

/// It will land here.
fn lit(ui: &Ui, rect: Rect) {
    lit_with(ui, rect, 1.0);
}

fn lit_with(ui: &Ui, rect: Rect, edge: f32) {
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::faded(tokens::accent(), edge));
}
