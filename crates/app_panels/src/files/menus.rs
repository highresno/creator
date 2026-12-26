//! The menus of the window for files.

use super::side::{Group, pin, take_away};
use super::{FilesWindow, shown};
use app_browse::SortBy;
use app_commands::browse::BrowseKept;
use app_commands::keys::{FileKey, key_in_files};
use app_labels::{of, text};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2, tokens};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Which {
    /// Of what is picked. This is the one he pointed at.
    Item(PathBuf),
    /// Between the files.
    Empty,
    /// Where this folder is pinned.
    Pin(PathBuf),
    Side(Group, PathBuf),
    Options,
}

fn id() -> Id {
    Id::unique("files_menu")
}

pub fn open(ctx: &Context, at: Pos2) {
    menu::open(ctx, id(), at, tokens::MENU_MIN_WIDTH);
}

fn choose(m: &mut Menu<'_>, words: &str, icon: &str, key: Option<FileKey>) -> bool {
    let row = Row { words: text(words), icon: Some(icon), key: key.and_then(key_in_files), ..Row::default() };
    m.row(&row) == Pointed::Chosen
}

impl FilesWindow {
    pub(super) fn show_menus(&mut self, ctx: &Context, desk: &mut Desk) {
        let Some(which) = self.menu.take() else { return };
        menu::show(ctx, id(), |m| match &which {
            Which::Item(path) => self.item(m, desk, path),
            Which::Empty => {
                new_folder(m, desk);
                m.line();
                pins(m, desk, &self.folder.clone());
            }
            Which::Pin(folder) => pins(m, desk, folder),
            Which::Side(group, folder) => of_place(m, desk, *group, folder),
            Which::Options => self.options(m, desk),
        });
        if menu::is_open(ctx, id()) {
            self.menu = Some(which);
        }
    }

    fn item(&mut self, m: &mut Menu<'_>, desk: &mut Desk, path: &Path) {
        let picked = desk.app.browse.picked();
        let Some(item) = picked.iter().find(|i| i.path == path).cloned() else { return };
        let is_one = picked.len() == 1;
        if is_one && item.is_folder && choose(m, "browse.open", "bin", Some(FileKey::Open)) {
            desk.app.browse.go(path);
        }
        if is_one && !item.is_folder && choose(m, "browse.look", "eye", Some(FileKey::Look)) {
            self.is_large = true;
        }
        let folders: Vec<_> = picked.iter().filter(|i| i.is_folder).map(|i| i.path.clone()).collect();
        if is_one && item.is_folder {
            m.line();
            pins(m, desk, path);
        } else if folders.len() == picked.len() {
            m.line();
            for (group, words) in [(Group::Project, "browse.pin_in_project"), (Group::Create, "browse.pin_in_create")] {
                if choose(m, words, "pin", None) {
                    pin(desk, group, &folders, true);
                }
            }
        }
        m.line();
        new_folder(m, desk);
        if is_one && choose(m, "menu.rename", "rename", Some(FileKey::Rename)) {
            desk.app.browse.open.iter_mut().for_each(|open| open.rename = Some(path.to_path_buf()));
        }
        let key = key_in_files(FileKey::Delete);
        let row = Row { words: text("browse.delete"), icon: Some("delete"), key, danger: true, ..Row::default() };
        if m.row(&row) == Pointed::Chosen {
            desk.app.delete_picked_files();
        }
    }

    fn options(&mut self, m: &mut Menu<'_>, desk: &mut Desk) {
        let browse = &mut desk.app.browse;
        m.heading(text("browse.sort"));
        let now = browse.kept.sort_by();
        for by in SortBy::ALL {
            let sign = if browse.kept.down { "chevron_down" } else { "sort_up" };
            let current = by == now;
            let row = Row { words: of("browse_sort", by.code()), current, stays: true, ..Row::default() };
            if m.row(&Row { icon: current.then_some(sign), ..row }) == Pointed::Chosen {
                browse.sort_by(by);
            }
        }
        m.line();
        m.heading(text("browse.size"));
        for (n, tile) in BrowseKept::TILES.into_iter().enumerate() {
            let words = text(&format!("browse.size_{n}")).to_owned();
            let current = browse.shows_pictures() && browse.kept.tile == tile;
            if m.row(&Row { words: &words, current, stays: true, ..Row::default() }) == Pointed::Chosen {
                browse.kept.tile = tile;
                browse.show_pictures(true);
                self.moved = 0.0;
            }
        }
        m.line();
        let current = browse.open.as_ref().is_some_and(|o| o.is_below());
        let row = Row { words: text("browse.below"), current, stays: true, ..Row::default() };
        if m.row(&row) == Pointed::Chosen {
            browse.turn_below();
            self.moved = 0.0;
        }
    }
}

fn new_folder(m: &mut Menu<'_>, desk: &mut Desk) {
    if choose(m, "browse.new_folder", "command.media.new_bin", Some(FileKey::NewFolder)) {
        desk.app.new_folder();
    }
}

/// In the project, in all of them, or in both. What is on is violet, and the same row takes it away.
fn pins(m: &mut Menu<'_>, desk: &mut Desk, folder: &Path) {
    let on = [
        (Group::Project, "browse.pin_in_project", "browse.in_project", shown::is_in_project(desk, folder)),
        (Group::Create, "browse.pin_in_create", "browse.in_create", shown::is_in_create(desk, folder)),
    ];
    for (group, not_yet, already, is_on) in on {
        let words = text(if is_on { already } else { not_yet });
        let icon = Some(if is_on { "unpin" } else { "pin" });
        if m.row(&Row { words, icon, current: is_on, ..Row::default() }) == Pointed::Chosen {
            pin(desk, group, &[folder.to_path_buf()], !is_on);
        }
    }
}

fn of_place(m: &mut Menu<'_>, desk: &mut Desk, group: Group, folder: &PathBuf) {
    if choose(m, "browse.open", "bin", None) {
        desk.app.browse.go(folder);
    }
    m.line();
    pins(m, desk, folder);
    if group == Group::LastUsed && choose(m, "browse.forget", "close", None) {
        take_away(desk, group, folder);
    }
}
