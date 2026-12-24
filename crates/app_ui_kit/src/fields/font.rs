//! The font of a text: its family, its style and what else it can do. While a list is open the text shows the one the
//! pointer is on.

use super::choice::{Tried, try_out};
use super::{Field, now, touched};
use crate::Desk;
use crate::buttons::{dropdown, tip};
use crate::menu::{self, Menu, Pointed, Row};
use crate::paint::width;
use crate::tokens::{self, Type};
use app_labels::find::fits;
use app_project::content::{Font, Tags};
use app_project::{Address, Value};
use app_text::FontStyle;
use egui::{Id, Rect, Response, Ui, vec2};
use std::sync::Arc;

/// So long the pointer rests on a font before it is opened, in seconds: he may only be passing.
const REST: f64 = 0.12;

/// As wide as its words and no wider than there is room.
fn button(ui: &Ui, id: Id, rect: Rect, words: &str) -> Response {
    let wide = width(ui.painter(), words, Type::LabelStrong) + tokens::ICON + tokens::SPACE_1;
    dropdown(ui, id, rect.with_min_x((rect.right() - wide).max(rect.left())), words)
}

fn open(ui: &Ui, list: Id, rect: Rect) {
    menu::open(ui.ctx(), list, rect.left_bottom() + vec2(0.0, tokens::SPACE_1), rect.width());
}

/// The rows that fit what he types, those that fit best first. Gives the one the pointer is on, and if it was clicked.
fn rows(m: &mut Menu<'_>, typed: &str, names: &[String], current: Option<&str>) -> Option<(usize, bool)> {
    let mut fitting: Vec<_> = names.iter().enumerate().filter_map(|(i, n)| Some((fits(n, typed)?, i, n))).collect();
    if !typed.is_empty() {
        fitting.sort_by_key(|(score, i, _)| (std::cmp::Reverse(*score), *i));
    }
    let mut on = None;
    for (_, i, words) in fitting {
        match m.row(&Row { words, current: current == Some(words), ..Row::default() }) {
            Pointed::No => {}
            Pointed::Over => on = Some((i, false)),
            Pointed::Chosen => on = Some((i, true)),
        }
    }
    on
}

/// Which row he rests on. A click counts at once.
fn rested(ui: &Ui, list: Id, on: Option<(usize, bool)>) -> Option<(usize, bool)> {
    let slot = list.with("rested");
    let time = ui.input(|i| i.time);
    let (was, since) = ui.ctx().data(|d| d.get_temp::<(Option<usize>, f64)>(slot)).unwrap_or((None, time));
    let row = on.map(|(row, _)| row);
    let since = if was == row { since } else { time };
    ui.ctx().data_mut(|d| d.insert_temp(slot, (row, since)));
    if time - since < REST && on.is_some_and(|(_, chosen)| !chosen) {
        ui.ctx().request_repaint();
        return None;
    }
    on
}

pub(super) fn font(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, font: &Font) {
    let mut response = button(ui, field.id, rect, &font.family);
    if desk.app.fonts.is_missing(font) {
        response = tip(response, app_labels::text("message.font_missing"), None);
    }
    touched(ui, desk, field, &response, None);
    let list = field.id.with("fonts");
    if response.clicked() {
        open(ui, list, rect);
    }
    if !menu::is_open(ui.ctx(), list) && !Tried::is_going(ui.ctx(), list) {
        return;
    }
    let families = desk.app.fonts.families();
    // While a font is tried out, the one he had is still the violet one.
    let had = Tried::keep(ui.ctx(), list, || font.family.clone());
    let mut on = None;
    menu::searched(ui.ctx(), list, |m, typed| {
        on = rows(m, typed, &families, Some(&had));
        m.line();
        m.command(desk, "text.load_font");
    });
    let on = rested(ui, list, on);
    let style = on.and_then(|(row, chosen)| Some((desk.app.fonts.plain_style(families.get(row)?)?, chosen)));
    try_font(ui, desk, field.at, list, style);
}

fn try_font(ui: &Ui, desk: &mut Desk, at: &Address, list: Id, style: Option<(FontStyle, bool)>) {
    let chosen = style.as_ref().is_some_and(|(_, chosen)| *chosen);
    try_out(ui, desk, at, list, chosen, style.map(|(style, _)| move |desk: &mut Desk| desk.app.drag_font(at, &style)));
}

/// The row under the font. It is no value of its own: a style is a font, and where its axes stand.
pub(crate) fn style(ui: &Ui, desk: &mut Desk, at: &Address, id: Id, rect: Rect) {
    let Some(Value::Font(font)) = now(desk, at) else { return };
    let name = desk.app.font_style(at).unwrap_or_else(|| app_labels::text("font.own_style").to_owned());
    let list = id.with("styles");
    if button(ui, id, rect, &name).clicked() {
        open(ui, list, rect);
    }
    if !menu::is_open(ui.ctx(), list) && !Tried::is_going(ui.ctx(), list) {
        return;
    }
    let styles = desk.app.fonts.styles(&font.family);
    let names: Vec<_> = styles.iter().map(|s| s.name.clone()).collect();
    let had = Tried::keep(ui.ctx(), list, || name);
    let mut on = None;
    menu::searched(ui.ctx(), list, |m, typed| on = rows(m, typed, &names, Some(&had)));
    let style = on.and_then(|(row, chosen)| Some((styles.get(row)?.clone(), chosen)));
    try_font(ui, desk, at, list, style);
}

/// What the font can do that he may switch on, with its name. The rest is done by itself, or means nothing alone.
fn feature(tag: &str) -> Option<String> {
    let key = format!("feature.{tag}");
    if let Some(name) = app_labels::get(&key) {
        return Some(name.text.to_owned());
    }
    let numbered = |kind: &str| tag.strip_prefix(kind)?.parse::<u8>().ok().map(|n| (kind.to_owned(), n));
    let (kind, number) = numbered("ss").or_else(|| numbered("cv"))?;
    Some(format!("{} {number}", app_labels::text(&format!("feature.{kind}"))))
}

pub(super) fn features(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, on: &Tags) {
    let names: Vec<_> = on.iter().map(|tag| feature(tag).unwrap_or_else(|| tag.to_string())).collect();
    let words = if names.is_empty() { app_labels::text("font.no_features").to_owned() } else { names.join(", ") };
    let response = button(ui, field.id, rect, &words);
    touched(ui, desk, field, &response, None);
    let Some(Value::Font(font)) = now(desk, &Address::new(field.at.owner, "font")) else { return };
    let list = field.id.with("features");
    let face = desk.app.fonts.face(&font);
    let all: Vec<_> =
        face.iter().flat_map(|f| &f.features).filter_map(|t| Some((Arc::clone(t), feature(t)?))).collect();
    if response.clicked() && !all.is_empty() {
        open(ui, list, rect);
    }
    menu::show(ui.ctx(), list, |m| {
        for (tag, name) in &all {
            let is_on = on.contains(tag);
            if m.row(&Row { words: name, current: is_on, ..Row::default() }) == Pointed::Chosen {
                let mut new: Vec<_> = on.iter().filter(|t| *t != tag).cloned().collect();
                if !is_on {
                    new.push(Arc::clone(tag));
                    new.sort();
                }
                super::put(desk, field, false, Value::Tags(new.into()));
            }
        }
    });
}
