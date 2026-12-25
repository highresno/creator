//! What a click, a drag and the right button do to a file or a comp, the same in the grid and in the list.

use super::Media;
use super::menus::Which;
use app_commands::{Entry, Pick};
use app_labels::text;
use app_project::Thing;
use app_ui_kit::pointer::{Listed, listed};
use app_ui_kit::tokens::Type;
use app_ui_kit::{
    Align2, Color32, Desk, PointerButton, Rect, Response, Sense, Ui, Vec2, carry, keys, paint, rename, tokens, vec2,
};
use std::collections::BTreeSet;

/// How wide a small picture can be. One notch under the smallest is the list.
const TILES: [f32; 8] = [96.0, 120.0, 144.0, 168.0, 208.0, 256.0, 304.0, 360.0];

/// A box he draws from empty ground.
pub(super) struct Boxed {
    /// Counted from the corner of all of them.
    from: Vec2,
    /// What was picked before.
    was: BTreeSet<Thing>,
    adds: bool,
}

impl Media {
    pub(super) fn item(&mut self, ui: &Ui, desk: &mut Desk, entry: &Entry, response: &Response) {
        let thing = entry.thing;
        let picked = desk.app.session.media.picked.contains(&thing);
        if response.clicked() {
            let how = match (keys::fine(ui.ctx()), keys::in_steps(ui.ctx())) {
                (true, keep) => Pick::UpTo { keep },
                (false, true) => Pick::Toggle,
                (false, false) => Pick::Only,
            };
            let order = self.seen.order();
            desk.app.pick_media(thing, how, &order);
        }
        // Twice on the name is for a new name.
        let on_name = desk.app.session.pointed.name == Some(thing);
        if let (Thing::Comp(comp), true, false) = (thing, response.double_clicked(), on_name) {
            desk.app.open_comp(comp);
        }
        let menu = keys::menu_wanted(response);
        if menu.is_some() || response.drag_started_by(PointerButton::Primary) {
            if picked {
                // The keys and the menu are about the media again, and about this one of them.
                (desk.app.session.media.bins_last, desk.app.session.media.anchor) = (false, Some(thing));
            } else {
                desk.app.pick_media(thing, Pick::Only, &[]);
            }
        }
        if let Some(at) = menu {
            self.menus.open(ui.ctx(), Which::Items, at);
        }
        carry::take(response, || {
            let things = desk.app.picked_media();
            let (icon, words) = match things.as_slice() {
                [_] => (super::thumbs::kind_icon(entry.kind), entry.name.clone()),
                all => ("panel_media", format!("{} {}", all.len(), text("media.items"))),
            };
            (things, icon.to_owned(), words)
        });
    }

    /// Between and beside the media: a click lets go of them, two ask for files to add, and a drag
    /// draws a box around those he wants.
    pub(super) fn background(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let response = ui.interact(rect, ui.scope_id().with("background"), Sense::click_and_drag());
        if response.drag_started_by(PointerButton::Primary)
            && let Some(from) = ui.input(|i| i.pointer.press_origin())
        {
            let was = desk.app.session.media.picked.clone();
            self.boxed =
                Some(Boxed { from: from - rect.min + self.scrolled(), was, adds: keys::adds_to_pick(ui.ctx()) });
        }
        if response.clicked() && !keys::adds_to_pick(ui.ctx()) {
            desk.app.session.media.pick([]);
        }
        if response.double_clicked() && !keys::adds_to_pick(ui.ctx()) {
            desk.run("file.import");
        }
        if let Some(at) = keys::menu_wanted(&response) {
            self.menus.open(ui.ctx(), Which::Empty, at);
        }
    }

    /// How far the media have moved. The rows of the list are as wide as the panel and only their columns go sideways.
    fn scrolled(&self) -> Vec2 {
        vec2(0.0, self.moved.y)
    }

    /// The box he draws, over the media. All it touches are picked.
    pub(super) fn pick_in_box(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let Some(boxed) = self.boxed.take() else { return };
        if keys::cancelled(ui.ctx()) {
            desk.app.session.media.picked = boxed.was;
            return;
        }
        let Some(pointer) = ui.ctx().pointer_latest_pos() else { return };
        // From the corner of all of them, so it stays around them when he scrolls.
        let to = pointer.clamp(rect.min, rect.max) - rect.min + self.scrolled();
        let drawn = Rect::from_two_pos(boxed.from.to_pos2(), to.to_pos2());
        let inside = (0..self.seen.found.len()).filter(|n| self.place_of(desk, rect, *n).intersects(drawn));
        let inside: Vec<_> = inside.filter_map(|n| self.seen.found.get(n)).map(|e| e.thing).collect();
        let media = &mut desk.app.session.media;
        (media.bins_last, media.anchor) = (false, inside.first().copied().or(media.anchor));
        media.picked = if boxed.adds { boxed.was.clone() } else { Default::default() };
        media.picked.extend(inside);
        paint::dashed(ui.painter(), drawn.translate(rect.min.to_vec2() - self.scrolled()), tokens::TEXT_MUTED);
        if ui.input(|i| i.pointer.primary_down()) {
            self.boxed = Some(boxed);
        }
    }

    /// The name, his or that of the file, with what he searched for marked. The room starts where the letters do.
    pub(super) fn name(&self, ui: &mut Ui, desk: &mut Desk, entry: &Entry, rect: Rect, color: Color32) {
        let before = desk.app.store.revision();
        let is_open = rename::over(ui, desk, entry.thing, rect, Type::Label);
        if desk.app.store.revision() != before {
            // He gave it a name, so from now on his names are those to show.
            desk.app.session.media.view.source_names = false;
        }
        if is_open {
            return;
        }
        let words = entry.shown_name(desk.app.session.media.view.source_names);
        self.found_words(ui, rect, words, (Type::Label, color));
    }

    pub(super) fn found_words(&self, ui: &Ui, rect: Rect, words: &str, look: (Type, Color32)) {
        let found = app_commands::media::places_of(&self.seen.words, words);
        paint::text_found(ui.painter(), rect, Align2::LEFT_CENTER, words, look, &found);
    }

    /// The wheel and the middle button.
    pub(super) fn move_around(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        match listed(ui, rect) {
            Some(Listed::By(by)) => self.moved -= by,
            Some(Listed::Size(notches, at)) => self.resize(desk, rect, notches, at - rect.min),
            None => {}
        }
        if let Some(wanted) = rename::wanted(ui.ctx()) {
            self.bring_into_view(desk, wanted, rect);
        }
        if let Some(wanted) = std::mem::take(&mut desk.app.session.media.reveal) {
            self.bring_into_view(desk, wanted, rect);
        }
        let most = (self.size_of_all(desk, rect) - rect.size()).max(Vec2::ZERO);
        self.moved = self.moved.clamp(Vec2::ZERO, most);
    }

    /// Larger or smaller small pictures; the one under the pointer stays there.
    fn resize(&mut self, desk: &mut Desk, rect: Rect, notches: f32, pointer: Vec2) {
        let view = &desk.app.session.media.view;
        let (larger, columns) = (notches > 0.0, |tile| super::grid::Tiles::new(rect.width(), tile, false).columns);
        let next = if view.list {
            larger.then(|| TILES[0])
        } else {
            let now = columns(view.tile);
            // Pictures fill the row, so sizes with as many beside each other look the same.
            let other = |t: &f32| if larger { columns(*t) < now } else { columns(*t) > now };
            let found = if larger { TILES.into_iter().find(other) } else { TILES.into_iter().rev().find(other) };
            if found.is_none() && larger {
                return;
            }
            found
        };
        let held = self.at(desk, rect, pointer);
        let view = &mut desk.app.session.media.view;
        view.list = next.is_none();
        view.tile = next.unwrap_or(view.tile);
        if let Some(n) = held {
            let place = self.place_of(desk, rect, n);
            self.moved.y = place.center().y - pointer.y;
        }
    }

    /// The one at this place, counted from the corner of what is seen.
    fn at(&self, desk: &Desk, rect: Rect, pointer: Vec2) -> Option<usize> {
        let at = pointer + self.moved;
        let near = |n: &usize| {
            let place = self.place_of(desk, rect, *n);
            (place.center().to_vec2() - at).length_sq()
        };
        (0..self.seen.found.len()).min_by(|a, b| near(a).total_cmp(&near(b)))
    }

    /// Where number `n` stands, counted from the corner of all of them.
    fn place_of(&self, desk: &Desk, rect: Rect, n: usize) -> Rect {
        let view = &desk.app.session.media.view;
        if view.list { super::list::place_of(rect, n) } else { super::grid::Tiles::of(rect, view).place(n) }
    }

    fn size_of_all(&self, desk: &Desk, rect: Rect) -> Vec2 {
        let (view, count) = (&desk.app.session.media.view, self.seen.found.len());
        if view.list {
            vec2(self.list.width(), tokens::MEDIA_ROW * (count + 1) as f32 + tokens::MEDIA_FREE)
        } else {
            vec2(0.0, super::grid::Tiles::of(rect, view).height(count))
        }
    }

    fn bring_into_view(&mut self, desk: &Desk, thing: Thing, rect: Rect) {
        let Some(n) = self.seen.found.iter().position(|e| e.thing == thing) else { return };
        let place = self.place_of(desk, rect, n);
        // The heads of the columns lie over the first row.
        let above = if desk.app.session.media.view.list { tokens::MEDIA_ROW } else { tokens::SPACE_3 };
        let lowest = place.bottom() + tokens::SPACE_3 - rect.height();
        self.moved.y = self.moved.y.max(lowest).min(place.top() - above);
    }
}
