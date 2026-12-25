//! A board larger than its panel, that he moves and zooms: what is on it is drawn in its own measure, fields and all.

use crate::tokens;
use egui::emath::TSTransform;
use egui::{Area, Id, LayerId, Painter, Pos2, Rect, Sense, Ui, Vec2, vec2};

/// Which part of the board is seen, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Where the board's 0, 0 is, from the corner of the panel.
    pub from: Vec2,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { from: Vec2::ZERO, zoom: 1.0 }
    }
}

impl View {
    fn on_screen(&self, room: Rect) -> TSTransform {
        // On whole pixels, so lines and letters stay sharp.
        TSTransform::new((room.min + self.from).round().to_vec2(), self.zoom)
    }

    /// From a place on the board to one on the screen.
    pub fn to_screen(&self, room: Rect, at: Pos2) -> Pos2 {
        self.on_screen(room) * at
    }

    pub fn to_board(&self, room: Rect, at: Pos2) -> Pos2 {
        self.on_screen(room).inverse() * at
    }

    /// The part of the board that is seen.
    pub fn seen(&self, room: Rect) -> Rect {
        self.on_screen(room).inverse() * room
    }

    /// So many times larger, around this point on the screen.
    #[must_use]
    pub fn zoomed(&self, room: Rect, by: f32, around: Pos2, [least, most]: [f32; 2]) -> Self {
        let zoom = (self.zoom * by).clamp(least, most);
        let hand = around - room.min;
        Self { from: hand - (hand - self.from) * (zoom / self.zoom), zoom }
    }

    /// All of `what`, in the middle, with room around it.
    pub fn around(room: Rect, what: Rect, margin: f32, [least, most]: [f32; 2]) -> Self {
        let free = (room.size() - Vec2::splat(2.0 * margin)).max(Vec2::splat(1.0));
        let fits = (free.x / what.width().max(1.0)).min(free.y / what.height().max(1.0));
        let zoom = fits.clamp(least, most);
        Self { from: room.size() / 2.0 - what.center().to_vec2() * zoom, zoom }
    }
}

/// Everything in `draw` is on the board: places in it are the board's own. What opens over the window from there asks
/// [`on_screen`] where it is.
pub fn show<T>(ui: &Ui, name: &str, room: Rect, view: &View, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let ctx = ui.ctx();
    let id = Id::unique(("board", name));
    let layer = LayerId::new(ui.layer_id().order, id);
    ctx.set_sublayer(ui.layer_id(), layer);
    ctx.set_transform_layer(layer, view.on_screen(room));
    let seen = view.seen(room);
    let area = Area::new(id).order(layer.order).fixed_pos(seen.min).constrain(false).fade_in(false);
    let shown = area.default_size(seen.size()).show(ctx, |ui| {
        ui.set_clip_rect(seen);
        ui.allocate_rect(seen, Sense::hover());
        draw(ui)
    });
    shown.inner
}

/// How far apart the dots of a board are on the screen: they stand on its `grid`, and seen from far there are fewer.
/// Every other one goes at a time, so those that stay do not move.
pub fn dots_apart(grid: f32, zoom: f32) -> f32 {
    let times = match zoom {
        z if z < 0.5 => 4.0,
        z if z < 0.85 => 2.0,
        _ => 1.0,
    };
    let mut step = grid * zoom * times;
    while step < tokens::DOTS_APART {
        step *= 2.0;
    }
    step
}

/// The dots behind a board. `first` = where one of them is; they are this far from each other.
pub fn dots(painter: &Painter, room: Rect, first: Pos2, step: f32) {
    let from = (room.min - first) / step;
    let count = room.size() / step;
    let all = (0..=count.y as i32 + 1).flat_map(|y| (0..=count.x as i32 + 1).map(move |x| vec2(x as f32, y as f32)));
    // Rounded from the first one, so they all move as one when it does.
    let dot = |place: Vec2| Rect::from_center_size(first + ((from.floor() + place) * step).round(), vec2(2.0, 2.0));
    // There may be thousands, so they are one shape.
    let mut dots = egui::Mesh::default();
    all.for_each(|p| dots.add_colored_rect(dot(p), tokens::dot()));
    painter.add(dots);
}

/// Where something in this part of the window is on the screen, also when it is on a board.
pub fn on_screen(ui: &Ui, rect: Rect) -> Rect {
    ui.ctx().layer_transform_to_global(ui.layer_id()).map_or(rect, |t| t * rect)
}

/// How much larger than usual things are drawn there.
pub(crate) fn zoom_of(painter: &Painter) -> f32 {
    painter.ctx().layer_transform_to_global(painter.layer_id()).map_or(1.0, |t| t.scaling)
}
