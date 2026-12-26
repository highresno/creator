//! The place he works on from close by, three times: in the last frame he vouched for, now, and in the next one. It lies
//! where he puts it in the window, and always there.

use app_commands::{App, CloseLook, CloseShot};
use app_time::format_timecode;
use app_ui_kit::cursors::{self, Along};
use app_ui_kit::grip::{Grip, grip};
use app_ui_kit::menu::{self, Row};
use app_ui_kit::paint::{diamond, frame, hairline, text, width};
use app_ui_kit::pointer::{Moved, moved};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Area, CloseWish, Context, CursorIcon, Desk, Id, Order, Painter, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureId, Ui, Vec2, keys, pos2, vec2,
};

const NAMES: [&str; 3] = ["reference.last", "reference.now", "reference.next"];
/// Under each picture: what it is of.
const CAPTION: f32 = 24.0;
/// The part of a corner that makes it larger.
const HANDLE: f32 = 12.0;
/// Between it and what it lies by, before he has moved it.
const BESIDE: f32 = 12.0;
/// More of the film than is seen is asked for, in whole steps, so that a small move needs no new picture.
const MORE: f64 = 48.0;
const STEP: f64 = 64.0;
/// From so many pixels of the screen for one of the film each has its edges.
const EDGES_FROM: f64 = 5.0;
/// How dark it is on each side of the cross.
const CROSS_SEEN: f32 = 0.35;
/// One notch of the wheel over it.
const NOTCH: f64 = 1.15;

#[derive(Default)]
pub struct Reference {
    hold: Option<Hold>,
    /// The last picture of each, until the next one has come.
    last: [Option<Shown>; 3],
    seen: bool,
}

#[derive(Debug, Clone, Copy)]
enum Hold {
    /// Where it was taken, from its corner at the top left.
    Moving(Vec2),
    /// Which corner stays, as parts of it, where that is, and how wide the squares were.
    Scaling { still: Vec2, at: Pos2 },
}

#[derive(Clone)]
struct Shown {
    picture: TextureHandle,
    /// Of the film: left, top, right and bottom.
    area: [i32; 4],
    shot: CloseShot,
}

/// Where the three of them are, or only the one in the middle.
#[derive(Debug, Clone, Copy)]
struct Places {
    /// All of it.
    whole: Rect,
    wide: f32,
    three: bool,
    upright: bool,
}

impl Places {
    fn size(wide: f32, three: bool, upright: bool) -> Vec2 {
        let high = wide + CAPTION;
        match (three, upright) {
            (false, _) => vec2(wide, high),
            (true, true) => vec2(wide, 3.0 * high),
            (true, false) => vec2(3.0 * wide, high),
        }
    }

    /// From all of it to the one in the middle.
    fn way_to_now(&self) -> Vec2 {
        match (self.three, self.upright) {
            (false, _) => Vec2::ZERO,
            (true, true) => vec2(0.0, self.wide + CAPTION),
            (true, false) => vec2(self.wide, 0.0),
        }
    }

    fn of(app: &App, window: Rect, start: Pos2, three: bool) -> Self {
        let set = app.session.view.trace.reference;
        let one = Self::size(0.0, three, set.upright);
        let many = Self::size(1.0, three, set.upright) - Self::size(0.0, three, set.upright);
        let most = ((window.width() - one.x) / many.x).min((window.height() - one.y) / many.y);
        let wide = set.wide.min(most).max(1.0).round();
        let mut new = Self { whole: Rect::NOTHING, wide, three, upright: set.upright };
        // The one in the middle stays where it is, also when it is alone.
        let all_three = Self { three: true, ..new };
        let corner = match set.place {
            Some([x, y]) => window.min + vec2(x, y) * window.size() - new.way_to_now(),
            None => start + all_three.way_to_now() - new.way_to_now(),
        };
        let size = Self::size(wide, three, set.upright);
        let most = window.max - size;
        let corner = pos2(corner.x.min(most.x).max(window.left()), corner.y.min(most.y).max(window.top())).round();
        new.whole = Rect::from_min_size(corner, size);
        new
    }

    fn square(&self, n: usize) -> Rect {
        let n = if self.three { n as f32 } else { 0.0 };
        let by = if self.upright { vec2(0.0, self.wide + CAPTION) } else { vec2(self.wide, 0.0) };
        Rect::from_min_size(self.whole.min + n * by, Vec2::splat(self.wide))
    }

    /// Remembered as parts of the window, so that it is still in it when that is another size.
    fn keep(&self, app: &mut App, window: Rect, corner: Pos2) {
        let from = (corner + self.way_to_now() - window.min) / window.size();
        app.session.view.trace.reference.place = Some([from.x, from.y].map(|n| n.clamp(0.0, 1.0)));
    }
}

/// Which corner the pointer is at, as parts of the whole.
fn corner_at(whole: Rect, at: Pos2) -> Option<Vec2> {
    let corners = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)];
    corners.into_iter().find(|part| {
        let by = at - (whole.min + *part * whole.size());
        by.x.abs() <= HANDLE && by.y.abs() <= HANDLE
    })
}

impl Reference {
    pub fn is_seen(&self) -> bool {
        self.seen
    }

    /// One degree with a notch of the wheel.
    pub fn turn(desk: &mut Desk, is_up: bool) {
        let ([least, most], set) = (app_commands::Reference::TURN, &mut desk.app.session.view.trace.reference);
        set.turn = (set.turn + if is_up { 1.0 } else { -1.0 }).clamp(least, most);
    }

    /// `start` = where it lies until he has moved it. `is_busy` = he holds something in the viewer now.
    pub fn show(&mut self, ui: &Ui, desk: &mut Desk, start: Pos2, is_busy: bool) {
        // While he draws a line it would lie in the way, but for as long as he holds a point.
        let is_drawing = desk.app.growing().is_some() && !is_busy;
        let look = desk.app.close_look().filter(|_| !is_drawing);
        self.seen = look.is_some();
        let Some(look) = look else {
            *self = Self::default();
            return;
        };
        let (ctx, window) = (ui.ctx().clone(), ui.ctx().content_rect());
        let start = start + Vec2::splat(BESIDE);
        let three = look.shots[0].is_some() || look.shots[2].is_some();
        let id = Id::unique("trace_reference");
        let first = Places::of(&desk.app, window, start, three);
        // Where it was last, so that the area is under the pointer that pulls it.
        let area = Area::new(id).order(Order::Middle).fixed_pos(first.whole.min).constrain(false).fade_in(false);
        area.show(&ctx, |ui| {
            ui.set_clip_rect(window);
            ui.allocate_rect(first.whole, Sense::hover());
            self.hands(ui, desk, window, first, id);
            let now = Places::of(&desk.app, window, start, three);
            for (n, shot) in look.shots.iter().enumerate().filter(|(n, _)| three || *n == 1) {
                self.one(ui, desk, &look, (n, *shot), now.square(n));
            }
            frame(ui.painter(), now.whole, tokens::SQUARE, tokens::BORDER_CONTROL);
        });
    }

    /// Dragged, made larger by a corner, and zoomed with the wheel.
    fn hands(&mut self, ui: &Ui, desk: &mut Desk, window: Rect, now: Places, id: Id) {
        let reach = now.whole.expand(HANDLE / 2.0);
        let response = ui.interact(reach, id.with("hands"), Sense::click_and_drag());
        let ctx = ui.ctx();
        let over = response.hover_pos().and_then(|at| corner_at(now.whole, at));
        match (grip(&response), self.hold) {
            (Grip::Pressed(at), _) => {
                self.hold = Some(match corner_at(now.whole, at) {
                    Some(corner) => {
                        let still = Vec2::splat(1.0) - corner;
                        Hold::Scaling { still, at: now.whole.min + still * now.whole.size() }
                    }
                    None => Hold::Moving(at - now.whole.min),
                });
            }
            (Grip::Moved(at), Some(Hold::Moving(from))) => now.keep(&mut desk.app, window, at - from),
            (Grip::Moved(to), Some(Hold::Scaling { still, at })) => {
                let pulled = (to - at) * (Vec2::splat(1.0) - 2.0 * still);
                let one = Places::size(1.0, now.three, now.upright) - Places::size(0.0, now.three, now.upright);
                let high = if now.upright && now.three { 3.0 * CAPTION } else { CAPTION };
                let wide = (pulled.x / one.x).max((pulled.y - high) / one.y);
                let room = ((at - window.min) * still + (window.max - at) * (Vec2::splat(1.0) - still)).max(Vec2::ZERO);
                let most = (room.x / one.x).min((room.y - high) / one.y);
                let [least, widest] = app_commands::Reference::WIDE;
                let wide = wide.min(most).clamp(least, widest).round();
                desk.app.session.view.trace.reference.wide = wide;
                let new = Places { wide, ..now };
                new.keep(&mut desk.app, window, at - still * Places::size(wide, now.three, now.upright));
            }
            (Grip::LetGo | Grip::Cancelled, _) => self.hold = None,
            _ => {}
        }
        let corner = match self.hold {
            Some(Hold::Scaling { still, .. }) => Some(Vec2::splat(1.0) - still),
            Some(Hold::Moving(_)) => None,
            None => over,
        };
        if let Some(corner) = corner {
            cursors::scale(ctx, if corner.x == corner.y { Along::Falling } else { Along::Rising });
        } else if response.hovered() || self.hold.is_some() {
            ctx.set_cursor_icon(CursorIcon::Default);
        }
        if let Some(Moved::Zoom(times, _)) = moved(ui, now.whole) {
            let set = &mut desk.app.session.view.trace.reference;
            let [least, most] = app_commands::Reference::ZOOM;
            let times = if times > 1.0 { NOTCH } else { 1.0 / NOTCH };
            set.zoom = (set.zoom * times).clamp(least, most).round();
        }
        if let Some(at) = keys::menu_wanted(&response) {
            menu::open(ctx, id, at, tokens::MENU_MIN_WIDTH);
        }
        let upright = desk.app.session.view.trace.reference.upright;
        menu::show(ctx, id, |m| {
            m.command_row(desk, "trace.vertical", &Row { current: upright, ..Row::default() });
            m.command_row(desk, "trace.reference", &Row { current: true, ..Row::default() });
        });
    }

    fn one(&mut self, ui: &Ui, desk: &Desk, look: &CloseLook, (n, shot): (usize, Option<CloseShot>), square: Rect) {
        let caption = Rect::from_min_max(square.left_bottom(), square.right_bottom() + vec2(0.0, CAPTION));
        ui.painter().rect_filled(square.union(caption), tokens::SQUARE, tokens::surface());
        let painter = ui.painter().with_clip_rect(square);
        let middle = sharp(ui.ctx(), square.center());
        if let Some(shot) = shot {
            self.picture(ui.ctx(), desk, look, (n, shot), (&painter, square, middle));
            cross(&painter, middle, square.width(), desk.app.session.view.trace.reference.turn);
        } else if let Some(last) = self.last.get_mut(n) {
            *last = None;
        }
        self::caption(ui.painter(), desk, caption, n, shot);
        if n > 0 && self.last.len() > 1 {
            let edge = square.union(caption);
            let upright = desk.app.session.view.trace.reference.upright;
            let end = if upright { edge.right_top() } else { edge.left_bottom() };
            ui.painter().line_segment([edge.min, end], hairline(tokens::border()));
        }
    }

    fn picture(
        &mut self,
        ctx: &Context,
        desk: &Desk,
        look: &CloseLook,
        (n, shot): (usize, CloseShot),
        (painter, square, middle): (&Painter, Rect, Pos2),
    ) {
        let zoom = desk.app.session.view.trace.reference.zoom / 100.0 * shot.times;
        // Pixels of the film from the middle to the edge.
        let half = f64::from(square.width() * ctx.pixels_per_point()) / 2.0 / zoom;
        let wish = CloseWish { area: around(shot.at, half), has_edges: zoom >= EDGES_FROM };
        let Some(last) = self.last.get_mut(n) else { return };
        if let Some(made) = desk.thumbs.close(look.film, shot.frame, wish) {
            *last = Some(Shown { picture: made.picture.clone(), area: made.of.area, shot });
        }
        let Some(shown) = last else { return };
        // The one of another frame stands still until its own is there.
        let (at, times) = if shown.shot.frame == shot.frame { (shot.at, zoom) } else { (shown.shot.at, zoom) };
        let points = times / f64::from(ctx.pixels_per_point());
        let [l, t, r, b] = shown.area.map(f64::from);
        let on = |x: f64, y: f64| middle + vec2(((x - at[0]) * points) as f32, ((y - at[1]) * points) as f32);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let texture: TextureId = shown.picture.id();
        painter.image(texture, Rect::from_min_max(on(l, t), on(r, b)), whole, tokens::AS_IT_IS);
    }
}

/// Left, top, right and bottom of what is asked for around a place in the film.
fn around([x, y]: [f64; 2], half: f64) -> [i32; 4] {
    let less = |n: f64| (((n - half - MORE) / STEP).floor() * STEP) as i32;
    let more = |n: f64| (((n + half + MORE) / STEP).ceil() * STEP) as i32;
    [less(x), less(y), more(x), more(y)]
}

/// In the middle of a pixel of the screen, so that the cross is one pixel wide and says exactly where.
fn sharp(ctx: &Context, at: Pos2) -> Pos2 {
    let pixels = ctx.pixels_per_point();
    (at * pixels).floor() / pixels + Vec2::splat(0.5 / pixels)
}

/// As thin as the screen can show, all the way out.
fn cross(painter: &Painter, middle: Pos2, wide: f32, degrees: f64) {
    let pixel = 1.0 / painter.ctx().pixels_per_point();
    for turn in [degrees, degrees + 90.0] {
        let way = Vec2::angled(turn.to_radians() as f32) * wide;
        let ends = [middle - way, middle + way];
        let dark = tokens::faded(tokens::HALO.to_opaque(), CROSS_SEEN);
        painter.line_segment(ends, Stroke::new(3.0 * pixel, dark));
        painter.line_segment(ends, Stroke::new(pixel, tokens::TEXT));
    }
}

fn caption(painter: &Painter, desk: &Desk, rect: Rect, n: usize, shot: Option<CloseShot>) {
    let name = NAMES.get(n).map_or("", |name| app_labels::text(name));
    let is_now = n == 1;
    let color = match shot {
        Some(_) if is_now => tokens::accent(),
        Some(_) => tokens::TEXT,
        None => tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED),
    };
    let middle = rect.center().y;
    let left = pos2(rect.left() + tokens::SPACE_2, middle);
    let after = text(painter, left, Align2::LEFT_CENTER, name, Type::LabelStrong, color).right();
    let Some((shot, comp)) = shot.zip(desk.app.comp()) else { return };
    let words = format_timecode(shot.frame, comp.fps);
    let wide = width(painter, &words, Type::NumberSmall);
    let sign = tokens::HINT_MARK;
    let mut right = rect.right() - tokens::SPACE_2;
    // In a narrow one the name and the sign are enough.
    if after + wide + 2.0 * tokens::SPACE_2 + sign < right {
        text(painter, pos2(right, middle), Align2::RIGHT_CENTER, words, Type::NumberSmall, tokens::TEXT_MUTED);
        right -= wide + tokens::SPACE_2;
    }
    if !is_now {
        sign_of(painter, pos2(right - sign / 2.0, middle), shot.is_base);
    }
}

/// As in the timeline: where it was drawn, and where he has put it right.
pub fn sign_of(painter: &Painter, at: Pos2, is_base: bool) {
    if is_base {
        diamond(painter, at, tokens::HINT_MARK, tokens::accent(), Stroke::NONE);
    } else {
        painter.circle_filled(at, tokens::HINT_MARK / 2.0, tokens::accent());
    }
}
