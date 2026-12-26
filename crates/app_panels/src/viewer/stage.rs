//! Where the comp is on the screen, and looking at it from nearer or further away.

use app_commands::places::Bounds;
use app_geom::{Mat3, Point};
use app_ui_kit::{Context, Mesh, Pos2, Rect, TextureId, Vec2, Vertex, pos2, tokens, vec2};

/// Room on each side of the comp when it is fitted, as a part of the panel.
const MARGIN: f32 = 0.06;
/// Pixels on the screen for each pixel of the comp.
const SMALLEST: f32 = 0.01;
const LARGEST: f32 = 128.0;
/// How long a notch of the wheel takes, and framing something, in seconds.
const NOTCH_TIME: f64 = 0.14;
const FRAME_TIME: f64 = 0.26;

/// Where the comp is on the screen now. Everything drawn over the picture, and every hit, goes through this.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// The panel, under the rulers too.
    pub body: Rect,
    /// What is left of it beside the rulers.
    pub open: Rect,
    /// The top left corner of the comp, on a whole pixel.
    pub corner: Pos2,
    /// Points on the screen for each pixel of the comp.
    pub zoom: f64,
    pub pixels_per_point: f32,
    /// A surface in it is held still, so the comp lies askew: from there to where it is seen, and back.
    pub held: Option<[Mat3; 2]>,
}

/// So many pieces each way the comp is drawn in when it lies askew.
const PIECES: u16 = 32;

impl Stage {
    pub fn to_screen(self, at: Point) -> Pos2 {
        let [x, y] = self.held.map_or(at, |[there, _]| there.point(at));
        self.corner + vec2((x * self.zoom) as f32, (y * self.zoom) as f32)
    }

    pub fn to_comp(self, at: Pos2) -> Point {
        let by = at - self.corner;
        let at = [f64::from(by.x) / self.zoom, f64::from(by.y) / self.zoom];
        self.held.map_or(at, |[_, back]| back.point(at))
    }

    /// Which way something at this point of the comp goes on the screen, as long as it was: askew when the comp is.
    pub fn askew_way(self, at: Point, way: Vec2) -> Vec2 {
        const STEP: f64 = 0.01;
        let Some([there, _]) = self.held else { return way };
        let from = there.point(at);
        let goes = |x: f64, y: f64| {
            let [tx, ty] = there.point([at[0] + x * STEP, at[1] + y * STEP]);
            [(tx - from[0]) / STEP, (ty - from[1]) / STEP]
        };
        let ([a, b], [c, d]) = (goes(1.0, 0.0), goes(0.0, 1.0));
        let size = (a * d - b * c).abs().sqrt();
        let [x, y] = goes(f64::from(way.x), f64::from(way.y)).map(|n| (n / size) as f32);
        if x.is_finite() && y.is_finite() { vec2(x, y) } else { way }
    }

    #[must_use]
    pub fn holding(self, held: Option<Mat3>) -> Self {
        Self { held: held.and_then(|there| Some([there, there.inverse()?])), ..self }
    }

    /// Where the comp would lie if it were straight and had the same under this point. `None` = it is straight.
    pub fn as_if_straight(self, at: Pos2, sheet: Rect) -> Option<Rect> {
        self.held?;
        let there = Self { held: None, ..self }.to_screen(self.to_comp(at));
        there.is_finite().then(|| sheet.translate(at - there))
    }

    /// The picture of the comp, askew as it lies.
    pub fn askew(self, picture: TextureId, [w, h]: [u32; 2]) -> Mesh {
        let mut mesh = Mesh::with_texture(picture);
        let row = u32::from(PIECES) + 1;
        let part = |n: u16| f64::from(n) / f64::from(PIECES);
        for (x, y) in (0..=PIECES).flat_map(|y| (0..=PIECES).map(move |x| (part(x), part(y)))) {
            let pos = self.to_screen([x * f64::from(w), y * f64::from(h)]);
            mesh.vertices.push(Vertex { pos, uv: pos2(x as f32, y as f32), color: tokens::AS_IT_IS });
        }
        // What is behind who looks has no place.
        let is_there = |n: u32| mesh.vertices.get(n as usize).is_some_and(|v| v.pos.is_finite());
        let squares = (0..row - 1).flat_map(|y| (0..row - 1).map(move |x| y * row + x));
        let squares = squares.filter(|a| [*a, a + 1, a + row, a + row + 1].into_iter().all(is_there));
        mesh.indices = squares.flat_map(|a| [a, a + 1, a + row, a + 1, a + row, a + row + 1]).collect();
        mesh
    }

    /// In the middle of a pixel, so a thin line is one pixel wide and sharp.
    pub fn sharp(&self, at: Pos2) -> Pos2 {
        let half = 0.5 / self.pixels_per_point;
        (at * self.pixels_per_point).round() / self.pixels_per_point + vec2(half, half)
    }

    /// One pixel of his screen, in points.
    pub fn pixel(&self) -> f32 {
        1.0 / self.pixels_per_point
    }

    pub fn sheet(&self, [w, h]: [u32; 2]) -> Rect {
        Rect::from_min_size(self.corner, vec2((f64::from(w) * self.zoom) as f32, (f64::from(h) * self.zoom) as f32))
    }
}

/// A look at the comp.
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    zoom: f32,
    /// The point of the comp in the middle of the panel.
    center: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Glide {
    from: View,
    to: View,
    since: f64,
    lasts: f64,
    /// The point on the screen, from the middle of the panel, that keeps showing the same.
    still: Option<Vec2>,
}

/// Moves the view, gently.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    view: View,
    glide: Option<Glide>,
    /// Keeps the whole comp in sight when the panel changes size, until he moves it himself.
    pub fits: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Self { view: View { zoom: 1.0, center: Vec2::ZERO }, glide: None, fits: true }
    }
}

impl View {
    /// The same, so many times larger, with what is at `still` kept where it is.
    fn zoomed(self, zoom: f32, still: Vec2) -> Self {
        let zoom = zoom.clamp(SMALLEST, LARGEST);
        Self { zoom, center: self.center + still / self.zoom - still / zoom }
    }
}

impl Glide {
    fn at(&self, now: f64) -> View {
        let part = ((now - self.since) / self.lasts).clamp(0.0, 1.0) as f32;
        let part = 1.0 - (1.0 - part).powi(3);
        let zoom = (self.from.zoom.ln() + (self.to.zoom.ln() - self.from.zoom.ln()) * part).exp();
        match self.still {
            Some(still) => self.from.zoomed(zoom, still),
            None => View { zoom, center: self.from.center + (self.to.center - self.from.center) * part },
        }
    }
}

impl Camera {
    /// Where the comp is now. `open` = the panel without its rulers.
    pub fn stage(&mut self, ctx: &Context, body: Rect, open: Rect, size: [u32; 2]) -> Stage {
        let now = ctx.input(|i| i.time);
        let pixels = ctx.pixels_per_point();
        if self.fits {
            let [w, h] = size.map(f64::from);
            let to = framed(body, open, [0.0, 0.0, w, h], pixels);
            match &mut self.glide {
                Some(glide) => glide.to = to,
                None => self.view = to,
            }
        }
        if let Some(glide) = self.glide {
            self.view = glide.at(now);
            if now >= glide.since + glide.lasts {
                self.glide = None;
            }
            ctx.request_repaint();
        }
        let zoom = self.view.zoom / pixels;
        let corner = body.center() - self.view.center * zoom;
        let corner = (corner * pixels).round() / pixels;
        Stage { body, open, corner, zoom: f64::from(zoom), pixels_per_point: pixels, held: None }
    }

    /// Pixels on the screen for each pixel of the comp, where it is going.
    pub fn zoom(&self) -> f32 {
        self.glide.map_or(self.view.zoom, |g| g.to.zoom)
    }

    /// The wheel: from where it is going already, so quick notches add up.
    pub fn zoom_by(&mut self, ctx: &Context, stage: &Stage, times: f32, at: Pos2) {
        let still = (at - stage.body.center()) * stage.pixels_per_point;
        let goal = self.glide.filter(|g| g.still.is_some()).map_or(self.view.zoom, |g| g.to.zoom);
        self.go(ctx, self.view.zoomed(goal * times, still), NOTCH_TIME, Some(still));
    }

    /// At once, for a drag.
    pub fn zoom_now(&mut self, stage: &Stage, times: f32, at: Pos2) {
        let still = (at - stage.body.center()) * stage.pixels_per_point;
        (self.view, self.glide, self.fits) = (self.view.zoomed(self.view.zoom * times, still), None, false);
    }

    pub fn zoom_to(&mut self, ctx: &Context, stage: &Stage, zoom: f32, at: Pos2) {
        let still = (at - stage.body.center()) * stage.pixels_per_point;
        self.go(ctx, self.view.zoomed(zoom, still), FRAME_TIME, Some(still));
    }

    pub fn pan(&mut self, stage: &Stage, by: Vec2) {
        self.view.center -= by * stage.pixels_per_point / self.view.zoom;
        (self.glide, self.fits) = (None, false);
    }

    /// The middle of the comp in the middle of the panel, as near as he is.
    pub fn center(&mut self, [w, h]: [u32; 2]) {
        self.view = View { zoom: self.zoom(), center: vec2(w as f32, h as f32) / 2.0 };
        (self.glide, self.fits) = (None, false);
    }

    /// All of this in sight.
    pub fn frame(&mut self, ctx: &Context, stage: &Stage, bounds: Bounds) {
        self.go(ctx, framed(stage.body, stage.open, bounds, stage.pixels_per_point), FRAME_TIME, None);
    }

    /// The middle of what is seen, and how much of it there is when the whole comp, fitted, is 1.
    pub fn seen(stage: &Stage, size: [u32; 2]) -> (Point, f64) {
        let [w, h] = size.map(f64::from);
        let whole = framed(stage.body, stage.open, [0.0, 0.0, w, h], stage.pixels_per_point);
        let share = f64::from(whole.zoom / stage.pixels_per_point) / stage.zoom;
        let [x, y] = stage.to_comp(stage.body.center());
        let aside = [w / 2.0 - f64::from(whole.center.x), h / 2.0 - f64::from(whole.center.y)];
        ([x + aside[0] * share, y + aside[1] * share], share)
    }

    /// The whole comp, and it stays so.
    pub fn fit(&mut self, ctx: &Context) {
        self.go(ctx, self.view, FRAME_TIME, None);
        self.fits = true;
    }

    fn go(&mut self, ctx: &Context, to: View, lasts: f64, still: Option<Vec2>) {
        let since = ctx.input(|i| i.time);
        self.glide = Some(Glide { from: self.view, to, since, lasts, still });
        self.fits = false;
        ctx.request_repaint();
    }
}

fn framed(body: Rect, open: Rect, [x0, y0, x1, y1]: Bounds, pixels_per_point: f32) -> View {
    let (w, h) = ((x1 - x0).max(1.0) as f32, (y1 - y0).max(1.0) as f32);
    let room = open.size() * pixels_per_point * (1.0 - 2.0 * MARGIN);
    let zoom = (room.x / w).min(room.y / h).clamp(SMALLEST, LARGEST);
    let middle = pos2(f64::midpoint(x0, x1) as f32, f64::midpoint(y0, y1) as f32);
    let aside = (open.center() - body.center()) * pixels_per_point / zoom;
    View { zoom, center: middle.to_vec2() - aside }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Rect = Rect { min: Pos2 { x: 10.0, y: 20.0 }, max: Pos2 { x: 1010.0, y: 620.0 } };
    const SIZE: [u32; 2] = [1920, 1080];

    fn at_time(ctx: &Context, time: f64) {
        ctx.input_mut(|i| i.time = time);
    }

    #[test]
    fn the_whole_comp_is_seen_beside_the_rulers() {
        let (ctx, mut camera) = (Context::default(), Camera::default());
        let open = Rect::from_min_max(BODY.min + vec2(20.0, 20.0), BODY.max);
        let sheet = camera.stage(&ctx, BODY, open, SIZE).sheet(SIZE);
        assert!(open.contains_rect(sheet));
        assert!((sheet.center() - open.center()).length() < 1.5);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there_while_it_zooms() {
        let (ctx, mut camera) = (Context::default(), Camera::default());
        let stage = camera.stage(&ctx, BODY, BODY, SIZE);
        let at = pos2(300.0, 200.0);
        let before = stage.to_comp(at);
        camera.zoom_by(&ctx, &stage, 1.1, at);
        camera.zoom_by(&ctx, &stage, 1.1, at);
        for time in [0.05, 0.1, 1.0] {
            at_time(&ctx, time);
            let now = camera.stage(&ctx, BODY, BODY, SIZE).to_comp(at);
            assert!((now[0] - before[0]).abs() < 2.0 && (now[1] - before[1]).abs() < 2.0, "{now:?} {before:?}");
        }
        let after = camera.stage(&ctx, BODY, BODY, SIZE);
        assert!((after.zoom / stage.zoom - 1.21).abs() < 1e-3, "two quick notches add up");
    }

    #[test]
    fn the_whole_comp_fitted_is_all_of_it_and_nearer_is_less() {
        let (ctx, mut camera) = (Context::default(), Camera::default());
        let open = Rect::from_min_max(BODY.min + vec2(20.0, 20.0), BODY.max);
        let stage = camera.stage(&ctx, BODY, open, SIZE);
        let ([x, y], share) = Camera::seen(&stage, SIZE);
        assert!((x - 960.0).abs() < 2.0 && (y - 540.0).abs() < 2.0 && (share - 1.0).abs() < 1e-3);
        camera.zoom_now(&stage, 2.0, open.center());
        let (_, share) = Camera::seen(&camera.stage(&ctx, BODY, open, SIZE), SIZE);
        assert!((share - 0.5).abs() < 1e-3);
    }

    #[test]
    fn there_and_back_between_comp_and_screen() {
        let (ctx, mut camera) = (Context::default(), Camera::default());
        let stage = camera.stage(&ctx, BODY, BODY, SIZE);
        let there = stage.to_comp(stage.to_screen([123.0, 456.0]));
        assert!((there[0] - 123.0).abs() < 1e-2 && (there[1] - 456.0).abs() < 1e-2);
    }
}
