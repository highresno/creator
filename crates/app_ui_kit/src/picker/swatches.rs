//! The colours he used last, and those he keeps in folders. They are in `App::shelf`.

use super::lines::heading_menu;
use super::{Open, Rows};
use crate::menu::{self, Pointed, Row};
use crate::reorder::{self, Along};
use crate::swatch::swatch;
use crate::text_input::{self, Typing};
use crate::tokens::{self, Type};
use crate::{Desk, buttons, icons, keys, paint};
use app_color::Picked;
use app_commands::Shelf;
use app_commands::shelf::{Color, same};
use egui::{Align, Align2, Id, Rect, Sense, Ui, pos2, vec2};

/// What gets a new name now, and what he has typed.
#[derive(Debug, Clone, PartialEq)]
pub enum Naming {
    Folder(String),
    Swatch(usize, String),
}

/// Tiles as large as they must be for a row to be full.
fn grid(left: f32, right: f32, top: f32, count: usize) -> Vec<Rect> {
    let gap = tokens::SWATCH_GAP;
    let in_a_row = (((right - left + gap) / (tokens::SWATCH_LEAST + gap)) as usize).max(1);
    let size = (right - left + gap) / in_a_row as f32 - gap;
    let place = |i: usize| {
        let step = vec2((i % in_a_row) as f32, (i / in_a_row) as f32) * (size + gap);
        Rect::from_min_size(pos2(left, top) + step, vec2(size, size))
    };
    (0..count).map(place).collect()
}

/// One row, newest first.
pub fn recent(ui: &Ui, shelf: &Shelf, now: &mut Open, rows: &mut Rows) {
    let head = rows.next(tokens::CONTROL_SMALL);
    text_in_small(ui, head, app_labels::text("picker.recent"));
    rows.y -= tokens::SPACE_1;
    let places = grid(rows.left, rows.right, rows.y, shelf.recent.len());
    let top = rows.y;
    for (i, (color, rect)) in shelf.recent.iter().zip(&places).enumerate().filter(|(_, (_, r))| r.top() <= top) {
        choose(ui, now, ui.scope_id().with(("recent", i)), *rect, *color, "");
    }
    rows.next(places.first().map_or(0.0, Rect::height));
}

fn text_in_small(ui: &Ui, rect: Rect, words: &str) {
    paint::text_in(ui.painter(), rect, Align2::LEFT_CENTER, words, Type::Small, tokens::TEXT_MUTED);
}

/// A swatch that is taken with a click.
fn choose(ui: &Ui, now: &mut Open, id: Id, rect: Rect, color: Color, name: &str) -> egui::Response {
    let response = swatch(ui, id, rect, color, same(&color, &now.picked.color()));
    let hex = app_color::hex(Picked::of(color, None));
    let words = if name.is_empty() || name == hex { hex } else { format!("{name} {hex}") };
    let response = buttons::tip(response, &words, None);
    if response.clicked() {
        now.change(Picked::of(color, Some(now.picked)));
    }
    response
}

pub fn folder(ui: &mut Ui, desk: &mut Desk, now: &mut Open, rows: &mut Rows) {
    let head = rows.next(tokens::CONTROL_SMALL);
    rows.y -= tokens::SPACE_1;
    folder_name(ui, &mut desk.app.shelf, now, head);
    let shelf = &mut desk.app.shelf;
    let count = shelf.swatches().len();
    let places = grid(rows.left, rows.right, rows.y, count + 1);
    let list = ui.scope_id().with(("folder", shelf.open()));
    let (add, own) = match places.split_last() {
        Some((add, own)) => (*add, own),
        None => return,
    };
    let order = reorder::run(ui, list, Along::Grid, own);
    let (still, carried): (Vec<_>, Vec<_>) = (0..count).partition(|i| !order.carried.contains(i));
    let mut wanted = None;
    for i in still.into_iter().chain(carried) {
        let (Some(item), Some(rect)) = (shelf.swatches().get(i), order.places.get(i)) else { continue };
        let response = choose(ui, now, list.with(i), *rect, item.color, &item.words());
        reorder::grab(list, &response, i, &[]);
        if let Some(at) = keys::menu_wanted(&response) {
            wanted = Some((i, at));
        }
    }
    if let Some(order) = order.dropped {
        shelf.sort_swatches(&order);
    }
    if let Some((i, at)) = wanted {
        menu::open(ui.ctx(), list.with(("menu", i)), at, 0.0);
    }
    (0..count).for_each(|i| menu::show(ui.ctx(), list.with(("menu", i)), |m| swatch_menu(m, shelf, now, i)));
    if let Some(Naming::Swatch(i, _)) = now.naming
        && let Some(rect) = own.get(i)
    {
        let left = (rect.left() + tokens::SPACE_1).min(rows.right - tokens::FIELD_WIDTH * 2.0);
        let field = Rect::from_min_size(pos2(left, rect.top()), vec2(tokens::FIELD_WIDTH * 2.0, tokens::RENAME_HEIGHT));
        name_field(ui, shelf, now, field);
    }
    let response = ui.interact(add, list.with("add"), Sense::click());
    let color = if response.hovered() { tokens::TEXT } else { tokens::TEXT_MUTED };
    paint::dashed(ui.painter(), add, if response.hovered() { tokens::TEXT_MUTED } else { tokens::BORDER_CONTROL });
    icons::icon(ui.painter(), "plus", add.center(), tokens::ICON_CLOSE, color);
    if buttons::tip(response, app_labels::text("picker.add_swatch"), None).clicked() {
        shelf.add_swatch(now.picked.color());
    }
    rows.next(add.bottom() - rows.y);
}

/// The name of the open folder: a menu with all folders, and what can be done with this one.
fn folder_name(ui: &mut Ui, shelf: &mut Shelf, now: &mut Open, rect: Rect) {
    let id = ui.scope_id().with("folders");
    if matches!(now.naming, Some(Naming::Folder(_))) {
        let middle = Rect::from_center_size(rect.center(), vec2(rect.width(), tokens::RENAME_HEIGHT));
        name_field(ui, shelf, now, middle.with_max_x(rect.left() + tokens::FIELD_WIDTH * 2.0));
        return;
    }
    let Some(open) = shelf.folders().get(shelf.open()) else { return };
    let (words, count) = (app_labels::name(&open.name, None), open.swatches.len().to_string());
    if let Some(at) = heading_menu(ui, id, rect, &words, &count) {
        menu::open(ui.ctx(), id, at, 0.0);
    }
    menu::show(ui.ctx(), id, |m| {
        let mut chosen = None;
        for (i, folder) in shelf.folders().iter().enumerate() {
            let words = app_labels::name(&folder.name, None);
            let count = folder.swatches.len().to_string();
            let strip: Vec<_> = folder.swatches.iter().take(6).map(|s| tokens::picked(s.color)).collect();
            let row =
                Row { words: &words, strip: &strip, key: Some(&count), current: i == shelf.open(), ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                chosen = Some(i);
            }
        }
        if let Some(chosen) = chosen {
            shelf.open_folder(chosen);
        }
        m.line();
        if m.pressed("picker.new_folder", "plus", false) {
            shelf.add_folder();
            now.naming = Some(Naming::Folder(folder_words(shelf)));
        }
        if m.pressed("picker.rename_folder", "rename", false) {
            now.naming = Some(Naming::Folder(folder_words(shelf)));
        }
        // All in it goes with it and undo does not reach here, so it lies one step further in.
        if shelf.folders().len() > 1 {
            let words = app_labels::text("picker.delete_folder");
            m.submenu(&Row { words, icon: Some("delete"), danger: true, ..Row::default() }, |m| {
                if m.pressed("picker.delete_folder_sure", "delete", true) {
                    shelf.delete_folder();
                }
            });
        }
    });
}

fn folder_words(shelf: &Shelf) -> String {
    shelf.folders().get(shelf.open()).map(|f| app_labels::name(&f.name, None)).unwrap_or_default()
}

fn swatch_menu(m: &mut menu::Menu<'_>, shelf: &mut Shelf, now: &mut Open, i: usize) {
    let Some(item) = shelf.swatches().get(i).cloned() else { return };
    m.heading(&item.words());
    if m.pressed("picker.rename", "rename", false) {
        now.naming = Some(Naming::Swatch(i, item.words()));
    }
    let mut set = |change: &dyn Fn(&mut app_commands::shelf::Swatch)| {
        if let Some(swatch) = shelf.folder().and_then(|f| f.swatches.get_mut(i)) {
            change(swatch);
        }
    };
    if item.name.is_renamed() && m.pressed("picker.reset_name", "revert", false) {
        set(&|s| s.name = s.name.renamed(""));
    }
    let color = now.picked.color();
    if m.pressed("picker.replace", "swap", false) {
        set(&|s| s.color = color);
    }
    if m.pressed("picker.copy_hex", "copy", false) {
        m.copy_text(app_color::hex(Picked::of(item.color, None)));
    }
    let others: Vec<_> = shelf.folders().iter().enumerate().filter(|(f, _)| *f != shelf.open()).collect();
    let others: Vec<_> = others.into_iter().map(|(f, folder)| (f, app_labels::name(&folder.name, None))).collect();
    if !others.is_empty() {
        let words = app_labels::text("picker.move_to");
        m.submenu(&Row { words, icon: Some("folder"), ..Row::default() }, |m| {
            for (to, words) in &others {
                if m.row(&Row { words, ..Row::default() }) == Pointed::Chosen {
                    shelf.move_swatch(i, *to);
                }
            }
        });
    }
    m.line();
    if m.pressed("picker.delete_swatch", "delete", true)
        && let Some(folder) = shelf.folder()
    {
        folder.swatches.remove(i);
    }
}

fn name_field(ui: &mut Ui, shelf: &mut Shelf, now: &mut Open, rect: Rect) {
    let Some(mut naming) = now.naming.take() else { return };
    let (Naming::Folder(typed) | Naming::Swatch(_, typed)) = &mut naming;
    let typing = text_input::over(ui, ui.scope_id().with("name"), rect, typed, Type::LabelStrong, Align::LEFT);
    match typing {
        Typing::Going => now.naming = Some(naming),
        Typing::Done => {
            let folder = shelf.folder();
            let (name, was, typed) = match (&naming, folder) {
                (Naming::Folder(typed), Some(folder)) => {
                    let was = app_labels::name(&folder.name, None);
                    (&mut folder.name, was, typed)
                }
                (Naming::Swatch(i, typed), Some(folder)) => {
                    let Some(swatch) = folder.swatches.get_mut(*i) else { return };
                    let was = swatch.words();
                    (&mut swatch.name, was, typed)
                }
                _ => return,
            };
            // Emptied: it keeps the name it had.
            if !typed.trim().is_empty() && *typed != was {
                *name = name.renamed(typed);
            }
        }
        Typing::Dropped => {}
    }
}
