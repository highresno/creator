//! The media as small pictures that fill the width.

use super::{Media, thumbs};
use app_commands::media::{Entry, MediaView, short_time};
use app_time::Fps;
use app_ui_kit::tokens::Type;
use app_ui_kit::{Desk, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, paint, pos2, tokens, vec2};

/// How they stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tiles {
    pub columns: usize,
    width: f32,
    height: f32,
}

/// How wide a small picture can be. In Media one notch under the smallest is the list.
pub const TILES: [f32; 8] = [96.0, 120.0, 144.0, 168.0, 208.0, 256.0, 304.0, 360.0];

/// One notch larger or smaller. `None` = there is none.
pub fn next_tile(room: f32, tile: f32, larger: bool) -> Option<f32> {
    let columns = |tile| Tiles::new(room, tile, false).columns;
    let now = columns(tile);
    // Pictures fill the row, so sizes with as many beside each other look the same.
    let other = |t: &f32| if larger { columns(*t) < now } else { columns(*t) > now };
    if larger { TILES.into_iter().find(other) } else { TILES.into_iter().rev().find(other) }
}

const RATIO: f32 = 9.0 / 16.0;
const INFO: f32 = 11.0;

impl Tiles {
    pub fn new(room: f32, least: f32, info: bool) -> Self {
        let room = room - 2.0 * tokens::SPACE_3;
        let columns = ((room + tokens::SPACE_2) / (least + tokens::SPACE_2)).floor().max(1.0);
        let width = ((room - (columns - 1.0) * tokens::SPACE_2) / columns).max(1.0);
        let words = tokens::SPACE_1 + tokens::BADGE + if info { tokens::SPACE_1 + INFO } else { 0.0 };
        Self { columns: columns as usize, width, height: width * RATIO + words }
    }

    pub fn of(rect: Rect, view: &MediaView) -> Self {
        Self::new(rect.width(), view.tile, view.info_line)
    }

    pub fn place(&self, n: usize) -> Rect {
        let (row, column) = (n / self.columns, n % self.columns);
        let at = pos2(
            tokens::SPACE_3 + column as f32 * (self.width + tokens::SPACE_2),
            tokens::SPACE_3 + row as f32 * (self.height + tokens::SPACE_3),
        );
        Rect::from_min_size(at, vec2(self.width, self.height))
    }

    pub fn height(&self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns) as f32;
        tokens::SPACE_3 + rows * (self.height + tokens::SPACE_3)
    }
}

impl Media {
    pub(super) fn show_grid(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        let tiles = Tiles::of(rect, &desk.app.session.media.view);
        let corner = rect.min - self.moved;
        for n in 0..self.seen.found.len() {
            let place = tiles.place(n).translate(corner.to_vec2());
            if place.bottom() < rect.top() || place.top() > rect.bottom() {
                continue;
            }
            let Some(entry) = self.seen.found.get(n).cloned() else { break };
            self.tile(ui, desk, &entry, place);
        }
    }

    fn tile(&mut self, ui: &mut Ui, desk: &mut Desk, entry: &Entry, place: Rect) {
        let id = ui.scope_id().with(("tile", entry.thing));
        let response = ui.interact(place, id, Sense::click_and_drag());
        let picked = desk.app.session.media.picked.contains(&entry.thing);
        let picture = picture_in(place);
        let along = scrub(ui, thumbs::has_time(entry), picture);
        thumbs::picture(ui.painter(), desk, entry, picture, along);
        let time = along.map_or_else(
            || short_time(entry.seconds),
            |t| time_along(entry.seconds, entry.fps.unwrap_or(Fps::FPS_25), t),
        );
        thumbs::badges(ui.painter(), entry, picture, &time);
        if entry.missing {
            thumbs::missing_sign(ui.painter(), picture);
        }
        edge(ui, picture, picked, response.hovered());
        let row = name_under(picture);
        let middle: Pos2 = pos2(row.left() + tokens::LABEL_SWATCH / 2.0, row.center().y);
        let row = row.with_min_x(row.left() + thumbs::label(ui.painter(), entry, middle));
        self.name(ui, desk, entry, row, if picked { tokens::accent() } else { tokens::TEXT });
        if desk.app.session.media.view.info_line {
            let line = Rect::from_min_size(row.left_bottom() + vec2(0.0, tokens::SPACE_1), vec2(row.width(), INFO));
            self.found_words(ui, line, &entry.info(), (Type::NumberSmall, tokens::TEXT_MUTED));
        }
        self.item(ui, desk, entry, &response);
    }
}

/// The line around a small picture.
pub fn edge(ui: &Ui, picture: Rect, picked: bool, hovered: bool) {
    if picked {
        let line = Stroke::new(tokens::MARKED, tokens::accent());
        ui.painter().rect_stroke(picture.expand(1.0), tokens::RADIUS, line, StrokeKind::Outside);
    } else {
        let color = if hovered { tokens::BORDER_CONTROL } else { tokens::border() };
        paint::frame(ui.painter(), picture, tokens::RADIUS, color);
    }
}

/// The row its name stands in.
pub fn name_under(picture: Rect) -> Rect {
    let at = picture.left_bottom() + vec2(2.0, tokens::SPACE_1);
    Rect::from_min_size(at, vec2(picture.width() - 4.0, tokens::BADGE))
}

/// Where the picture is in its tile, on whole pixels.
pub fn picture_in(tile: Rect) -> Rect {
    tile.with_max_y(tile.top() + tile.width() * RATIO).round()
}

/// How far along something with time in it the pointer is: over its picture it goes through time.
pub fn scrub(ui: &Ui, has_time: bool, picture: Rect) -> thumbs::Along {
    let can = has_time && ui.rect_contains_pointer(picture);
    let pointer = ui.ctx().pointer_latest_pos().filter(|_| can && !ui.input(|i| i.pointer.any_down()))?;
    Some(((pointer.x - picture.left()) / picture.width()).clamp(0.0, 1.0))
}

/// Minutes, seconds and frames.
pub fn time_along(seconds: f64, fps: Fps, along: f32) -> String {
    let time = app_time::format_timecode(fps.frame_at(f64::from(along) * seconds), fps);
    // The hours are of no use on something this small.
    time.split_once(':').map_or(time.clone(), |(_, rest)| rest.strip_prefix('0').unwrap_or(rest).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fill_the_width() {
        let tiles = Tiles::new(1110.0, 168.0, false);
        assert_eq!(tiles.columns, 6);
        assert!((tiles.place(5).right() - (1110.0 - tokens::SPACE_3)).abs() < 0.01);
        assert_eq!(tiles.place(6).left(), tiles.place(0).left());
        assert_eq!(Tiles::new(50.0, 168.0, false).columns, 1);
    }
}
