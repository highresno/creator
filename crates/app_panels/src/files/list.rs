//! The files as rows.

use super::{FilesWindow, face, shown};
use app_browse::{Item, SortBy};
use app_commands::browse::Face;
use app_commands::media::{bytes, places_of, split, when};
use app_labels::{of, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, icons, paint, pos2, vec2};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const CHANGED: f32 = 112.0;
const KIND: f32 = 64.0;
const BYTES: f32 = 72.0;
/// Where it lies, when more than one folder is shown.
const FOLDER: f32 = 160.0;

/// Where each column stands in a row, from the left.
struct Columns {
    name: Rect,
    folder: Option<Rect>,
    changed: Rect,
    kind: Rect,
    bytes: Rect,
}

impl Columns {
    fn new(row: Rect, is_deep: bool) -> Self {
        let inside = row.shrink2(vec2(tokens::SPACE_4, 0.0));
        let mut right = inside.right();
        let mut next = |wide: f32| {
            let place = inside.with_min_x(right - wide).with_max_x(right);
            right = place.left() - tokens::SPACE_4;
            place
        };
        let (bytes, kind, changed) = (next(BYTES), next(KIND), next(CHANGED));
        let folder = is_deep.then(|| next(FOLDER));
        Self { name: inside.with_max_x(right), folder, changed, kind, bytes }
    }
}

fn is_deep(desk: &Desk) -> bool {
    desk.app.browse.open.as_ref().is_some_and(|o| o.is_deep())
}

impl FilesWindow {
    pub(super) fn heads(&mut self, ui: &Ui, desk: &mut Desk, row: Rect) {
        let columns = Columns::new(row, is_deep(desk));
        if let Some(place) = columns.folder {
            paint::text_in(
                ui.painter(),
                place,
                Align2::LEFT_CENTER,
                text("browse.folder"),
                Type::Label,
                tokens::TEXT_MUTED,
            );
        }
        let all = [
            (SortBy::Name, columns.name),
            (SortBy::Changed, columns.changed),
            (SortBy::Kind, columns.kind),
            (SortBy::Size, columns.bytes),
        ];
        for (by, place) in all {
            let browse = &mut desk.app.browse;
            let response = ui.interact(place, ui.scope_id().with(("sort", by.code())), Sense::click());
            let is_now = browse.kept.sort_by() == by;
            let color = if is_now || response.hovered() { tokens::TEXT } else { tokens::TEXT_MUTED };
            let to_the_right = by == SortBy::Size;
            let sign = tokens::ICON_CLOSE + 2.0;
            let (align, room) = if to_the_right {
                (Align2::RIGHT_CENTER, place.with_max_x(place.right() - if is_now { sign } else { 0.0 }))
            } else {
                (Align2::LEFT_CENTER, place.with_max_x(place.right() - sign))
            };
            let words = paint::text_in(ui.painter(), room, align, of("browse_sort", by.code()), Type::Label, color);
            if is_now {
                let at = pos2(words.right() + 2.0 + tokens::ICON_CLOSE / 2.0, place.center().y);
                let icon = if browse.kept.down { "chevron_down" } else { "sort_up" };
                icons::icon(ui.painter(), icon, at, tokens::ICON_CLOSE, color);
            }
            if response.clicked() {
                browse.sort_by(by);
                self.moved = 0.0;
            }
        }
        paint::bottom_line(ui.painter(), row, tokens::border());
    }

    pub(super) fn row(&mut self, ui: &mut Ui, desk: &mut Desk, item: &Arc<Item>, row: Rect) {
        let response = ui.interact(row, ui.scope_id().with(("row", &item.path)), Sense::click_and_drag());
        let Some(open) = &desk.app.browse.open else { return };
        let (is_picked, is_welcome) = (open.picked.contains(&item.path), open.what.takes(item));
        let words = split(open.typed());
        let tint = if item.is_folder { 0.0 } else { tokens::ROW_TINT };
        let ground = tokens::mix(tokens::kind(face::kind_code(item)), tint, tokens::floating());
        let ground = match (is_picked, response.hovered()) {
            (true, _) => tokens::mix(tokens::accent(), tokens::TINT, tokens::floating()),
            (_, true) => tokens::mix(tokens::surface_raised(), 0.7, ground),
            _ => ground,
        };
        ui.painter().rect_filled(row, tokens::SQUARE, ground);
        paint::bottom_line(ui.painter(), row, tokens::border());
        let columns = Columns::new(row.with_max_y(row.bottom() - tokens::HAIRLINE), is_deep(desk));
        let shade = |color| if is_welcome { color } else { tokens::faded(color, tokens::DISABLED) };
        let quiet = shade(tokens::TEXT_MUTED);
        let mini = {
            let [wide, high] = tokens::MEDIA_MINI;
            let top = (row.center().y - high / 2.0).round();
            Rect::from_min_size(pos2(columns.name.left(), top), vec2(wide, high))
        };
        match desk.app.browse.faces.of(item) {
            known @ Face::Known(_) if is_welcome => face::draw(ui.painter(), desk, item, &known, mini, None, false),
            _ => icons::icon_in(ui.painter(), face::icon_of(item), mini, quiet),
        }
        let name = columns.name.with_min_x(mini.right() + tokens::SPACE_2);
        if !self.name_field(ui, desk, item, name) {
            let color = if is_picked { tokens::accent() } else { shade(tokens::TEXT) };
            let marks = places_of(&words, &item.name);
            paint::text_found(ui.painter(), name, Align2::LEFT_CENTER, &item.name, (Type::Label, color), &marks);
        }
        let say = |place: Rect, align, words: &str, look| {
            paint::text_in(ui.painter(), place, align, words, look, quiet);
        };
        if let Some(place) = columns.folder {
            say(place, Align2::LEFT_CENTER, &item.path.parent().map(shown::name_of).unwrap_or_default(), Type::Label);
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
        say(columns.changed, Align2::LEFT_CENTER, &when(item.changed, now), Type::Label);
        let kind = if item.is_folder { text("browse.folder").to_owned() } else { item.ending().to_uppercase() };
        say(columns.kind, Align2::LEFT_CENTER, &kind, Type::Label);
        say(columns.bytes, Align2::RIGHT_CENTER, &bytes(item.bytes), Type::Number);
        self.act(ui, desk, item, &response, row);
    }
}
