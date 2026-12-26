//! The bottom of the window for files: what is picked, the name of what is saved, and the button.

use super::{Field, FilesWindow, trouble_words};
use app_browse::State;
use app_commands::browse::{Browse, ChooseFor, NameState, Said};
use app_commands::media::bytes;
use app_labels::{filled, of, text};
use app_ui_kit::buttons::{Button, tip, word_button};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Align2, Desk, Rect, Ui, paint, pos2, text_input, vec2};

pub const BUTTON: f32 = 88.0;

/// A button at the right end of `row`. `n` = how many there are after it.
fn at_end(row: Rect, n: usize, wide: f32) -> Rect {
    let right = row.right() - tokens::SPACE_3 - n as f32 * (wide + tokens::SPACE_2);
    Rect::from_min_max(
        pos2(right - wide, row.center().y - tokens::CONTROL / 2.0),
        pos2(right, row.center().y + tokens::CONTROL / 2.0),
    )
}

impl FilesWindow {
    pub(super) fn foot(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        ui.painter().rect_filled(room.with_max_y(room.top() + tokens::HAIRLINE), tokens::SQUARE, tokens::border());
        let Some(what) = desk.app.browse.open.as_ref().map(|o| o.what) else { return };
        let saves = what.ending().is_some();
        let left = room.with_max_x(at_end(room, 1, BUTTON).left() - tokens::SPACE_3);
        let left = left.with_min_x(room.left() + tokens::SPACE_3);
        if saves {
            self.name(ui, desk, left);
        } else {
            let words = counted(&desk.app.browse);
            paint::text_in(ui.painter(), left, Align2::LEFT_CENTER, &words, Type::Number, tokens::TEXT_MUTED);
        }
        let cancel = at_end(room, 1, BUTTON);
        if word_button(ui, ui.scope_id().with("cancel"), cancel, text("browse.cancel"), false).clicked() {
            return desk.app.browse.close();
        }
        let replaces = saves && desk.app.browse.name_state() == NameState::Taken;
        let words = match desk.app.browse.picked().as_slice() {
            _ if replaces => text("browse.replace"),
            // It takes him into the folder.
            [one] if one.is_folder && !saves && what != ChooseFor::Folder => text("browse.open"),
            _ => of("browse_do", what.code()),
        };
        let can = desk.app.browse.can_accept();
        let pressed = ui.scope(|ui| {
            if !can {
                ui.disable();
                ui.set_opacity(tokens::DISABLED);
            }
            word_button(ui, ui.scope_id().with("do"), at_end(room, 0, BUTTON), words, true).clicked()
        });
        if pressed.inner {
            desk.app.browse.accept(true);
        }
    }

    fn name(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let browse = &mut desk.app.browse;
        let word = text("browse.name");
        let word = paint::text(ui.painter(), room.left_center(), Align2::LEFT_CENTER, word, Type::Menu, tokens::TEXT);
        let mut right = room.right();
        for (up, icon, words) in [(true, "plus", "browse.newer_version"), (false, "minus", "browse.older_version")] {
            let at = pos2(right - tokens::CONTROL_SMALL / 2.0, room.center().y);
            let place = Rect::from_center_size(at, vec2(tokens::CONTROL_SMALL, tokens::CONTROL_SMALL));
            right = place.left() - tokens::SPACE_1;
            let can = browse.can_change_version(up);
            let pressed = ui.scope(|ui| {
                if !can {
                    ui.disable();
                }
                tip(Button::new(icon).show(ui, ui.scope_id().with(icon), place), text(words), None).clicked()
            });
            if pressed.inner {
                browse.change_version(up);
            }
        }
        let note = match browse.name_state() {
            NameState::Taken => "browse.taken",
            NameState::Refused => "browse.refused",
            NameState::Free | NameState::Nothing => "",
        };
        if !note.is_empty() {
            let end = pos2(right - tokens::SPACE_1, room.center().y);
            let words = text(note);
            let note = paint::text(ui.painter(), end, Align2::RIGHT_CENTER, words, Type::Label, tokens::DANGER);
            right = note.left() - tokens::SPACE_1;
        }
        let Some(open) = &mut browse.open else { return };
        let field = Rect::from_min_max(
            pos2(word.right() + tokens::SPACE_3, room.center().y - tokens::CONTROL / 2.0),
            pos2(right - tokens::SPACE_1, room.center().y + tokens::CONTROL / 2.0),
        );
        let edge = if self.writes == Field::Name { tokens::accent() } else { tokens::border() };
        ui.painter().rect_filled(field, tokens::RADIUS, tokens::bg());
        paint::frame(ui.painter(), field, tokens::RADIUS, edge);
        let inside = field.shrink2(vec2(tokens::SPACE_2, 0.0));
        let ending = format!(".{}", open.what.ending().unwrap_or_default());
        let end = inside.right_center();
        let end = paint::text(ui.painter(), end, Align2::RIGHT_CENTER, ending, Type::Label, tokens::TEXT_MUTED);
        let id = ui.scope_id().with("name");
        let is_new = self.wanted == Field::Name;
        let place = inside.with_max_x(end.left() - tokens::SPACE_1);
        let response = text_input::bare(ui, id, place, &mut open.name, Type::Menu, Align::LEFT);
        self.field_is(Field::Name, &response);
        if is_new {
            text_input::mark_all(ui, id, open.name.chars().count());
        }
    }

    pub(super) fn has_said(&self, desk: &Desk) -> bool {
        let browse = &desk.app.browse;
        browse.open.as_ref().is_some_and(|o| o.asks.is_some()) || browse.work.is_busy() || browse.work.said().is_some()
    }

    /// A line over the bottom: a question, how far it has come, or what was done.
    pub(super) fn said(ui: &mut Ui, desk: &mut Desk, row: Rect) {
        ui.painter().rect_filled(row, tokens::SQUARE, tokens::surface_raised());
        ui.painter().rect_filled(row.with_max_y(row.top() + tokens::HAIRLINE), tokens::SQUARE, tokens::border());
        let button = |ui: &Ui, n: usize, words: &str, strong: bool| {
            let place = at_end(row, n, BUTTON).shrink2(vec2(0.0, tokens::SPACE_1 / 2.0));
            word_button(ui, ui.scope_id().with(words), place, text(words), strong).clicked()
        };
        let say = |ui: &Ui, words: &str, color, buttons: usize| {
            let right = at_end(row, buttons, BUTTON).right();
            let room = row.with_min_x(row.left() + tokens::SPACE_3).with_max_x(right);
            paint::text_in(ui.painter(), room, Align2::LEFT_CENTER, words, Type::Label, color);
        };
        let browse = &desk.app.browse;
        if let Some(asks) = browse.open.as_ref().and_then(|o| o.asks.clone()) {
            let words = if asks.is_open {
                text("browse.is_open").to_owned()
            } else if asks.used == 1 {
                text("browse.used_one").to_owned()
            } else {
                filled("browse.used", &asks.used.to_string())
            };
            say(ui, &words, tokens::DANGER, 2);
            if button(ui, 0, "browse.cancel", false) {
                desk.app.browse.open.iter_mut().for_each(|open| open.asks = None);
            } else if button(ui, 1, "browse.delete", false) {
                desk.app.delete_files(asks.paths);
            }
        } else if browse.work.is_busy() {
            let part = browse.work.progress();
            say(ui, text("browse.moving"), tokens::TEXT_MUTED, usize::from(part.is_some()));
            if let Some(part) = part {
                let bar = row.with_min_y(row.bottom() - tokens::PROGRESS);
                paint::progress(ui.painter(), bar, part);
                if button(ui, 0, "browse.stop", false) {
                    browse.work.stop();
                }
            }
        } else if let Some(said) = browse.work.said() {
            let color = if matches!(said, Said::Trouble(..)) { tokens::DANGER } else { tokens::TEXT_MUTED };
            let can_undo = browse.work.can_undo();
            say(ui, &in_words(said), color, usize::from(can_undo));
            if can_undo && button(ui, 0, "browse.undo", false) {
                desk.app.undo_files();
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
    }
}

fn in_words(said: &Said) -> String {
    let many = |one: &str, all: &str, n: usize| if n == 1 { text(one).to_owned() } else { filled(all, &n.to_string()) };
    match said {
        Said::Moved(n) => many("browse.moved_one", "browse.moved", *n),
        Said::Renamed(name) => filled("browse.renamed", name),
        Said::Deleted(n) => many("browse.deleted_one", "browse.deleted", *n),
        Said::Trouble(name, why) => trouble_words(name, *why),
    }
}

/// How many there are, or how many he has picked.
fn counted(browse: &Browse) -> String {
    let (picked, count) = (browse.picked(), browse.reader.items.len());
    let is_searching = browse.open.as_ref().is_some_and(|o| !o.typed().trim().is_empty());
    let number = count.to_string();
    if !picked.is_empty() {
        let size = bytes(picked.iter().map(|i| i.bytes).sum());
        let words = filled("browse.selected", &picked.len().to_string());
        return if size.is_empty() { words } else { format!("{words} \u{b7} {size}") };
    }
    match browse.reader.state {
        State::Reading if browse.reader.is_slow() => text("browse.reading").to_owned(),
        State::Reading | State::Failed(_) => String::new(),
        State::Cut => filled("browse.first_items", &number),
        State::Done if is_searching && count == 1 => text("browse.match").to_owned(),
        State::Done if is_searching => filled("browse.matches", &number),
        State::Done if count == 1 => text("browse.item").to_owned(),
        State::Done => filled("browse.items", &number),
    }
}
