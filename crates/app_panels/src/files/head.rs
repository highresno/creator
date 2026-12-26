//! The top of the window for files: where he is, and how he goes somewhere else.

use super::menus::Which;
use super::{Field, FilesWindow, shown};
use app_commands::keys::{FileKey, key_in_files};
use app_labels::text;
use app_ui_kit::buttons::{Button, Look, tip};
use app_ui_kit::panel::small_button;
use app_ui_kit::text_input::{self, Typing};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Align2, Color32, Desk, Rect, Sense, Ui, icons, paint, pos2, vec2};
use std::path::{Path, PathBuf};

const SEARCH: f32 = 180.0;

impl FilesWindow {
    pub(super) fn head(&mut self, ui: &mut Ui, desk: &mut Desk, head: Rect) {
        let browse = &mut desk.app.browse;
        let Some(open) = &browse.open else { return };
        let (can_back, can_forward) = (open.can_go_back(), open.can_go_forward());
        let can_up = open.folder().parent().is_some();
        let mut left = head.left() + tokens::SPACE_1;
        let mut button = |ui: &mut Ui, name: &str, icon: &str, can: bool, key: Option<FileKey>| {
            let place = small_button(head, left);
            left = place.right() + 2.0;
            let look = if name == "sides" { Look::Sign } else { Look::Plain };
            let id = ui.scope_id().with(name);
            ui.scope(|ui| {
                if !can {
                    ui.disable();
                }
                let response = Button::new(icon).look(look).show(ui, id, place);
                tip(response, text(&format!("browse.{name}")), key.and_then(key_in_files)).clicked()
            })
            .inner
        };
        if button(ui, "sides", "panel_media", true, None) {
            browse.kept.shows_side = !browse.kept.shows_side;
        }
        if button(ui, "back", "chevron_left", can_back, Some(FileKey::Back)) {
            browse.back();
        }
        if button(ui, "forward", "chevron_right", can_forward, Some(FileKey::Forward)) {
            browse.forward();
        }
        if button(ui, "up", "arrow_up", can_up, Some(FileKey::Up)) {
            browse.up();
        }
        let right = self.at_the_right(ui, desk, head);
        let room = Rect::from_min_max(pos2(left + tokens::SPACE_1, head.top()), pos2(right, head.bottom()));
        if self.path.is_some() {
            self.path_field(ui, desk, room.shrink2(vec2(0.0, tokens::SPACE_1)));
        } else {
            self.crumbs(ui, desk, room);
        }
    }

    /// The search and three buttons. Gives where they begin.
    fn at_the_right(&mut self, ui: &mut Ui, desk: &mut Desk, head: Rect) -> f32 {
        let mut right = head.right() - tokens::SPACE_1;
        let mut button = |ui: &Ui, name: &str, icon: &str, on: bool| {
            let place = small_button(head, right - tokens::CONTROL_SMALL);
            right = place.left() - 2.0;
            let id = ui.scope_id().with(name);
            (tip(Button::new(icon).on(on).show(ui, id, place), text(&format!("browse.{name}")), None).clicked(), place)
        };
        let (options, place) = button(ui, "options", "sliders", false);
        if options {
            self.open_menu(ui.ctx(), Which::Options, place.left_bottom());
        }
        let pictures = desk.app.browse.shows_pictures();
        let (name, icon) =
            if pictures { ("as_list", "command.media.list") } else { ("as_pictures", "command.media.grid") };
        if button(ui, name, icon, false).0 {
            desk.app.browse.show_pictures(!pictures);
            self.moved = 0.0;
        }
        let folder = self.folder.clone();
        let (pin, place) = button(ui, "pin", "pin", shown::is_pinned(desk, &folder));
        if pin {
            self.open_menu(ui.ctx(), Which::Pin(folder), place.left_bottom());
        }
        let field = Rect::from_min_max(
            pos2(right - tokens::SPACE_1 - SEARCH, head.center().y - tokens::CONTROL_SMALL / 2.0),
            pos2(right - tokens::SPACE_1, head.center().y + tokens::CONTROL_SMALL / 2.0),
        );
        self.search(ui, desk, field);
        field.left() - tokens::SPACE_2
    }

    fn search(&mut self, ui: &mut Ui, desk: &mut Desk, field: Rect) {
        let id = ui.scope_id().with("search");
        let writes = self.writes == Field::Search;
        ui.painter().rect_filled(field, tokens::RADIUS, tokens::bg());
        paint::frame(ui.painter(), field, tokens::RADIUS, if writes { tokens::accent() } else { tokens::border() });
        let sign = field.left_center() + vec2(tokens::SPACE_1 + tokens::ICON / 2.0, 0.0);
        icons::icon(ui.painter(), "search", sign, tokens::ICON_SMALL, tokens::TEXT_MUTED);
        let mut words = desk.app.browse.open.as_ref().map(|o| o.typed().to_owned()).unwrap_or_default();
        let mut room = field.with_min_x(sign.x + tokens::ICON / 2.0 + tokens::SPACE_1);
        if words.is_empty() {
            let hint = text("browse.search_here");
            paint::text_in(ui.painter(), room, Align2::LEFT_CENTER, hint, Type::Label, tokens::TEXT_MUTED);
        } else {
            let cross = small_button(field, field.right() - tokens::CONTROL_SMALL);
            room.max.x = cross.left();
            let look = Button::new("close").icon_size(tokens::ICON_CROSS);
            if look.show(ui, id.with("clear"), cross).clicked() {
                desk.app.browse.search(String::new());
                return;
            }
        }
        let response = text_input::bare(ui, id, room, &mut words, Type::Label, Align::LEFT);
        self.field_is(Field::Search, &response);
        if response.changed() {
            desk.app.browse.search(words);
        }
    }

    /// Keeps track of which field he writes in, and gives it the keyboard when that was asked for.
    pub(super) fn field_is(&mut self, field: Field, response: &app_ui_kit::Response) {
        if self.wanted == field {
            response.request_focus();
            self.wanted = Field::None;
        }
        if response.has_focus() {
            self.writes = field;
        } else if self.writes == field {
            self.writes = Field::None;
        }
    }

    fn path_field(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let Some((mut words, mut is_wrong)) = self.path.take() else { return };
        let id = ui.scope_id().with("path");
        let before = words.clone();
        let typing = text_input::over(ui, id, room, &mut words, Type::Menu, Align::LEFT);
        is_wrong &= before == words;
        if is_wrong {
            paint::frame(ui.painter(), room, tokens::RADIUS, tokens::DANGER);
        }
        match typing {
            Typing::Dropped => {}
            Typing::Going => self.path = Some((words, is_wrong)),
            Typing::Done => {
                // A click beside it is not a wish to go there.
                let clicked = ui.input(|i| i.pointer.any_pressed());
                if !clicked && !desk.app.browse.go_to_typed(&words) {
                    self.path = Some((words, true));
                }
            }
        }
    }

    /// The folders down to this one. Those that do not fit are left out from the top.
    fn crumbs(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let ground = ui.interact(room, ui.scope_id().with("crumbs"), Sense::click());
        let mut all: Vec<(PathBuf, String)> =
            self.folder.ancestors().map(|f| (f.to_path_buf(), shown::name_of(f))).collect();
        all.reverse();
        let sign = tokens::ICON;
        let wide = |ui: &Ui, words: &str| paint::width(ui.painter(), words, Type::Menu) + 2.0 * tokens::SPACE_1;
        let count = all.len();
        let mut used = 0.0;
        let seen = all.iter().rev().take_while(|(_, words)| {
            used += wide(ui, words) + sign;
            used <= room.width() - sign
        });
        let first = count - seen.count().max(1).min(count);
        let mut left = room.left();
        if let Some((above, _)) = first.checked_sub(1).and_then(|n| all.get(n).cloned()) {
            left = self.crumb(ui, desk, (&above, "\u{2026}"), (left, room), tokens::TEXT_MUTED);
        }
        for (n, (folder, words)) in all.iter().enumerate().skip(first) {
            let color = if n + 1 == count { tokens::TEXT } else { tokens::TEXT_MUTED };
            left = self.crumb(ui, desk, (folder, words), (left, room), color);
        }
        if ground.clicked() {
            self.write_path(&desk.app.browse);
        }
    }

    /// Gives where the next one begins.
    fn crumb(
        &mut self,
        ui: &Ui,
        desk: &mut Desk,
        (folder, words): (&Path, &str),
        (mut left, room): (f32, Rect),
        color: Color32,
    ) -> f32 {
        if left > room.left() {
            let at = pos2(left + tokens::ICON / 2.0, room.center().y);
            icons::icon(ui.painter(), "chevron_right", at, tokens::ICON_CLOSE, tokens::TEXT_MUTED);
            left += tokens::ICON;
        }
        let wide = paint::width(ui.painter(), words, Type::Menu) + 2.0 * tokens::SPACE_1;
        let right = (left + wide).min(room.right());
        let place = Rect::from_min_max(pos2(left, room.top()), pos2(right, room.bottom()));
        let place = place.shrink2(vec2(0.0, tokens::SPACE_1 + 2.0));
        let response = ui.interact(place, ui.scope_id().with(("crumb", folder)), Sense::click());
        let color = if response.hovered() { tokens::TEXT } else { color };
        let inside = place.shrink2(vec2(tokens::SPACE_1, 0.0));
        paint::text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Menu, color);
        if response.clicked() {
            desk.app.browse.go(folder);
        }
        self.onto_folder(ui, desk, place, folder);
        right
    }
}
