//! The left side of the window for files: where he was last, what he has pinned, and the drives.

use super::menus::Which;
use super::{FilesWindow, lit, shown};
use app_browse::same;
use app_commands::browse::nearest_place;
use app_commands::media::bytes;
use app_labels::text;
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, icons, keys, paint, pos2, scroll, vec2};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// One place: the projects he never saved.
    Unsaved,
    LastUsed,
    Project,
    Create,
    Drives,
}

impl Group {
    fn words(self) -> &'static str {
        text(match self {
            Self::Unsaved => "browse.unsaved",
            Self::LastUsed => "browse.last_used",
            Self::Project => "browse.in_project",
            Self::Create => "browse.in_create",
            Self::Drives => "browse.drives",
        })
    }

    /// He can take a place away from the side.
    fn can_go(self) -> bool {
        self.is_pins() || self == Self::LastUsed
    }

    fn is_pins(self) -> bool {
        matches!(self, Self::Project | Self::Create)
    }
}

struct Place {
    path: PathBuf,
    words: String,
    icon: &'static str,
    /// To the right: how much room is left, or which of two with the same name it is.
    about: String,
    is_offline: bool,
}

impl FilesWindow {
    pub(super) fn side(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let room = room.shrink2(vec2(tokens::SPACE_1, 0.0));
        let mut inside = ui.new_child(app_ui_kit::UiBuilder::new().max_rect(room).id_salt("places"));
        scroll::down(&mut inside, "places", |ui| {
            let groups = [
                (Group::Unsaved, desk.app.browse.put_aside.iter().map(|p| unsaved(p)).collect()),
                (Group::LastUsed, folders(&desk.app.browse.kept.last)),
                (Group::Project, folders(&shown::project_pins(desk))),
                (Group::Create, folders(&desk.app.browse.kept.pins)),
                (Group::Drives, drives(desk)),
            ];
            let all = groups.iter().flat_map(|(_, places)| places).map(|p| p.path.as_path());
            let current = nearest_place(&self.folder, all).map(|p| p.to_path_buf());
            for (group, places) in &groups {
                let wants_pins = group.is_pins() && self.carried.as_ref().is_some_and(|c| c.are_folders);
                if places.is_empty() && !wants_pins {
                    continue;
                }
                ui.add_space(tokens::SPACE_1);
                // A single place needs no words over it.
                if *group == Group::Unsaved {
                    places.iter().for_each(|p| self.place(ui, desk, *group, p, current.as_ref() == Some(&p.path)));
                    continue;
                }
                let head = next(ui).shrink2(vec2(tokens::SPACE_2, 0.0));
                paint::text_in(ui.painter(), head, Align2::LEFT_CENTER, group.words(), Type::Small, tokens::TEXT_MUTED);
                for place in places {
                    self.place(ui, desk, *group, place, current.as_ref() == Some(&place.path));
                }
                if wants_pins {
                    self.pin_here(ui, desk, *group);
                }
            }
            ui.add_space(tokens::SPACE_2);
        });
    }

    fn place(&mut self, ui: &mut Ui, desk: &mut Desk, group: Group, place: &Place, is_here: bool) {
        let rect = next(ui);
        let id = ui.scope_id().with((group, &place.path));
        let response = ui.interact(rect, id, Sense::click());
        let is_folder = is_here && same(&self.folder, &place.path);
        let over = ui.rect_contains_pointer(rect) && self.carried.is_none();
        if is_folder {
            ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
        } else if over {
            ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
        }
        let color = if is_here { tokens::accent() } else { tokens::TEXT_MUTED };
        let sign = pos2(rect.left() + tokens::SPACE_1 + tokens::ICON / 2.0, rect.center().y);
        icons::icon(ui.painter(), place.icon, sign, tokens::ICON, color);
        let mut right = rect.right() - tokens::SPACE_2;
        if over && group.can_go() {
            let at = pos2(rect.right() - tokens::CONTROL_TINY / 2.0 - 2.0, rect.center().y);
            let at = Rect::from_center_size(at, vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY));
            let (icon, words) = if group.is_pins() { ("unpin", "browse.unpin") } else { ("close", "browse.forget") };
            let look = Button::new(icon).icon_size(tokens::ICON_CLOSE);
            if tip(look.show(ui, id.with("away"), at), text(words), None).clicked() {
                take_away(desk, group, &place.path);
                return;
            }
            right = at.left();
        } else if !place.about.is_empty() {
            let end = pos2(right, rect.center().y);
            let look = if group == Group::Drives { Type::NumberSmall } else { Type::Small };
            let room = rect.width() * 0.4;
            let words = paint::end_of(ui.painter(), &place.about, room, look);
            right = paint::text(ui.painter(), end, Align2::RIGHT_CENTER, words, look, tokens::TEXT_MUTED).left();
        }
        let name = Rect::from_min_max(
            pos2(sign.x + tokens::ICON / 2.0 + tokens::SPACE_2, rect.top()),
            pos2(right - tokens::SPACE_1, rect.bottom()),
        );
        let color = if place.is_offline { tokens::TEXT_MUTED } else { tokens::TEXT };
        paint::text_in(ui.painter(), name, Align2::LEFT_CENTER, &place.words, Type::Label, color);
        if response.clicked() {
            desk.app.browse.go(&place.path);
        }
        if let Some(at) = keys::menu_wanted(&response) {
            self.open_menu(ui.ctx(), Which::Side(group, place.path.clone()), at);
        }
        let path = place.path.display().to_string();
        tip(response, &path, None);
        self.onto_folder(ui, desk, rect, &place.path);
    }

    /// Folders let go here are pinned.
    fn pin_here(&mut self, ui: &mut Ui, desk: &mut Desk, group: Group) {
        let rect = next(ui);
        paint::dashed(ui.painter(), rect.shrink(tokens::HAIRLINE), tokens::BORDER_CONTROL);
        let words = text("browse.pin_here");
        paint::text_in(ui.painter(), rect, Align2::CENTER_CENTER, words, Type::Label, tokens::TEXT_MUTED);
        if self.over(ui, rect).is_none() {
            return;
        }
        lit(ui, rect);
        if let Some(carried) = self.carried.take_if(|c| c.let_go) {
            pin(desk, group, &carried.paths, true);
        }
    }
}

/// Room for the next row.
fn next(ui: &mut Ui) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), tokens::MEDIA_ROW), Sense::hover()).0
}

fn unsaved(folder: &Path) -> Place {
    let words = Group::Unsaved.words().to_owned();
    Place { path: folder.to_path_buf(), words, icon: "bin", about: String::new(), is_offline: false }
}

fn folders(all: &[PathBuf]) -> Vec<Place> {
    let names: Vec<_> = all.iter().map(|p| shown::name_of(p)).collect();
    let is_alone = |name: &String| names.iter().filter(|n| *n == name).count() < 2;
    let one = |(path, words): (&PathBuf, &String)| Place {
        path: path.clone(),
        words: words.clone(),
        icon: "bin",
        about: path.parent().filter(|_| !is_alone(words)).map(shown::name_of).unwrap_or_default(),
        is_offline: false,
    };
    all.iter().zip(&names).map(one).collect()
}

fn drives(desk: &Desk) -> Vec<Place> {
    let one = |drive: &app_browse::Drive| Place {
        path: drive.path.clone(),
        words: match (drive.name.as_str(), drive.letter.as_str()) {
            ("", letter) => letter.to_owned(),
            (name, letter) => format!("{name} ({letter})"),
        },
        icon: if drive.is_offline { "drive_offline" } else { "drive" },
        about: match drive.free {
            _ if drive.is_offline => text("browse.offline").to_owned(),
            free => free.map(bytes).unwrap_or_default(),
        },
        is_offline: drive.is_offline,
    };
    desk.app.browse.drives.list.iter().map(one).collect()
}

pub fn pin(desk: &mut Desk, group: Group, folders: &[PathBuf], on: bool) {
    if group == Group::Project {
        let done = desk.app.pin_in_project(folders, on);
        desk.check(done);
    } else {
        desk.app.pin_everywhere(folders, on);
    }
}

pub fn take_away(desk: &mut Desk, group: Group, folder: &PathBuf) {
    if group.is_pins() {
        pin(desk, group, std::slice::from_ref(folder), false);
    } else {
        desk.app.browse.kept.forget_used(folder);
    }
}
