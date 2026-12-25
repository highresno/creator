//! The media as rows, with columns he chooses and sorts by.

use super::menus::Which;
use super::{Media, thumbs};
use app_commands::media::{Column, Entry};
use app_labels::{of, text};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Desk, Id, Rect, Sense, Ui, icons, keys, paint, pos2, tokens, vec2};

/// How wide each column is: as its widest cell. Measured again when something else is found.
#[derive(Default)]
pub struct List {
    measured: Option<Measured>,
    columns: Vec<(Column, f32)>,
}

/// What the widths depend on.
type Measured = (u64, Vec<Column>, bool, Column);

const FILE_MOST: f32 = 360.0;

impl List {
    pub fn width(&self) -> f32 {
        self.columns.iter().map(|(_, wide)| wide + tokens::SPACE_4).sum::<f32>() + tokens::SPACE_4
    }

    fn measure(&mut self, ui: &Ui, desk: &Desk, round: u64, found: &[Entry]) {
        let (project, view) = (desk.app.store.project(), &desk.app.session.media.view);
        let measured = Some((round, view.shown_columns(), view.source_names, view.sort));
        if self.measured == measured {
            return;
        }
        self.measured = measured;
        let painter = ui.painter();
        let of = |column: Column| {
            let sign = if view.sort == column { tokens::ICON_CLOSE + 2.0 } else { 0.0 };
            let head = paint::width(painter, head_words(desk, column), Type::Label) + sign;
            let cells = found.iter().map(|entry| match column {
                Column::Label => tokens::LABEL_SWATCH,
                Column::Kind => tokens::ICON,
                _ => {
                    let words = paint::width(painter, &entry.cell(column, project, view), look(column));
                    words + if column == Column::Name { tokens::MEDIA_MINI[0] + tokens::SPACE_2 } else { 0.0 }
                }
            });
            let wide = cells.fold(head, f32::max).ceil();
            (column, if column == Column::File { wide.min(FILE_MOST) } else { wide })
        };
        self.columns = view.shown_columns().into_iter().map(of).collect();
    }

    /// Where the columns stand in a row that begins at `left`.
    fn places(&self, left: f32, row: Rect) -> Vec<Rect> {
        let mut left = left + tokens::SPACE_4;
        let mut out = Vec::with_capacity(self.columns.len());
        for (_, wide) in &self.columns {
            out.push(Rect::from_min_max(pos2(left, row.top()), pos2(left + wide, row.bottom())));
            left += wide + tokens::SPACE_4;
        }
        out
    }
}

fn look(column: Column) -> Type {
    if column.is_number() { Type::Number } else { Type::Label }
}

fn head_words(desk: &Desk, column: Column) -> &'static str {
    if column == Column::Name && desk.app.session.media.view.source_names {
        return text("media_column.source_name");
    }
    of("media_column", column.code())
}

/// Row `n`, under the heads.
pub fn place_of(rect: Rect, n: usize) -> Rect {
    Rect::from_min_size(pos2(0.0, tokens::MEDIA_ROW * (n + 1) as f32), vec2(rect.width(), tokens::MEDIA_ROW))
}

impl Media {
    pub(super) fn show_list(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.list.measure(ui, desk, self.seen.round, &self.seen.found);
        let left = rect.left() - self.moved.x;
        let rows = rect.with_min_y(rect.top() + tokens::MEDIA_ROW);
        app_ui_kit::panel::inside(ui, rows, "rows", |ui| {
            for n in 0..self.seen.found.len() {
                let row = place_of(rect, n).translate(vec2(rect.left(), rect.top() - self.moved.y));
                if row.bottom() < rows.top() || row.top() > rows.bottom() {
                    continue;
                }
                let Some(entry) = self.seen.found.get(n).cloned() else { break };
                self.list_row(ui, desk, &entry, (row, left));
            }
        });
        self.heads(ui, desk, rect.with_max_y(rect.top() + tokens::MEDIA_ROW), left);
    }

    fn heads(&mut self, ui: &mut Ui, desk: &mut Desk, row: Rect, left: f32) {
        ui.painter().rect_filled(row, tokens::SQUARE, tokens::surface());
        let whole = ui.interact(row, ui.scope_id().with("heads"), Sense::click());
        let mut menu = keys::menu_wanted(&whole);
        let (list, places) = (Id::unique("media_columns"), self.list.places(left, row));
        let order = reorder::run(ui, list, Along::X, &places);
        for (n, place) in order.places.iter().enumerate() {
            let Some((column, _)) = self.list.columns.get(n).copied() else { break };
            let id = ui.scope_id().with(("head", column));
            let response = ui.interact(place.expand2(vec2(tokens::SPACE_2, 0.0)), id, Sense::click_and_drag());
            reorder::grab(list, &response, n, &[]);
            let view = &mut desk.app.session.media.view;
            if response.clicked() {
                if column == Column::Name && keys::in_steps(ui.ctx()) {
                    view.source_names = !view.source_names;
                } else {
                    view.sort_by(column);
                }
            }
            menu = menu.or_else(|| keys::menu_wanted(&response));
            let (sorted, down) = (view.sort == column, view.down);
            let color = if sorted || response.hovered() { tokens::TEXT } else { tokens::TEXT_MUTED };
            let sign = if sorted { tokens::ICON_CLOSE + 2.0 } else { 0.0 };
            let align = if column.is_number() { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            let words = place.with_max_x(place.right() - sign);
            let words = paint::text_in(ui.painter(), words, align, head_words(desk, column), Type::Label, color);
            if sorted {
                let at = pos2(words.right() + 2.0 + tokens::ICON_CLOSE / 2.0, place.center().y);
                let icon = if down { "chevron_down" } else { "sort_up" };
                icons::icon(ui.painter(), icon, at, tokens::ICON_CLOSE, color);
            }
            if column == Column::Name {
                let other = if desk.app.session.media.view.source_names { "set_names" } else { "source_names" };
                app_ui_kit::buttons::tip(response, text(&format!("media.show_{other}")), None);
            }
        }
        paint::bottom_line(ui.painter(), row, tokens::border());
        if let Some(new) = order.dropped {
            let columns = new.iter().filter_map(|n| self.list.columns.get(*n)).map(|(c, _)| *c);
            desk.app.session.media.view.columns = columns.collect();
        }
        if let Some(at) = menu {
            self.menus.open(ui.ctx(), Which::Columns, at);
        }
    }

    fn list_row(&mut self, ui: &mut Ui, desk: &mut Desk, entry: &Entry, (row, left): (Rect, f32)) {
        let id = ui.scope_id().with(("row", entry.thing));
        let response = ui.interact(row, id, Sense::click_and_drag());
        let picked = desk.app.session.media.picked.contains(&entry.thing);
        let tint = if desk.app.preferences.media_row_colors { tokens::ROW_TINT } else { 0.0 };
        let ground = tokens::mix(tokens::kind(entry.kind.code()), tint, tokens::surface());
        let ground = match (picked, response.hovered()) {
            (true, _) => tokens::mix(tokens::accent(), tokens::TINT, tokens::surface()),
            (false, true) => tokens::mix(tokens::surface_raised(), 0.7, ground),
            _ => ground,
        };
        ui.painter().rect_filled(row, tokens::SQUARE, ground);
        paint::bottom_line(ui.painter(), row, tokens::border());
        let places = self.list.places(left, row.with_max_y(row.bottom() - tokens::HAIRLINE));
        for ((column, _), place) in self.list.columns.clone().into_iter().zip(places) {
            if place.right() >= row.left() && place.left() <= row.right() {
                self.cell(ui, desk, entry, (column, place, picked));
            }
        }
        self.item(ui, desk, entry, &response);
    }

    fn cell(&self, ui: &mut Ui, desk: &mut Desk, entry: &Entry, (column, place, picked): (Column, Rect, bool)) {
        let words = |desk: &Desk| entry.cell(column, desk.app.store.project(), &desk.app.session.media.view);
        let found = |words: &str| app_commands::media::places_of(&self.seen.words, words);
        match column {
            Column::Label => _ = thumbs::label(ui.painter(), entry, place.center()),
            Column::Name => {
                let [wide, high] = tokens::MEDIA_MINI;
                let top = (place.center().y - high / 2.0).round();
                let mini = Rect::from_min_size(pos2(place.left(), top), vec2(wide, high));
                thumbs::picture(ui.painter(), desk, entry, mini, None);
                if entry.item.as_ref().is_none_or(|i| i.about.alpha) {
                    // What is see-through has an edge.
                    paint::frame(ui.painter(), mini, tokens::RADIUS_SMALL, tokens::BORDER_CONTROL);
                }
                let color = match (picked, entry.missing) {
                    (true, _) => tokens::accent(),
                    (_, true) => tokens::DANGER,
                    _ => tokens::TEXT,
                };
                let name = place.with_min_x(mini.right() + tokens::SPACE_2);
                self.name(ui, desk, entry, name, color);
            }
            Column::Kind => {
                let words = words(desk);
                let color = if found(&words).is_empty() { tokens::TEXT_MUTED } else { tokens::accent() };
                icons::icon_in(ui.painter(), thumbs::kind_icon(entry.kind), place, color);
                let response = ui.interact(place, ui.scope_id().with(("kind", entry.thing)), Sense::hover());
                app_ui_kit::buttons::tip(response, &words, None);
            }
            Column::Used => {
                // A number stands there; what he searched for is the name of a comp that uses it.
                let project = desk.app.store.project();
                let name = |c: &app_project::CompId| app_labels::thing(project, app_project::Thing::Comp(*c));
                let hit = entry.used_in.iter().any(|c| !found(&name(c)).is_empty());
                let color = if hit { tokens::accent() } else { tokens::TEXT_MUTED };
                paint::text_in(ui.painter(), place, Align2::RIGHT_CENTER, &words(desk), Type::Number, color);
            }
            Column::File => {
                let words = paint::end_of(ui.painter(), &words(desk), place.width(), Type::Label);
                self.found_words(ui, place, &words, (Type::Label, tokens::TEXT_MUTED));
            }
            _ => {
                let words = words(desk);
                let align = if column.is_number() { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                let look = (look(column), tokens::TEXT_MUTED);
                // Only words that can be searched for are marked: a length or a day can not.
                let marks = match column {
                    Column::Length | Column::Bytes | Column::Added | Column::Rate => Vec::new(),
                    _ => found(&words),
                };
                paint::text_found(ui.painter(), place, align, &words, look, &marks);
            }
        }
    }
}
