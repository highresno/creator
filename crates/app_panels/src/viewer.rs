//! The picture of the comp, moved around freely on an endless board.

use crate::shell::ShownPicture;
use app_geom::Mat3;
use app_project::{Comp, LayerId, LayerKind};
use app_ui_kit::buttons::{Button, Look, text_tile};
use app_ui_kit::paint::{checker, frame, standing_line, text};
use app_ui_kit::pointer::{Moved, moved};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Color32, Desk, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, keys, picker, pos2, vec2,
};
use std::sync::Arc;

/// Room on each side of the comp when it is fitted, as a part of the panel.
const MARGIN: f32 = 0.06;
const SMALLEST: f32 = 0.01;
const LARGEST: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    /// Screen pixels for each pixel of the comp.
    zoom: f32,
    /// Where the corner of the comp is, from the corner of the panel.
    corner: Vec2,
}

pub struct Viewer {
    view: View,
    /// Keeps the whole comp in sight when the panel changes size, until he moves it himself.
    fits: bool,
    pixels_per_point: f32,
}

impl Default for Viewer {
    fn default() -> Self {
        Self { view: View { zoom: 1.0, corner: Vec2::ZERO }, fits: true, pixels_per_point: 1.0 }
    }
}

impl Viewer {
    pub fn fit(&mut self) {
        self.fits = true;
    }

    /// The largest halving that still gives a pixel for every pixel on the screen.
    pub fn divide(&self) -> u32 {
        let zoom = f64::from(self.view.zoom * self.pixels_per_point);
        let halvings = (1.0 / zoom.clamp(1e-3, 1.0)).log2().floor() as u32;
        1 << halvings.min(6)
    }

    pub fn head(&mut self, ui: &Ui, desk: &Desk, head: Rect) {
        let Some(comp) = desk.app.comp() else { return };
        let painter = ui.painter();
        let middle = pos2(head.left() + 39.0, head.center().y + 0.5);
        let name = app_labels::name(&comp.name, None);
        let after = text(painter, middle, Align2::LEFT_CENTER, name, Type::LabelBold, tokens::TEXT);
        let [w, h] = comp.size;
        let facts = format!("{w} \u{d7} {h} \u{b7} {} {}", rate(comp.fps), app_labels::text("viewer.fps"));
        let at = pos2(after.right() + tokens::SPACE_2, middle.y + 1.0);
        text(painter, at, Align2::LEFT_CENTER, facts, Type::NumberSmall, tokens::TEXT_MUTED);
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect, picture: Option<ShownPicture>) {
        self.pixels_per_point = ui.ctx().pixels_per_point();
        let response = ui.interact(body, ui.scope_id().with("board"), Sense::click_and_drag());
        ui.painter().rect_filled(body, tokens::SQUARE, tokens::BG);
        dots(ui, body);
        let Some(comp) = desk.app.comp().cloned() else { return };
        self.navigate(ui, desk, body, &comp);
        let sheet = self.sheet(body, &comp);
        checker(ui.painter(), sheet);
        if let Some(picture) = picture.filter(|p| p.comp == comp.id) {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(picture.texture, sheet, whole, tokens::AS_IT_IS);
        }
        frame(ui.painter(), sheet.expand(tokens::HAIRLINE), tokens::SQUARE, tokens::BORDER_CONTROL);
        self.outlines(ui, desk, body);
        if !picker::sample(ui, desk, sheet) {
            self.pick(ui, desk, body, &response);
        }
        self.tiles(ui, body, &comp);
    }

    fn sheet(&self, body: Rect, comp: &Comp) -> Rect {
        let [w, h] = comp.size.map(|n| n as f32 * self.view.zoom);
        let corner = body.min + self.view.corner;
        // On whole pixels, so the picture is sharp at 1:1.
        let corner = (corner.to_vec2() * self.pixels_per_point).round() / self.pixels_per_point;
        Rect::from_min_size(corner.to_pos2(), vec2(w, h))
    }

    fn navigate(&mut self, ui: &Ui, desk: &mut Desk, body: Rect, comp: &Comp) {
        match moved(ui, body) {
            Some(Moved::Zoom(times, at)) => {
                let zoom = (self.view.zoom * times).clamp(SMALLEST, LARGEST);
                let from = at - body.min - self.view.corner;
                self.view.corner += from * (1.0 - zoom / self.view.zoom);
                (self.view.zoom, self.fits) = (zoom, false);
            }
            Some(Moved::Pan(by)) => {
                self.view.corner += by;
                self.fits = false;
            }
            Some(Moved::Time(frames)) => step_time(desk, frames),
            None => {}
        }
        if self.fits {
            let [w, h] = comp.size.map(|n| (n as f32).max(1.0));
            let room = body.size() * (1.0 - 2.0 * MARGIN);
            let zoom = (room.x / w).min(room.y / h).max(SMALLEST);
            self.view = View { zoom, corner: (body.size() - vec2(w, h) * zoom) / 2.0 };
        }
    }

    fn to_screen(&self, body: Rect, [x, y]: app_geom::Point) -> Pos2 {
        body.min + self.view.corner + vec2(x as f32, y as f32) * self.view.zoom
    }

    fn to_comp(&self, body: Rect, at: Pos2) -> app_geom::Point {
        let p = (at - body.min - self.view.corner) / self.view.zoom;
        [f64::from(p.x), f64::from(p.y)]
    }

    /// A line around every picked layer.
    fn outlines(&self, ui: &Ui, desk: &Desk, body: Rect) {
        let (Some(now), Some(comp)) = (desk.app.now(), desk.app.comp()) else { return };
        let eval = desk.app.eval();
        for layer in desk.app.selected().into_iter().filter(|l| l.span.contains(desk.app.session.frame)) {
            let size = desk.app.store.project().layer_size(comp, layer);
            let corners = eval.layer_matrix(layer.id, now).corners(size).map(|p| self.to_screen(body, p));
            for (wide, color) in [(3.5, tokens::HALO), (1.5, tokens::ACCENT)] {
                ui.painter().add(Shape::closed_line(corners.to_vec(), Stroke::new(wide, color)));
            }
        }
    }

    /// A click picks the topmost layer under the pointer, on nothing it lets go of all.
    fn pick(&self, ui: &Ui, desk: &mut Desk, body: Rect, response: &Response) {
        let Some(at) = response.interact_pointer_pos().filter(|_| response.clicked()) else { return };
        let hit = self.layer_at(desk, self.to_comp(body, at));
        desk.app.pick_one(hit, keys::adds_to_pick(ui.ctx()));
    }

    fn layer_at(&self, desk: &Desk, at: app_geom::Point) -> Option<LayerId> {
        let (now, comp) = (desk.app.now()?, desk.app.comp()?);
        let (eval, project) = (desk.app.eval(), desk.app.store.project());
        let inside = |matrix: Mat3, [w, h]: [f64; 2]| {
            matrix.inverse().is_some_and(|m| {
                let [x, y] = m.point(at);
                (0.0..w).contains(&x) && (0.0..h).contains(&y)
            })
        };
        let order = comp.draw_order();
        let seen = order.iter().rev().filter(|l| l.span.contains(desk.app.session.frame) && !comp.is_muted(l));
        let mut touchable = seen.filter(|l| l.kind != LayerKind::Adjustment && !comp.is_locked(l));
        touchable.find(|l| inside(eval.layer_matrix(l.id, now), project.layer_size(comp, l))).map(|l| l.id)
    }

    fn tiles(&mut self, ui: &Ui, body: Rect, comp: &Arc<Comp>) {
        let id = ui.scope_id();
        let first =
            Rect::from_min_size(pos2(body.left() + 16.0, body.bottom() - 48.0), vec2(tokens::TILE, tokens::TILE));
        let fit = Button::new("fit").look(Look::Tile).icon_size(tokens::ICON_LARGE);
        if fit.show(ui, id.with("fit"), first).clicked() {
            self.fits = true;
        }
        let one = Rect::from_min_size(pos2(first.right() + 4.0, first.top()), vec2(40.0, tokens::TILE));
        if text_tile(ui, id.with("one"), one, app_labels::text("viewer.actual_size")).clicked() {
            self.fits = false;
            let zoom = 1.0 / self.pixels_per_point;
            let size = vec2(comp.size[0] as f32, comp.size[1] as f32) * zoom;
            self.view = View { zoom, corner: (body.size() - size) / 2.0 };
        }
        let line = one.right() + tokens::SPACE_2;
        standing_line(ui.painter(), line, one.top() + 8.0, one.bottom() - 8.0, tokens::BORDER);
        let percent = format!("{:.0}%", self.view.zoom * self.pixels_per_point * 100.0);
        let words = if self.fits { app_labels::text("viewer.fit").to_owned() } else { percent };
        let at = pos2(line + 40.0, one.center().y);
        text(ui.painter(), at, Align2::CENTER_CENTER, words, Type::NumberThin, tokens::TEXT);
    }
}

pub(crate) fn step_time(desk: &mut Desk, frames: f32) {
    desk.app.session.playing = false;
    let by = app_time::Frame(frames.round() as i64);
    let to = desk.app.session.frame + by;
    desk.app.go_to(to);
}

/// 25, 23.976: no more figures than it needs.
fn rate(fps: app_time::Fps) -> String {
    let text = format!("{:.3}", fps.per_second());
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn dots(ui: &Ui, body: Rect) {
    let step = tokens::DOT_STEP;
    let (across, down) = ((body.width() / step) as i32 + 1, (body.height() / step) as i32 + 1);
    let dot = |x: i32, y: i32| {
        let center = body.min + vec2((x as f32 + 0.5) * step, (y as f32 + 0.5) * step);
        Rect::from_center_size(center.round(), vec2(2.0, 2.0))
    };
    let all = (0..down).flat_map(|y| (0..across).map(move |x| (x, y)));
    let color: Color32 = tokens::DOT;
    ui.painter().extend(all.map(|(x, y)| Shape::rect_filled(dot(x, y), tokens::SQUARE, color)));
}
