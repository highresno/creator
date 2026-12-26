//! A name that he changes where it stands: double-click on the name, never a window. The ONE field for that.
//!
//! A panel draws the name with [`name`], or asks [`over`] before it draws the name itself.

use crate::board::on_screen;
use crate::paint::{text_in, width};
use crate::text_input::{self, Typing};
use crate::tokens::{self, Type};
use crate::{Desk, menu};
use app_project::Thing;
use egui::{Align, Align2, Color32, Context, Id, PointerButton, Rect, Ui, pos2};

/// The name that is being changed.
#[derive(Debug, Clone)]
struct Renaming {
    thing: Thing,
    /// Everything that gets the name.
    all: Vec<Thing>,
    /// The field it opened in: the same thing may be named in several panels.
    place: Option<Id>,
    typed: String,
    /// How many pictures it has waited for a place.
    waited: u8,
}

/// What was picked when he pressed. The first click of a double-click may pick only that one; the name is for all.
#[derive(Debug, Clone)]
struct Pressed {
    thing: Thing,
    all: Vec<Thing>,
    at: f64,
}

fn slot() -> Id {
    Id::unique("renaming")
}

fn pressed_slot() -> Id {
    Id::unique("renaming_pressed")
}

/// From a menu or a command. The field opens where the name stands, first in the panel under the pointer.
pub fn start(ctx: &Context, desk: &Desk, thing: Thing) {
    open(ctx, desk, thing, desk.app.same_name(thing), None);
}

fn open(ctx: &Context, desk: &Desk, thing: Thing, all: Vec<Thing>, place: Option<Id>) {
    let typed = app_labels::thing(desk.app.store.project(), thing);
    ctx.data_mut(|d| d.insert_temp(slot(), Renaming { thing, all, place, typed, waited: 0 }));
    ctx.request_repaint();
}

/// He is writing the name of this, or is about to.
pub fn is_renaming(ctx: &Context, thing: Thing) -> bool {
    ctx.data(|d| d.get_temp::<Renaming>(slot())).is_some_and(|r| r.thing == thing)
}

/// The thing the name of which is asked for but nowhere to be seen, so a list can bring it into view.
pub fn wanted(ctx: &Context) -> Option<Thing> {
    ctx.data(|d| d.get_temp::<Renaming>(slot())).filter(|r| r.place.is_none()).map(|r| r.thing)
}

/// Draws the name to the left in `rect`, and the field when it is being changed.
pub fn name(ui: &mut Ui, desk: &mut Desk, thing: Thing, rect: Rect, look: Type, color: Color32) {
    if !over(ui, desk, thing, rect, look) {
        let words = app_labels::thing(desk.app.store.project(), thing);
        text_in(ui.painter(), rect, Align2::LEFT_CENTER, &words, look, color);
    }
}

/// `true` while the field is open here: the panel does not draw the name then. `rect` = the room the name has, its
/// letters begin at the left edge.
pub fn over(ui: &mut Ui, desk: &mut Desk, thing: Thing, rect: Rect, look: Type) -> bool {
    let id = ui.scope_id().with(("rename", thing));
    let words = app_labels::thing(desk.app.store.project(), thing);
    let letters = rect.with_max_x((rect.left() + width(ui.painter(), &words, look).max(LEAST)).min(rect.right()));
    let hovered = !menu::any_open(ui.ctx()) && ui.rect_contains_pointer(letters);
    if hovered {
        desk.app.session.pointed.name = Some(thing);
        double_click(ui, desk, thing, id);
    }
    let Some(mut now) = ui.ctx().data(|d| d.get_temp::<Renaming>(slot())).filter(|r| r.thing == thing) else {
        return false;
    };
    if now.place.is_none() {
        now.waited += 1;
        // In the panel under the pointer if it is there, else anywhere.
        if now.waited > 1 || ui.ctx().pointer_latest_pos().is_none_or(|p| on_screen(ui, ui.clip_rect()).contains(p)) {
            now.place = Some(id);
        }
    }
    if now.place != Some(id) {
        ui.ctx().data_mut(|d| d.insert_temp(slot(), now));
        return false;
    }
    let typing = field(ui, id, rect, &mut now.typed, look);
    if typing == Typing::Going {
        ui.ctx().data_mut(|d| d.insert_temp(slot(), now));
        return true;
    }
    ui.ctx().data_mut(|d| d.remove::<Renaming>(slot()));
    // Emptied: what has a name of the app gets that back, everything else keeps the name it had.
    let empty = now.typed.trim().is_empty() && !matches!(thing, Thing::Track(_) | Thing::Item(_));
    if typing == Typing::Done && !empty && now.typed != words {
        let done = desk.app.rename_all(&now.all, &now.typed);
        desk.check(done);
    }
    false
}

/// A name that belongs to no [`Thing`], such as that of an input of a graph: the same field, and what he wrote once he is
/// done; nothing = the name it had first. `id` = where it stands, `what` = what is named, for [`start_word`].
pub fn word(ui: &mut Ui, what: Id, words: &str, rect: Rect, look: Type, color: Color32) -> Option<String> {
    let slot = Id::unique("renaming_a_word");
    let letters = rect.with_max_x((rect.left() + width(ui.painter(), words, look).max(LEAST)).min(rect.right()));
    let twice = ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
    if twice && !menu::any_open(ui.ctx()) && ui.rect_contains_pointer(letters) {
        let id = ui.scope_id().with(("rename", what));
        ui.ctx().data_mut(|d| d.insert_temp(slot, (what, Some(id), words.to_owned())));
    }
    let typed = word_if_asked(ui, what, rect, look);
    if typed.is_none() {
        text_in(ui.painter(), rect, Align2::LEFT_CENTER, words, look, color);
    }
    typed.flatten().filter(|typed| typed != words)
}

/// The same only from [`start_word`], where a double-click means something else. `None` = no field is open here, so the
/// caller draws the name. Inside is what he wrote, once he is done.
pub fn word_if_asked(ui: &mut Ui, what: Id, rect: Rect, look: Type) -> Option<Option<String>> {
    let slot = Id::unique("renaming_a_word");
    let id = ui.scope_id().with(("rename", what));
    let now = ui.ctx().data(|d| d.get_temp::<(Id, Option<Id>, String)>(slot));
    let (_, _, mut typed) = now.filter(|(w, place, _)| *w == what && place.is_none_or(|p| p == id))?;
    let typing = field(ui, id, rect, &mut typed, look);
    if typing == Typing::Going {
        ui.ctx().data_mut(|d| d.insert_temp(slot, (what, Some(id), typed)));
        return Some(None);
    }
    ui.ctx().data_mut(|d| d.remove::<(Id, Option<Id>, String)>(slot));
    Some((typing == Typing::Done).then(|| typed.trim().to_owned()))
}

/// Closes the field of a [`word`] that could not be drawn where it belongs. What he had typed there is not used.
pub fn drop_word(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<(Id, Option<Id>, String)>(Id::unique("renaming_a_word")));
}

/// The field of a [`word`] is open somewhere.
pub fn is_writing_word(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<(Id, Option<Id>, String)>(Id::unique("renaming_a_word"))).is_some()
}

/// From a menu: the field opens where [`word`] draws the name of `what`.
pub fn start_word(ctx: &Context, what: Id, words: &str) {
    let slot = Id::unique("renaming_a_word");
    ctx.data_mut(|d| d.insert_temp(slot, (what, None::<Id>, words.to_owned())));
    ctx.request_repaint();
}

/// Around the letters where they stand, and wider while he writes.
fn field(ui: &mut Ui, id: Id, rect: Rect, typed: &mut String, look: Type) -> Typing {
    let wide = (width(ui.painter(), typed, look) + 3.0 * tokens::SPACE_1).max(tokens::RENAME_LEAST);
    let middle = rect.center().y;
    let half = tokens::RENAME_HEIGHT / 2.0;
    let left = rect.left() - tokens::SPACE_1;
    let field = Rect::from_min_max(pos2(left, middle - half), pos2(left + wide, middle + half));
    text_input::over(ui, id.with("field"), field, typed, look, Align::LEFT)
}

/// The place to hit is a little wider than a short name.
const LEAST: f32 = 24.0;

fn double_click(ui: &Ui, desk: &Desk, thing: Thing, id: Id) {
    let (pressed, twice, now) = ui.input(|i| {
        let twice = i.pointer.button_double_clicked(PointerButton::Primary);
        (i.pointer.button_pressed(PointerButton::Primary), twice, i.time)
    });
    let before = ui.ctx().data(|d| d.get_temp::<Pressed>(pressed_slot())).filter(|p| p.thing == thing);
    if pressed && before.as_ref().is_none_or(|p| now - p.at > tokens::DOUBLE_CLICK) {
        let new = Pressed { thing, all: desk.app.same_name(thing), at: now };
        ui.ctx().data_mut(|d| d.insert_temp(pressed_slot(), new));
    }
    if twice && let Some(before) = before {
        open(ui.ctx(), desk, thing, before.all, Some(id));
    }
}
