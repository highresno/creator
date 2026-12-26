//! The row with the time of a clip: a line that says which moment of the film is seen when. Up is later in the film. Each
//! stretch has its speed in the middle, and a click there is for typing one.

use super::hand::{Doing, Hand};
use super::sight::{Clip, Hit, Sight};
use app_commands::value_rows::ValueRow;
use app_commands::{App, OnTime};
use app_project::clip_time::{Stretch, read_places};
use app_project::{ClipTime, FilmPlace, Layer, LayerId, Thing};
use app_time::Fps;
use app_ui_kit::paint::{dashes, frame, hairline, text, text_in, width};
use app_ui_kit::text_input::{self, Typing};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Align2, Color32, Desk, Pos2, Rect, Sense, Shape, Stroke, Ui, keys, numbers, pos2, vec2};
use std::sync::Arc;

/// Less is nothing.
const HAIR: f64 = 1e-4;
/// Speeds that are easy to stop on.
const EVEN: [f64; 14] = [-4.0, -2.0, -1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0];
/// How many seconds of film are between two lines, the first that has room.
const STEPS: [f64; 16] =
    [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1200.0, 1800.0, 3600.0];

/// What the menu on a clip has about its time.
pub const OF_CLIP: &[&str] = &["speed.show", "speed.type", "speed.reverse", "speed.freeze", "speed.normal"];

/// The line of one clip in its row: where a moment of the clip and of the film are in the window.
pub struct Line {
    pub layer: Arc<Layer>,
    pub time: ClipTime,
    /// How long the film is, in seconds.
    pub film: f64,
    fps: Fps,
    strip: Rect,
}

/// What he took hold of in the row, as it was then. All is counted from there.
#[derive(Clone)]
pub struct Grip {
    layer: Arc<Layer>,
    time: ClipTime,
    film: f64,
    what: What,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    Point(u32),
    /// The line, at this time.
    Line(f64),
    Speed(usize, f64),
    End,
    Soft(u32),
}

impl std::fmt::Debug for Grip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.what.fmt(f)
    }
}

impl PartialEq for Grip {
    fn eq(&self, other: &Self) -> bool {
        self.layer.id == other.layer.id && self.what == other.what
    }
}

fn room(strip: Rect) -> [f32; 2] {
    let [over, under] = tokens::TIME_ROOM;
    let least = strip.height() / 4.0;
    [strip.top() + over.min(least), strip.bottom() - under.min(least)]
}

impl Line {
    pub fn of(app: &App, sight: &Sight, clip: &Clip, strip: Rect) -> Option<Self> {
        // While he trims it is drawn as it will be.
        let (_, film) = app.time_of(clip.layer.id)?;
        let fps = sight.comp.fps;
        Some(Self { layer: Arc::clone(&clip.layer), time: clip.layer.time_now(fps), film, fps, strip })
    }

    fn x(&self, sight: &Sight, at: f64) -> f32 {
        sight.x(self.layer.frame_of(at, self.fps))
    }

    fn at(&self, sight: &Sight, x: f32) -> f64 {
        self.layer.clip_time(sight.frame(x), self.fps)
    }

    fn y(&self, film: f64) -> f32 {
        let [top, bottom] = room(self.strip);
        bottom - (film / self.film.max(HAIR)) as f32 * (bottom - top)
    }

    fn film_at(&self, y: f32) -> f64 {
        let [top, bottom] = room(self.strip);
        f64::from((bottom - y) / (bottom - top)) * self.film
    }

    fn point(&self, sight: &Sight, i: usize) -> Option<Pos2> {
        self.time.points().get(i).map(|p| pos2(self.x(sight, p.at), self.y(p.film)))
    }

    /// Past the last point: the way to go on.
    fn plus(&self, sight: &Sight) -> Option<Pos2> {
        let last = self.time.points().len().checked_sub(1)?;
        Some(self.point(sight, last)? + vec2(tokens::TIME_PLUS, 0.0))
    }

    fn ends(&self, sight: &Sight, s: &Stretch) -> [Pos2; 2] {
        [s.from, s.to].map(|p| pos2(self.x(sight, p.at), self.y(p.film)))
    }

    /// Where the number of a stretch is, in the middle of what is seen of it. `None` = nothing of it is seen, or it is a
    /// jump. The other thing says whether there is room for it, or it is only there while the pointer is.
    fn speed_place(&self, sight: &Sight, ui_width: impl Fn(&str) -> f32, i: usize) -> Option<(Rect, bool)> {
        let stretch = self.time.stretch(i).filter(|s| !s.is_jump())?;
        let [from, to] = self.ends(sight, &stretch);
        let (left, right) = (from.x.max(sight.room.left()), to.x.min(sight.room.right()));
        if right < left {
            return None;
        }
        let x = f32::midpoint(left, right);
        let at = self.at(sight, x).clamp(stretch.from.at, stretch.to.at - HAIR.min(stretch.long() / 2.0));
        let size = vec2(ui_width(&percent(stretch.speed())).max(tokens::TIME_PILL), tokens::PILL);
        Some((Rect::from_center_size(pos2(x, self.y(self.time.film(at))), size), from.distance(to) >= size.x))
    }

    /// Every number with its place, and whether it is always there. Two steep stretches close together have room for one.
    fn speeds(&self, sight: &Sight, ui_width: impl Fn(&str) -> f32) -> Vec<(usize, Rect, bool)> {
        let mut out: Vec<(usize, Rect, bool)> = Vec::new();
        for i in 0..self.time.stretches().len() {
            let Some((rect, fits)) = self.speed_place(sight, &ui_width, i) else { continue };
            let is_free = !out.iter().any(|(_, other, shown)| *shown && other.expand(2.0).intersects(rect));
            out.push((i, rect, fits && is_free));
        }
        out
    }

    /// The two handles that say how soft a point is.
    fn soft_places(&self, sight: &Sight, i: usize) -> Option<[Pos2; 2]> {
        let (before, after) = (self.time.stretch(i.checked_sub(1)?)?, self.time.stretch(i)?);
        if before.is_jump() || after.is_jump() || (before.speed() - after.speed()).abs() < 0.01 {
            return None;
        }
        let own = self.time.points().get(i)?.at;
        let least = sight.frames(tokens::TIME_SOFT) / self.fps.per_second();
        let far = self.time.softness(i).max(least.min(before.long() / 2.0).min(after.long() / 2.0));
        Some([own - far, own + far].map(|at| pos2(self.x(sight, at), self.y(self.time.film(at)))))
    }

    /// The stretch whose line is under the pointer.
    fn stretch_under(&self, sight: &Sight, to: Pos2) -> Option<usize> {
        let near = tokens::LEVEL_HIT;
        let jump = self.time.stretches().position(|s| {
            let [a, b] = self.ends(sight, &s);
            s.is_jump() && (a.x - to.x).abs() < near && to.y > a.y.min(b.y) && to.y < a.y.max(b.y)
        });
        let [first, last] = self.time.ends();
        let at = self.at(sight, to.x);
        if jump.is_some() || at < first || at > last {
            return jump;
        }
        // Straight across the line, or a steep one could hardly be hit.
        let (left, right) = (self.x(sight, first), self.x(sight, last));
        let y = |x: f32| self.y(self.time.film(self.at(sight, x)));
        let [a, b] = [(to.x - 1.0).max(left), (to.x + 1.0).min(right)];
        let steep = if b > a { (y(b) - y(a)) / (b - a) } else { 0.0 };
        ((y(to.x) - to.y).abs() / 1.0_f32.hypot(steep) < near).then(|| self.time.stretch_at(at))
    }

    /// What is under the pointer. `None` = beside everything.
    fn hit(&self, sight: &Sight, to: Pos2, ui_width: impl Fn(&str) -> f32) -> Option<Hit> {
        let layer = self.layer.id;
        let plus = self.plus(sight).is_some_and(|p| p.distance(to) < tokens::TIME_PLUS_HIT);
        let far = |i: usize| self.point(sight, i).map_or(f32::INFINITY, |p| p.distance(to));
        let all = 0..self.time.points().len();
        let point = all.clone().filter(|i| far(*i) <= tokens::POINT_HIT).min_by(|a, b| far(*a).total_cmp(&far(*b)));
        if let Some(p) = point.and_then(|i| self.time.points().get(i)) {
            return Some(Hit::Time(layer, OnTime::Point(p.id)));
        }
        if plus {
            return Some(Hit::Time(layer, OnTime::End));
        }
        let on_soft = |i: &usize| {
            self.soft_places(sight, *i).is_some_and(|two| two.iter().any(|p| p.distance(to) < tokens::LEVEL_HIT))
        };
        if let Some(p) = all.clone().find(on_soft).and_then(|i| self.time.points().get(i)) {
            return Some(Hit::Soft(layer, p.id));
        }
        let speeds = self.speeds(sight, ui_width);
        let on = |shown: bool| {
            let inside = speeds.iter().filter(move |(_, rect, s)| *s == shown && rect.contains(to));
            inside.min_by(|a, b| a.1.center().distance(to).total_cmp(&b.1.center().distance(to))).map(|(i, ..)| *i)
        };
        let line = self.stretch_under(sight, to);
        if let Some(i) = on(true).or_else(|| on(false).filter(|i| line.is_none_or(|l| l == *i))) {
            return Some(Hit::Time(layer, OnTime::Speed(i)));
        }
        let at = self.at(sight, to.x);
        line.map(|stretch| Hit::Time(layer, OnTime::Line { stretch, at }))
    }
}

/// How wide a number with a speed is, before anything is drawn: all figures are as wide.
fn room_for(words: &str) -> f32 {
    words.chars().count() as f32 * tokens::TIME_FIGURE + 2.0 * tokens::SPACE_2
}

/// The rows with the time of clips.
pub fn rows(sight: &Sight) -> impl Iterator<Item = (&Clip, Rect)> {
    sight.rows.all.iter().filter_map(|row| match &row.holds {
        super::rows::Holds::Values { layer, row: ValueRow::Time, .. } => Some((sight.clip(*layer)?, sight.strip(row))),
        _ => None,
    })
}

fn line_at(app: &App, sight: &Sight, to: Pos2) -> Option<Line> {
    let (clip, strip) = rows(sight).find(|(_, strip)| strip.contains(to))?;
    Line::of(app, sight, clip, strip)
}

/// What is under the pointer. `None` = no row with a time.
pub fn hit(app: &App, sight: &Sight, to: Pos2) -> Option<Hit> {
    let line = line_at(app, sight, to)?;
    let is_locked = sight.clip(line.layer.id).is_some_and(|c| c.locked);
    let layer = line.layer.id;
    Some(if is_locked { Hit::Locked } else { line.hit(sight, to, room_for).unwrap_or(Hit::Row(layer)) })
}

/// Keys and commands work on what the pointer is on, and beside the line on that time of the clip.
pub fn point_at(app: &mut App, sight: &Sight, to: Pos2) {
    let Some(line) = line_at(app, sight, to) else { return };
    let layer = line.layer.id;
    let on = match line.hit(sight, to, room_for) {
        Some(Hit::Time(_, on)) => on,
        Some(Hit::Soft(_, id)) => OnTime::Point(id),
        _ => {
            let [first, last] = line.time.ends();
            let at = line.at(sight, to.x);
            if at < first || at > last { OnTime::End } else { OnTime::Line { stretch: line.time.stretch_at(at), at } }
        }
    };
    app.session.pointed.time = Some((layer, on));
}

// ---------- words ----------

/// `12.5`, with a real minus.
fn number(of: f64) -> String {
    numbers::shown(of, 1).replace('-', "\u{2212}")
}

pub fn percent(speed: f64) -> String {
    if speed.abs() < HAIR {
        return app_labels::text("timeline.freeze").to_owned();
    }
    format!("{} %", number(speed * 100.0))
}

fn seconds(of: f64) -> String {
    format!("{} {}", number(of), app_labels::text("unit.seconds"))
}

/// `+5 s`, from the point before.
fn further(by: f64) -> String {
    if by > 0.0 { format!("+{}", seconds(by)) } else { seconds(by) }
}

// ---------- drawing ----------

/// What the pointer is on, or what he holds.
fn hot(hand: &Hand, lit: Option<&Hit>, layer: LayerId) -> Option<What> {
    if let Some(Doing::Time(grip)) = hand.doing() {
        return (grip.layer.id == layer).then_some(grip.what);
    }
    match lit? {
        Hit::Soft(l, id) if *l == layer => Some(What::Soft(*id)),
        Hit::Time(l, on) if *l == layer => Some(match on {
            OnTime::Point(id) => What::Point(*id),
            OnTime::Speed(i) => What::Speed(*i, 0.0),
            OnTime::Line { at, .. } => What::Line(*at),
            OnTime::End | OnTime::Field => What::End,
        }),
        _ => None,
    }
}

pub fn draw(ui: &mut Ui, desk: &Desk, sight: &Sight, hand: &Hand, lit: Option<&Hit>) {
    for (clip, strip) in rows(sight).filter(|(_, strip)| strip.intersects(sight.room)) {
        let Some(line) = Line::of(&desk.app, sight, clip, strip) else { continue };
        let hot = hot(hand, lit, clip.layer.id);
        app_ui_kit::panel::inside(ui, strip, "time", |ui| line.draw(ui, desk, sight, clip, hot));
    }
}

impl Line {
    fn draw(&self, ui: &Ui, desk: &Desk, sight: &Sight, clip: &Clip, hot: Option<What>) {
        let (painter, strip) = (ui.painter(), self.strip);
        let [first, last] = self.time.ends().map(|at| self.x(sight, at));
        let own = strip.with_min_x(first).with_max_x(last);
        painter.rect_filled(own.shrink2(vec2(0.0, tokens::HAIRLINE)), tokens::SQUARE, tokens::surface_raised());
        let hidden = strip.with_min_x(clip.rect.right());
        if last > hidden.left() + 1.0 {
            painter.rect_filled(hidden, tokens::SQUARE, tokens::faded(tokens::bg(), tokens::TIME_HIDDEN));
        }
        self.film_lines(ui);
        self.curve(ui, sight, hot);
        let picked = |i: usize| {
            let id = self.time.points().get(i).map(|p| p.id);
            id.is_some_and(|id| desk.app.session.timeline.times.contains(&(self.layer.id, id)))
        };
        let held = match hot {
            Some(What::Point(id) | What::Soft(id)) => self.time.number(id),
            _ => None,
        };
        let mut soft = Vec::new();
        for (i, p) in self.time.points().iter().enumerate() {
            let is_held = held == Some(i);
            if (is_held || picked(i))
                && let Some(two) = self.soft_places(sight, i)
            {
                two.iter().for_each(|at| dot(ui, *at, tokens::TIME_SOFT_DOT, None, tokens::TEXT_MUTED));
                soft.extend(two);
            }
            let is_hot = hot == Some(What::Point(p.id));
            let at = pos2(self.x(sight, p.at), self.y(p.film));
            let wide = if is_hot { tokens::TIME_POINT_LIT } else { tokens::TIME_POINT };
            dot(ui, at, wide, picked(i).then(tokens::accent), tokens::TEXT);
            self.words(ui, sight, i, at, is_hot || picked(i));
        }
        for (i, rect, shown) in self.speeds(sight, room_for) {
            let is_lit = matches!(hot, Some(What::Speed(n, _)) if n == i);
            let is_near = matches!(hot, Some(What::Line(at)) if self.time.stretch_at(at) == i);
            // Out of the way of the handles of a point.
            let is_free = !soft.iter().any(|at| rect.expand(tokens::TIME_SOFT_DOT).contains(*at));
            if (shown && is_free || is_lit || is_near)
                && let Some(stretch) = self.time.stretch(i)
            {
                self.pill(ui, rect, stretch.speed(), is_lit);
            }
        }
        if let Some(at) = self.plus(sight) {
            let color = if hot == Some(What::End) { tokens::TEXT } else { tokens::TEXT_MUTED };
            let (half, look) = (tokens::TIME_PLUS_SIZE / 2.0, Stroke::new(tokens::LEVEL_LINE, color));
            painter.line_segment([at - vec2(half, 0.0), at + vec2(half, 0.0)], look);
            painter.line_segment([at - vec2(0.0, half), at + vec2(0.0, half)], look);
        }
        let now = desk.app.session.frame;
        if self.layer.span.contains(now) {
            let at = self.layer.clip_time(now.0 as f64, self.fps);
            let here = pos2(self.x(sight, at), self.y(self.time.film(at)));
            painter.circle_filled(here, tokens::TIME_SOFT_DOT, tokens::accent());
        }
    }

    /// Lines at even moments of the film, with the seconds at the right.
    fn film_lines(&self, ui: &Ui) {
        let [top, bottom] = room(self.strip);
        let of = |step: f64| (step / self.film.max(HAIR)) as f32 * (bottom - top);
        let step = STEPS.into_iter().find(|s| of(*s) >= tokens::PILL).unwrap_or(self.film.max(HAIR));
        for i in 0..=(self.film / step + HAIR).floor().clamp(0.0, 100.0) as u32 {
            let film = f64::from(i) * step;
            let y = self.y(film).round() + tokens::HAIRLINE / 2.0;
            let [left, right] = [self.strip.left(), self.strip.right()];
            ui.painter().line_segment([pos2(left, y), pos2(right, y)], hairline(tokens::border()));
            let at = pos2(right - tokens::SPACE_2, y - tokens::SPACE_1);
            text(ui.painter(), at, Align2::RIGHT_CENTER, seconds(film), Type::Ruler, tokens::TEXT_MUTED);
        }
    }

    fn curve(&self, ui: &Ui, sight: &Sight, hot: Option<What>) {
        let seen = ui.clip_rect();
        for (i, stretch) in self.time.stretches().enumerate() {
            let is_hot = match hot {
                Some(What::Line(at)) => {
                    let near = self.time.stretch_at(at) == i && !stretch.is_jump();
                    near || stretch.is_jump() && (at - stretch.from.at).abs() < sight.frames(tokens::LEVEL_HIT)
                }
                _ => false,
            };
            let [from, to] = self.ends(sight, &stretch);
            if stretch.is_jump() {
                let color = if is_hot { tokens::TEXT } else { tokens::TEXT_MUTED };
                dashes(ui.painter(), from, to, Stroke::new(tokens::LEVEL_LINE, color));
                continue;
            }
            let color = if stretch.speed() < -HAIR { tokens::accent() } else { tokens::TEXT };
            let look = Stroke::new(if is_hot { tokens::LEVEL_LINE_LIT } else { tokens::LEVEL_LINE }, color);
            let [left, right] = [from.x.max(seen.left()), to.x.min(seen.right())];
            if right < left {
                continue;
            }
            let is_even = [i, i + 1].iter().all(|n| self.time.softness(*n) <= 0.0);
            let count = if is_even { 1.0 } else { ((right - left) / tokens::CURVE_STEP).ceil().max(1.0) };
            let last = stretch.to.at - HAIR.min(stretch.long() / 2.0);
            let along = (0..=count as usize).map(|n| left + (right - left) * n as f32 / count);
            let place = |x: f32| {
                let at = self.at(sight, x).clamp(stretch.from.at, last);
                pos2(x, self.y(self.time.film(at)))
            };
            ui.painter().add(Shape::line(along.map(place).collect(), look));
        }
    }

    /// The first point says where in the film it is, the others how far from the one before.
    fn words(&self, ui: &Ui, sight: &Sight, i: usize, at: Pos2, is_held: bool) {
        let points = self.time.points();
        let Some(own) = points.get(i) else { return };
        let say = |at: Pos2, align: Align2, words: String| {
            text(ui.painter(), at, align, words, Type::NumberSmall, tokens::TEXT);
        };
        let (over, under) = (-tokens::TIME_WORDS, tokens::TIME_WORDS);
        let Some(before) = i.checked_sub(1).and_then(|b| points.get(b)) else {
            let goes_down = self.time.stretch(0).is_some_and(|s| s.speed() < -HAIR);
            let down = if goes_down { over } else { under };
            return say(at + vec2(tokens::SPACE_2, down), Align2::LEFT_CENTER, seconds(own.film));
        };
        let by = own.film - before.film;
        let down = if by > 0.0 { over } else { under };
        let from = pos2(self.x(sight, before.at), self.y(before.film));
        let is_jump = self.time.stretch(i - 1).is_some_and(|s| s.is_jump());
        let beside = tokens::TIME_BESIDE;
        // At the end the plus is on the right.
        let is_narrow = at.x + tokens::TIME_PILL > sight.room.right();
        match () {
            () if is_jump && at.x - tokens::TIME_PILL > sight.room.left() => {
                say(at + vec2(-beside, down / 4.0), Align2::RIGHT_CENTER, further(by));
            }
            () if is_jump => say(at + vec2(beside, down), Align2::LEFT_CENTER, further(by)),
            () if !is_held && at.distance(from) < tokens::SPACE_4 => {}
            () if at.x - from.x < tokens::TIME_PILL && !is_narrow => {
                say(at + vec2(beside, down), Align2::LEFT_CENTER, further(by));
            }
            () => {
                let align = if is_narrow { Align2::RIGHT_CENTER } else { Align2::CENTER_CENTER };
                say(at + vec2(0.0, down), align, further(by));
            }
        }
    }

    fn pill(&self, ui: &Ui, rect: Rect, speed: f64, is_lit: bool) {
        let fill = if is_lit { tokens::surface_overlay() } else { tokens::surface() };
        ui.painter().rect_filled(rect, tokens::RADIUS_PILL, fill);
        frame(ui.painter(), rect, tokens::RADIUS_PILL, if is_lit { tokens::TEXT } else { tokens::BORDER_CONTROL });
        let is_even = (speed - 1.0).abs() < 0.005;
        let color = if is_even { tokens::TEXT } else { tokens::accent() };
        text_in(ui.painter(), rect, Align2::CENTER_CENTER, &percent(speed), Type::NumberSmall, color);
    }
}

fn dot(ui: &Ui, at: Pos2, wide: f32, fill: Option<Color32>, edge: Color32) {
    let look = Stroke::new(tokens::LEVEL_LINE, fill.unwrap_or(edge));
    ui.painter().circle(at, wide, fill.unwrap_or(tokens::surface()), look);
}

/// On the clip itself: how fast it goes, when that is the same all the way, and how much of it has no room before the
/// next clip.
pub fn on_clip(ui: &Ui, desk: &Desk, sight: &Sight, clip: &Clip) {
    let layer = &clip.layer;
    if layer.time.is_plain() {
        return;
    }
    let (now, fps) = (layer.time_now(sight.comp.fps), sight.comp.fps);
    let mut speeds = now.stretches().filter(|s| !s.is_jump()).map(|s| s.speed());
    let first = speeds.next().unwrap_or(1.0);
    let painter = ui.painter().with_clip_rect(clip.rect.intersect(ui.clip_rect()));
    let mut right = clip.rect.right() - tokens::SPACE_1;
    let mut tag = |words: &str, color: Color32| {
        let wide = width(&painter, words, Type::NumberSmall) + 2.0 * tokens::SPACE_1;
        let place = Rect::from_min_max(
            pos2(right - wide, clip.rect.top() + tokens::SPACE_1 / 2.0),
            pos2(right, clip.rect.top() + tokens::SPACE_1 / 2.0 + tokens::TIME_TAG),
        );
        if place.left() > clip.rect.left() + tokens::ICON_SMALL {
            painter.rect_filled(place, tokens::RADIUS_SMALL, tokens::bg());
            text_in(&painter, place, Align2::CENTER_CENTER, words, Type::NumberSmall, color);
            right = place.left() - tokens::SPACE_1 / 2.0;
        }
    };
    let hidden = now.ends()[1] - layer.clip_time(layer.span.end.0 as f64, fps);
    let next = |l: &Arc<Layer>| l.track == layer.track && l.span.start == layer.span.end;
    if desk.app.is_time_open(layer.id) && hidden > 0.03 && sight.comp.layers().any(next) {
        let edge = clip.rect.with_min_x(clip.rect.right() - tokens::TIME_BLOCKED);
        painter.rect_filled(edge, tokens::SQUARE, tokens::DANGER);
        tag(&further(hidden), tokens::TEXT);
    }
    if (first - 1.0).abs() > 0.005 && speeds.all(|s| (s - first).abs() < 1e-3) {
        tag(&percent(first), tokens::TEXT);
    }
}

// ---------- the hand ----------

/// He takes hold of what is under the pointer.
pub fn grip(app: &App, sight: &Sight, hit: &Hit) -> Option<Grip> {
    let (Hit::Time(layer, _) | Hit::Soft(layer, _)) = hit else { return None };
    let clip = sight.clip(*layer)?;
    let (time, film) = app.time_of(*layer)?;
    let what = match hit {
        Hit::Soft(_, id) => What::Soft(*id),
        Hit::Time(_, on) => match on {
            OnTime::Point(id) => What::Point(*id),
            OnTime::Line { stretch, at } => {
                // There is nothing between the two sides of a jump.
                time.stretch(*stretch).filter(|s| !s.is_jump())?;
                What::Line(*at)
            }
            OnTime::Speed(i) => What::Speed(*i, time.stretch(*i)?.speed()),
            OnTime::End => What::End,
            OnTime::Field => return None,
        },
        _ => return None,
    };
    Some(Grip { layer: Arc::clone(&clip.layer), time, film, what })
}

/// Along the way of a pull: 0 in the middle, backwards to the left, and as far from 50 to 100 as from 100 to 200.
fn share(speed: f64) -> f64 {
    (1.0 + 4.0 * speed.abs()).log2().copysign(speed)
}

fn speed_at(share: f64) -> f64 {
    ((share.abs().exp2() - 1.0) / 4.0).copysign(share)
}

/// The speed when he has pulled so far to the right. `free` = it stops nowhere.
fn pulled_speed(was: f64, across: f32, free: bool) -> f64 {
    let to = share(was) + f64::from(across / tokens::TIME_PULL);
    let mut speed = speed_at(to);
    if !free {
        speed = EVEN.into_iter().find(|even| (share(*even) - to).abs() < 0.1).unwrap_or(speed);
        speed = if speed.abs() < 0.1 { 0.0 } else { speed };
    }
    let speed = if speed.abs() < 0.02 { 0.0 } else { speed };
    (speed * 100.0).round() / 100.0
}

/// The nearest of some places that is close enough.
fn stick(at: f64, places: impl IntoIterator<Item = f64>, near: f64) -> f64 {
    let near = places.into_iter().filter(|p| (p - at).abs() < near);
    near.min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(at)
}

impl Grip {
    /// He is so far to the right and down from where he took hold.
    pub fn pull(&self, ui: &app_ui_kit::Context, app: &mut App, sight: &Sight, at: Pos2, far: [f32; 2]) -> Pulled {
        let free = keys::freely(ui);
        let layer = self.layer.id;
        let own = rows(sight).find(|(clip, _)| clip.layer.id == layer);
        let Some((_, strip)) = own else { return Ok(()) };
        let line = Line {
            layer: Arc::clone(&self.layer),
            time: self.time.clone(),
            film: self.film,
            fps: sight.comp.fps,
            strip,
        };
        let points = self.time.points();
        match self.what {
            What::Speed(i, was) => app.set_speed(layer, i, pulled_speed(was, far[0], free), true),
            What::Soft(id) => {
                let Some(p) = points.iter().find(|p| p.id == id) else { return Ok(()) };
                let soft = (line.at(sight, at.x) - p.at).abs();
                let is_none = soft * line.fps.per_second() < sight.frames(6.0);
                app.soften(layer, id, if is_none { 0.0 } else { soft })
            }
            What::Point(id) => {
                let Some(i) = self.time.number(id) else { return Ok(()) };
                let Some(p) = points.get(i) else { return Ok(()) };
                let mut far = far;
                if keys::straight(ui) {
                    if far[0].abs() > far[1].abs() { far[1] = 0.0 } else { far[0] = 0.0 }
                }
                let moves = app.picked_times();
                let moves = |id: u32| moves.get(&layer).is_some_and(|own| own.contains(&id));
                let beside = [i.checked_sub(1), Some(i + 1)];
                let beside = beside.map(|n| points.get(n?).filter(|p| !moves(p.id)).map(|p| [p.at, p.film]));
                let others = points.iter().filter(|p| p.id != id && !moves(p.id)).map(|p| p.film).collect();
                let [by, film_by] = line.moved(sight, [p.at, p.film], far, (beside, others), free);
                app.move_times(layer, id, by, film_by)?;
                look(app, layer, id);
                Ok(())
            }
            What::Line(held) => {
                let i = self.time.stretch_at(held);
                let film = self.time.film(held);
                let beside = [i, i + 1].map(|n| points.get(n).map(|p| [p.at, p.film]));
                let others = points.iter().map(|p| p.film).collect();
                let far = line.moved(sight, [held, film], far, (beside, others), free);
                app.add_times(layer, held, Some(far))?;
                let new = app.session.timeline.times.iter().find(|(l, _)| *l == layer).map(|(_, id)| *id);
                new.into_iter().for_each(|id| look(app, layer, id));
                Ok(())
            }
            What::End => {
                let Some(last) = points.last() else { return Ok(()) };
                let others = points.iter().map(|p| p.film).collect();
                let beside = [Some([last.at, last.film]), None];
                let far = line.moved(sight, [last.at, last.film], far, (beside, others), free);
                app.pull_time_end(layer, far[0], far[1])?;
                let new = app.time_of(layer).and_then(|(now, _)| now.points().last().map(|p| p.id));
                new.into_iter().for_each(|id| look(app, layer, id));
                Ok(())
            }
        }
    }
}

type Pulled = Result<(), app_project::EditError>;

/// While he pulls a point the viewer shows the picture there.
fn look(app: &mut App, layer: LayerId, id: u32) {
    let Some((now, _)) = app.time_of(layer) else { return };
    let project = app.store.project();
    let (Some(clip), Some(fps)) = (project.layer(layer), project.fps_of(Thing::Layer(layer))) else { return };
    let Some(point) = now.points().iter().find(|p| p.id == id) else { return };
    let frame = app_time::Frame(clip.frame_of(point.at, fps).round() as i64);
    if !app.session.playing {
        app.session.frame = frame.max(clip.span.start).min(clip.span.end + app_time::Frame(-1));
    }
}

/// The points before and after, each with its time and its place in the film, and the places of the other points.
type Around = ([Option<[f64; 2]>; 2], Vec<f64>);

impl Line {
    /// How far in time and in the film a place goes with the pointer. It stops at the ends of the film, at the places of
    /// other points, and where a stretch goes as fast as it was filmed, twice or half as fast.
    fn moved(&self, sight: &Sight, was: [f64; 2], far: [f32; 2], around: Around, free: bool) -> [f64; 2] {
        let ([before, after], others) = around;
        let per_second = self.fps.per_second();
        let even = |seconds: f64| (seconds * per_second).round() / per_second;
        let [mut at, mut film] = was;
        if far[1] != 0.0 {
            film = self.film_at(self.y(was[1]) + far[1]);
            if !free {
                let near = self.film_at(0.0) - self.film_at(5.0);
                film = stick(film, others.into_iter().chain([0.0, self.film]), near);
            }
            film = even(film).clamp(0.0, self.film);
        }
        if far[0] != 0.0 || !free && far[1] != 0.0 {
            at = self.at(sight, self.x(sight, was[0]) + far[0]);
            let mut held = None;
            if !free {
                let near = sight.frames(7.0) / per_second;
                let ahead = before.map(|[t, f]| [1.0, 2.0, 0.5].map(|speed| t + (film - f).abs() / speed));
                let behind = after.map(|[t, f]| t - (film - f).abs());
                let is_between =
                    |t: &f64| before.is_none_or(|[b, _]| *t > b + 0.04) && after.is_none_or(|[a, _]| *t < a);
                let places = ahead.into_iter().flatten().chain(behind).filter(is_between);
                let to = stick(at, places, near);
                held = (to != at).then_some(to);
            }
            at = held.unwrap_or_else(|| was[0] + even(at - was[0]));
        }
        [at - was[0], film - was[1]]
    }
}

// ---------- typing ----------

/// A speed or a place in the film while he types it.
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    layer: LayerId,
    on: OnTime,
    middle: Pos2,
    words: String,
}

/// Opens the field where the number is.
pub fn type_at(desk: &Desk, sight: &Sight, layer: LayerId, on: OnTime) -> Option<Typed> {
    let row = rows(sight).find(|(clip, _)| clip.layer.id == layer);
    let line = row.and_then(|(clip, strip)| Line::of(&desk.app, sight, clip, strip))?;
    let points = line.time.points();
    let (middle, words) = match on {
        OnTime::Speed(i) => {
            let (rect, _) = line.speed_place(sight, room_for, i).unwrap_or((line.strip, true));
            (rect.center(), number(line.time.stretch(i)?.speed() * 100.0))
        }
        OnTime::Point(id) => {
            let i = line.time.number(id)?;
            let own = points.get(i)?;
            let before = i.checked_sub(1).and_then(|b| points.get(b));
            let sign = |by: f64| if by > 0.0 { format!("+{}", number(by)) } else { number(by) };
            (line.point(sight, i)?, before.map_or_else(|| number(own.film), |b| sign(own.film - b.film)))
        }
        OnTime::End => (line.plus(sight)? + vec2(tokens::TIME_FIELD / 2.0, 0.0), String::new()),
        OnTime::Field | OnTime::Line { .. } => return None,
    };
    let half = vec2(tokens::TIME_FIELD, tokens::CONTROL) / 2.0;
    let inside = sight.room.shrink2(half);
    let middle = if inside.is_positive() { inside.clamp(middle) } else { sight.room.center() };
    Some(Typed { layer, on, middle, words })
}

/// `false` = he is done.
pub fn typing(ui: &mut Ui, desk: &mut Desk, typed: &mut Typed) -> bool {
    let rect = Rect::from_center_size(typed.middle, vec2(tokens::TIME_FIELD, tokens::CONTROL_SMALL));
    let id = ui.scope_id().with(("type_time", typed.layer));
    match text_input::over(ui, id, rect, &mut typed.words, Type::Number, Align::Center) {
        Typing::Going => return true,
        Typing::Dropped => {}
        Typing::Done => finish(desk, typed.layer, typed.on, &typed.words),
    }
    false
}

/// Words with no number in them change nothing.
fn finish(desk: &mut Desk, layer: LayerId, on: OnTime, words: &str) {
    if words.trim().is_empty() {
        return;
    }
    let places = read_places(words);
    let done = match (on, places.first()) {
        (_, None) => return desk.say("message.not_a_number"),
        (OnTime::Speed(i), Some(FilmPlace::By(n) | FilmPlace::To(n))) => desk.app.set_speed(layer, i, n / 100.0, false),
        _ => desk.app.type_places(layer, on, &places),
    };
    desk.check(done);
}

/// Its name, and the moment of the film at the playhead, which can be typed.
pub fn name(ui: &mut Ui, desk: &mut Desk, clip: &Clip, rect: Rect, hovered: bool) -> f32 {
    let line = rect.with_max_y(rect.top() + tokens::SUB_ROW);
    let field = Rect::from_min_max(
        pos2((line.right() - tokens::TIME_FIELD).max(line.left()), line.top() + 1.5),
        pos2(line.right() - tokens::SPACE_1, line.bottom() - 2.5),
    );
    let (layer, now) = (clip.layer.id, desk.app.session.frame);
    let project = desk.app.store.project();
    let Some(fps) = project.fps_of(Thing::Layer(layer)).filter(|_| clip.layer.span.contains(now)) else {
        return line.right();
    };
    let film = clip.layer.source_time(now.0 as f64, fps);
    let id = ui.scope_id().with(("time_field", layer));
    if let Some(mut words) = ui.ctx().data(|d| d.get_temp::<String>(id)) {
        let how = text_input::over(ui, id.with("field"), field, &mut words, Type::Number, Align::Max);
        ui.ctx().data_mut(|d| match how {
            Typing::Going => _ = d.insert_temp(id, words.clone()),
            Typing::Done | Typing::Dropped => d.remove::<String>(id),
        });
        if matches!(how, Typing::Done) && words != number(film) {
            finish(desk, layer, OnTime::Field, &words);
        }
        return field.left();
    }
    let response = ui.interact(field, id, Sense::click()).on_hover_cursor(app_ui_kit::CursorIcon::Text);
    if response.hovered() {
        ui.painter().rect_filled(field, tokens::RADIUS, tokens::surface_raised());
    }
    let color = if hovered || response.hovered() { tokens::TEXT } else { tokens::TEXT_MUTED };
    let inside = field.with_max_x(field.right() - tokens::SPACE_1);
    let words = text_in(ui.painter(), inside, Align2::RIGHT_CENTER, &seconds(film), Type::NumberSmall, color);
    if response.clicked() && !clip.locked {
        ui.ctx().data_mut(|d| d.insert_temp(id, number(film)));
    }
    words.left()
}

/// The points inside a box he draws.
pub fn in_box(app: &App, sight: &Sight, drawn: Rect) -> Vec<(LayerId, u32)> {
    let mut out = Vec::new();
    for (clip, strip) in rows(sight).filter(|(clip, strip)| !clip.locked && strip.intersects(drawn)) {
        let Some(line) = Line::of(app, sight, clip, strip) else { continue };
        let inside = |i: &usize| line.point(sight, *i).is_some_and(|at| drawn.contains(at));
        let found = (0..line.time.points().len()).filter(inside).filter_map(|i| line.time.points().get(i));
        out.extend(found.map(|p| (clip.layer.id, p.id)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speed_stops_on_even_numbers_and_with_alt_nowhere() {
        assert_eq!(pulled_speed(1.0, 0.0, false), 1.0);
        for speed in [-3.0, -0.4, 0.3, 1.0, 7.5, 2000.0] {
            assert!((speed_at(share(speed)) - speed).abs() < 1e-9 * speed.abs().max(1.0));
        }
        assert_eq!(pulled_speed(1.0, -140.0, false), 0.0, "the picture stands still");
        assert_eq!(pulled_speed(1.0, -280.0, false), -1.0);
        assert_eq!(pulled_speed(1.0, 52.0, false), 2.0);
        assert_ne!(pulled_speed(1.0, 52.0, true), 2.0);
    }

    #[test]
    fn numbers_say_which_way() {
        let (s, still) = (app_labels::text("unit.seconds"), app_labels::text("timeline.freeze"));
        assert_eq!([1.0, -0.5, 0.0, 12.345].map(percent), ["100 %", "\u{2212}50 %", still, "1234.5 %"]);
        assert_eq!([5.0, -20.04].map(further), [format!("+5 {s}"), format!("\u{2212}20 {s}")]);
    }
}
