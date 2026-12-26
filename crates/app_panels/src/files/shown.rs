//! The files themselves: where each stands, and what the pointer does with them.

use super::menus::Which;
use super::{Carried, FilesWindow};
use crate::media::grid::Tiles;
use app_browse::{Item, State, same};
use app_commands::Pick;
use app_commands::browse::Browse;
use app_labels::{filled, text};
use app_ui_kit::pointer::{Listed, listed};
use app_ui_kit::{
    Context, Desk, Id, PointerButton, Rect, Response, Sense, Ui, Vec2, keys, paint, pos2, rename, tokens, vec2,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a folder is called on the screen: a drive by its letter.
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    name.unwrap_or_else(|| {
        let whole = path.display().to_string();
        let short = whole.trim_end_matches(['\\', '/']);
        if short.is_empty() { whole } else { short.to_owned() }
    })
}

pub fn project_pins(desk: &Desk) -> Vec<PathBuf> {
    desk.app.store.project().pinned_folders().iter().map(|p| PathBuf::from(&**p)).collect()
}

pub fn is_in_project(desk: &Desk, folder: &Path) -> bool {
    project_pins(desk).iter().any(|p| same(p, folder))
}

pub fn is_in_create(desk: &Desk, folder: &Path) -> bool {
    desk.app.browse.kept.pins.iter().any(|p| same(p, folder))
}

pub fn is_pinned(desk: &Desk, folder: &Path) -> bool {
    is_in_project(desk, folder) || is_in_create(desk, folder)
}

/// A box he draws from empty ground, counted from the corner of all of them, and what was picked before.
pub struct Boxed {
    from: Vec2,
    was: BTreeSet<PathBuf>,
}

/// Where they stand, counted from the corner of all of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Places {
    Rows {
        width: f32,
    },
    /// So many folders first, as small buttons, and then the files as pictures.
    Pictures {
        width: f32,
        folders: usize,
        tiles: Tiles,
    },
}

impl Default for Places {
    fn default() -> Self {
        Self::Rows { width: 0.0 }
    }
}

/// The least width of a folder among pictures.
const FOLDER: f32 = 132.0;

impl Places {
    fn new(browse: &Browse, width: f32) -> Self {
        if !browse.shows_pictures() {
            return Self::Rows { width };
        }
        let folders = browse.reader.items.partition_point(|i| i.is_folder);
        Self::Pictures { width, folders, tiles: Tiles::new(width, browse.kept.tile, false) }
    }

    /// How many folders stand beside each other, and how wide each is.
    fn folders(width: f32) -> (usize, f32) {
        let room = width - 2.0 * tokens::SPACE_3;
        let count = ((room + tokens::SPACE_2) / (FOLDER + tokens::SPACE_2)).floor().max(1.0);
        (count as usize, (room - (count - 1.0) * tokens::SPACE_2) / count)
    }

    /// Where the pictures begin.
    fn under_folders(width: f32, folders: usize) -> f32 {
        let rows = folders.div_ceil(Self::folders(width).0) as f32;
        if folders == 0 { 0.0 } else { tokens::SPACE_1 + rows * (tokens::CONTROL + tokens::SPACE_2) }
    }

    pub fn of(&self, n: usize) -> Rect {
        match *self {
            Self::Rows { width } => {
                let top = n as f32 * tokens::MEDIA_ROW;
                Rect::from_min_size(pos2(0.0, top), vec2(width, tokens::MEDIA_ROW))
            }
            Self::Pictures { width, folders, .. } if n < folders => {
                let (columns, wide) = Self::folders(width);
                let at = pos2(
                    tokens::SPACE_3 + (n % columns) as f32 * (wide + tokens::SPACE_2),
                    tokens::SPACE_3 + (n / columns) as f32 * (tokens::CONTROL + tokens::SPACE_2),
                );
                Rect::from_min_size(at, vec2(wide, tokens::CONTROL))
            }
            Self::Pictures { width, folders, tiles } => {
                tiles.place(n - folders).translate(vec2(0.0, Self::under_folders(width, folders)))
            }
        }
    }

    fn height(&self, count: usize) -> f32 {
        match *self {
            Self::Rows { .. } => count as f32 * tokens::MEDIA_ROW + tokens::MEDIA_FREE,
            Self::Pictures { width, folders, tiles } => {
                Self::under_folders(width, folders) + tiles.height(count.saturating_sub(folders))
            }
        }
    }

    /// The nearest in another row, right over or under this one.
    fn beside(&self, n: usize, count: usize, down: i8) -> Option<usize> {
        let from = self.of(n).center();
        let far = |m: &usize| {
            let by = self.of(*m).center() - from;
            // One row counts for more than anything to the side.
            (by.y.abs() * 1000.0 + by.x.abs(), by.y * f32::from(down) > 1.0)
        };
        let others = (0..count).map(|m| (m, far(&m))).filter(|(_, (_, is_there))| *is_there);
        others.min_by(|a, b| a.1.0.total_cmp(&b.1.0)).map(|(m, _)| m)
    }
}

impl FilesWindow {
    /// Where an arrow key goes to.
    pub(super) fn next(&self, browse: &Browse, x: i8, y: i8) -> Option<usize> {
        let count = browse.reader.items.len();
        let last = count.checked_sub(1)?;
        let Some(now) = browse.at() else { return Some(if x + y < 0 { last } else { 0 }) };
        if y != 0 && !self.is_large && matches!(self.places, Places::Pictures { .. }) {
            return self.places.beside(now, count, y);
        }
        Some(now.saturating_add_signed(isize::from(x + y)).min(last))
    }

    pub(super) fn files(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let browse = &desk.app.browse;
        if let State::Failed(why) = browse.reader.state {
            return Self::trouble(ui, desk, room, why);
        }
        let is_list = !browse.shows_pictures();
        let (heads, rows) = room.split_top_bottom_at_y(room.top() + if is_list { tokens::MEDIA_ROW } else { 0.0 });
        self.background(ui, desk, rows);
        if is_list {
            self.heads(ui, desk, heads);
        }
        if desk.app.browse.reader.items.is_empty() {
            if desk.app.browse.reader.state != State::Reading {
                Self::is_empty(ui, desk, rows);
            }
            return;
        }
        self.places = Places::new(&desk.app.browse, rows.width());
        self.scroll(ui, desk, rows);
        let corner = rows.min.to_vec2() - vec2(0.0, self.moved);
        let place = |n: usize| self.places.of(n).translate(corner);
        let is_seen = |place: &Rect| place.bottom() >= rows.top() && place.top() <= rows.bottom();
        let items = desk.app.browse.reader.items.iter().enumerate().map(|(n, item)| (place(n), item));
        let seen: Vec<_> = items.filter(|(place, _)| is_seen(place)).map(|(p, i)| (p, Arc::clone(i))).collect();
        app_ui_kit::panel::inside(ui, rows, "rows", |ui| {
            for (place, item) in seen {
                match (is_list, item.is_folder) {
                    (true, _) => self.row(ui, desk, &item, place),
                    (_, true) => self.folder_tile(ui, desk, &item, place),
                    _ => self.tile(ui, desk, &item, place),
                }
            }
        });
        self.pick_in_box(ui, desk, rows);
    }

    fn is_empty(ui: &Ui, desk: &mut Desk, room: Rect) {
        let typed = desk.app.browse.open.as_ref().map(|o| o.typed().trim().to_owned()).unwrap_or_default();
        if !typed.is_empty() {
            Self::nothing(ui, room, "search", &filled("browse.no_match", &typed), None);
        } else if Self::nothing(ui, room, "bin", text("browse.empty"), Some(text("browse.new_folder"))) {
            desk.app.new_folder();
        }
    }

    /// Between and under them: a click lets go of what is picked, and a drag draws a box around those he wants.
    fn background(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let response = ui.interact(rect, ui.scope_id().with("background"), Sense::click_and_drag());
        let adds = keys::adds_to_pick(ui.ctx());
        let Some(open) = &desk.app.browse.open else { return };
        if response.drag_started_by(PointerButton::Primary)
            && open.what.takes_several()
            && let Some(from) = keys::pressed_at(ui.ctx())
        {
            let was = if adds { open.picked.clone() } else { BTreeSet::new() };
            self.boxed = Some(Boxed { from: from - rect.min + vec2(0.0, self.moved), was });
        }
        if response.clicked() && !adds {
            desk.app.browse.pick_none();
        }
        if let Some(at) = keys::menu_wanted(&response) {
            self.open_menu(ui.ctx(), Which::Empty, at);
        }
    }

    /// Esc or the right button while he draws the box: what was picked before is picked again.
    pub(super) fn leave_box(&mut self, ctx: &Context, desk: &mut Desk) {
        if self.boxed.is_some()
            && keys::cancelled(ctx)
            && let (Some(boxed), Some(open)) = (self.boxed.take(), &mut desk.app.browse.open)
        {
            open.picked = boxed.was;
        }
    }

    fn pick_in_box(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let Some(boxed) = self.boxed.take() else { return };
        let browse = &mut desk.app.browse;
        let Some(open) = &mut browse.open else { return };
        let Some(pointer) = ui.ctx().pointer_latest_pos() else { return };
        // It stays around them when he scrolls.
        let moved = vec2(0.0, self.moved);
        let to = pointer.clamp(rect.min, rect.max) - rect.min + moved;
        let drawn = Rect::from_two_pos(boxed.from.to_pos2(), to.to_pos2());
        let inside = browse.reader.items.iter().enumerate().filter(|(n, _)| self.places.of(*n).intersects(drawn));
        open.picked = inside.map(|(_, item)| item.path.clone()).chain(boxed.was.iter().cloned()).collect();
        paint::dashed(ui.painter(), drawn.translate(rect.min.to_vec2() - moved), tokens::TEXT_MUTED);
        if ui.input(|i| i.pointer.primary_down()) {
            self.boxed = Some(boxed);
        }
    }

    fn scroll(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let browse = &mut desk.app.browse;
        match listed(ui, rect) {
            Some(Listed::By(by)) => self.moved -= by.y,
            Some(Listed::Size(notches, _)) if browse.shows_pictures() => {
                let [least, most] = app_commands::browse::BrowseKept::TILE;
                browse.kept.tile = (browse.kept.tile * STEP.powf(notches)).clamp(least, most);
                self.places = Places::new(browse, rect.width());
            }
            Some(Listed::Size(..)) | None => {}
        }
        let is_read = browse.reader.state != State::Reading;
        let Some(open) = &mut browse.open else { return };
        for (wanted, renames) in [(open.reveal.take(), false), (open.rename.take(), true)] {
            let Some(path) = wanted else { continue };
            let found = browse.reader.items.iter().enumerate().find(|(_, i)| i.path == path);
            if let Some((n, item)) = found {
                let place = self.places.of(n);
                let lowest = place.bottom() + tokens::SPACE_3 - rect.height();
                self.moved = self.moved.max(lowest).min(place.top() - tokens::SPACE_3);
                if renames {
                    rename::start_word(ui.ctx(), name_id(&path), stem(item));
                }
            } else if !is_read {
                // It is on its way.
                *(if renames { &mut open.rename } else { &mut open.reveal }) = Some(path);
            }
        }
        let most = self.places.height(browse.reader.items.len()) - rect.height();
        self.moved = self.moved.clamp(0.0, most.max(0.0));
    }

    /// What a click, a drag and the right button do, the same for a row and a picture.
    pub(super) fn act(&mut self, ui: &Ui, desk: &mut Desk, item: &Arc<Item>, response: &Response, rect: Rect) {
        let browse = &mut desk.app.browse;
        let is_picked = browse.open.as_ref().is_some_and(|o| o.picked.contains(&item.path));
        if response.clicked() {
            let how = match (keys::fine(ui.ctx()), keys::in_steps(ui.ctx())) {
                (true, keep) => Pick::UpTo { keep },
                (false, true) => Pick::Toggle,
                (false, false) => Pick::Only,
            };
            browse.pick(&item.path, how);
        }
        if response.double_clicked() && !keys::adds_to_pick(ui.ctx()) {
            return browse.open_item(&item.path);
        }
        let menu = keys::menu_wanted(response);
        let drags = response.drag_started_by(PointerButton::Primary);
        if (menu.is_some() || drags) && !is_picked {
            browse.pick(&item.path, Pick::Only);
        }
        if let Some(at) = menu {
            self.open_menu(ui.ctx(), Which::Item(item.path.clone()), at);
        }
        if drags {
            let picked = desk.app.browse.picked();
            let words = match picked.as_slice() {
                [one] => one.name.clone(),
                all => filled("browse.items", &all.len().to_string()),
            };
            let are_folders = picked.iter().all(|i| i.is_folder);
            let paths = picked.iter().map(|i| i.path.clone()).collect();
            self.carried = Some(Carried { paths, are_folders, words, let_go: false });
        }
        if item.is_folder {
            self.onto_folder(ui, desk, rect, &item.path);
        }
    }

    /// The field over its name when he gives it another one. `false` = the name is to be drawn.
    pub(super) fn name_field(&mut self, ui: &mut Ui, desk: &mut Desk, item: &Item, rect: Rect) -> bool {
        let done = rename::word_if_asked(ui, name_id(&item.path), rect, tokens::Type::Label);
        let is_open = done.is_some();
        self.has_name_field |= is_open;
        if let Some(name) = done.flatten() {
            desk.app.rename_file(&item.path, &name);
        }
        is_open
    }
}

/// A notch of the wheel makes the pictures this much larger.
const STEP: f32 = 1.2;

fn name_id(path: &Path) -> Id {
    Id::unique(("name_of_file", path))
}

/// What he changes when he gives it another name: the ending stays.
fn stem(item: &Item) -> &str {
    let end = if item.ending().is_empty() { None } else { item.name.rfind('.') };
    end.and_then(|end| item.name.get(..end)).unwrap_or(&item.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_go_to_the_one_under_it() {
        let tiles = Tiles::new(480.0, 132.0, false);
        let places = Places::Pictures { width: 480.0, folders: 4, tiles };
        assert_eq!((tiles.columns, Places::folders(480.0).0), (3, 3));
        // Three folders and one, then three pictures beside each other.
        assert_eq!(places.beside(0, 10, 1), Some(3));
        assert_eq!(places.beside(3, 10, 1), Some(4));
        assert_eq!(places.beside(5, 10, 1), Some(8));
        assert_eq!(places.beside(5, 10, -1), Some(3));
        assert_eq!(places.beside(9, 10, 1), None);
    }

    #[test]
    fn a_drive_is_called_by_its_letter() {
        assert_eq!(name_of(Path::new("/")), "/");
        assert_eq!(name_of(Path::new("/films/coast")), "coast");
    }
}
