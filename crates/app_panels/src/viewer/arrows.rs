//! The arrows of something in space. They stand in space themselves: they turn with the view, get shorter as they point
//! away, and the nearest lies on top. Only their size is that of the screen, however far away the thing is.

use super::gizmo::{Fit, arrows_seen, from_line, letter, ramp};
use super::lines::{EDGE, Line};
use super::stage::Stage;
use app_commands::Way;
use app_commands::holding::{Deep, END_ON, Held};
use app_geom::space::Spot;
use app_ui_kit::paint::{around, shaded, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Painter, Pos2, Shape, Stroke, Vec2, vec2};

/// In points, for an arrow that lies across the view.
const LONG: f32 = 72.0;
const FROM: f32 = 8.0;
const CONE: f32 = 15.0;
const CONE_WIDE: f32 = 5.2;
/// So many corners has the round end of a cone.
const ROUND: usize = 24;
/// From a layer of this size the arrows have their whole length; on a smaller one never less than half of it.
const ROOMY: f32 = 140.0;
/// It is taken hold of from a little outside the anchor to past the tip.
const GRIP_FROM: f32 = 14.0;
const GRIP_PAST: f32 = 6.0;
const REACH: f32 = 6.0;
/// The button an arrow turns into when it points straight at who looks, and how far from the middle it is hit.
const BUTTON: f32 = 10.0;
const BUTTON_REACH: f32 = 13.0;
/// It comes slowly, from when this part of the arrow is seen.
const BUTTON_COMES: f32 = 0.3;
/// The letter of the axis, from the tip, and how near the anchor it may come.
const LETTER_FROM: f32 = 13.0;
const LETTER_NEAREST: f32 = 20.0;
/// How much lighter one side of a cone is, how much darker the other, and its end.
const LIGHT: f32 = 0.35;
const SHADE: f32 = 0.35;
const END_SHADE: f32 = 0.45;

struct Arrow {
    way: Way,
    middle: Pos2,
    /// From the anchor to the tip, on the screen.
    along: Vec2,
    /// How much of it is seen: 1 = it lies across the view.
    seen: f32,
    /// Above 0 = it points away from who looks.
    away: f32,
    is_end_on: bool,
    base: Vec2,
    round: Vec<Pos2>,
}

/// The one furthest away first.
pub struct Arrows(Vec<Arrow>);

impl Arrows {
    /// There are none on a tiny layer, unless it is being moved.
    pub fn new(stage: &Stage, held: &Held, is_moving: bool) -> Self {
        let Some(deep) = held.deep.filter(|d| d.has_arrows) else { return Self(Vec::new()) };
        let fit = Fit::of(stage, held);
        if !is_moving && fit.is_some_and(|f| arrows_seen(&f) <= 0.0) {
            return Self(Vec::new());
        }
        let size = fit.map_or(1.0, |f| (f.size / ROOMY).clamp(0.5, 1.0));
        let (at, middle) = (deep.pivot(), stage.to_screen(deep.pivot()));
        let mut all = Way::ALL.map(|way| Arrow::new(&deep, way, middle, size, |way| stage.askew_way(at, way)));
        all.sort_by(|a, b| b.away.total_cmp(&a.away));
        Self(all.into())
    }

    /// The axis the pointer takes hold of: of two that cross, the nearest.
    pub fn under(&self, pointer: Pos2) -> Option<Way> {
        let button = self.0.iter().find(|a| a.is_end_on && a.middle.distance(pointer) <= BUTTON_REACH);
        let arrow = || self.0.iter().rev().find(|a| !a.is_end_on && a.is_near(pointer));
        button.or_else(arrow).map(|a| a.way)
    }

    /// `anchor` draws what lies between those that point away and those that point at who looks.
    pub fn draw(&self, painter: &Painter, hot: Option<Way>, anchor: impl FnOnce()) {
        let (behind, before) = self.0.split_at(self.0.partition_point(|a| a.away > 0.0));
        let draw = |a: &Arrow| a.draw(painter, hot == Some(a.way));
        behind.iter().for_each(draw);
        anchor();
        before.iter().for_each(draw);
    }
}

impl Arrow {
    /// `askew` = how the comp lies on the screen.
    fn new(deep: &Deep, way: Way, middle: Pos2, size: f32, askew: impl Fn(Vec2) -> Vec2) -> Self {
        let on_screen = |way: Spot| {
            let [x, y, away] = deep.view.near(deep.spot, way);
            (vec2(x as f32, y as f32), away as f32)
        };
        let (one, away) = on_screen(way.unit());
        let seen = one.length();
        let one = askew(one);
        // The end of the cone lies along the two other axes.
        let [across, up] = match way {
            Way::X => [Way::Y, Way::Z],
            Way::Y => [Way::Z, Way::X],
            Way::Z => [Way::X, Way::Y],
        };
        let ([across, up], cone) = ([across, up].map(|w| askew(on_screen(w.unit()).0)), size.max(0.7));
        let base = one * (LONG * size - CONE * cone);
        let round = (0..ROUND).map(|i| {
            let (s, c) = (i as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
            middle + base + (across * c + up * s) * CONE_WIDE * cone
        });
        let is_end_on = seen < END_ON as f32;
        Self { way, middle, along: one * LONG * size, seen, away, is_end_on, base, round: round.collect() }
    }

    fn tip(&self) -> Pos2 {
        self.middle + self.along
    }

    fn is_near(&self, pointer: Pos2) -> bool {
        let (toward, long) = (self.along.normalized(), self.along.length());
        let ends = [GRIP_FROM.min(long), long + GRIP_PAST].map(|n| self.middle + toward * n);
        from_line(pointer, ends[0], ends[1]) <= REACH
    }

    fn draw(&self, painter: &Painter, is_hot: bool) {
        let color = match self.way {
            Way::X => tokens::accent(),
            Way::Y => tokens::OVERLAY_LINE,
            Way::Z => tokens::TEXT_MUTED,
        };
        let (color, wide) = if is_hot { (tokens::TEXT, 3.0) } else { (color, 2.0) };
        let shaft = || {
            let from = self.along.normalized() * FROM * self.seen.min(1.0);
            // Nothing is left of it when it is seen from the end.
            if (self.base - from).dot(self.along) > 0.0 && !self.is_end_on {
                Line::new(wide, color).open(painter, &[self.middle + from, self.middle + self.base]);
            }
        };
        if self.away > 0.0 {
            self.cone(painter, color);
            painter.add(Shape::convex_polygon(self.round.clone(), dark(color, END_SHADE), Stroke::NONE));
            shaft();
        } else {
            shaft();
            self.cone(painter, color);
        }
        let button = 1.0 - ramp(self.seen, END_ON as f32, BUTTON_COMES);
        if button > 0.0 {
            let ring = |wide: f32, color| painter.circle_stroke(self.middle, BUTTON, Stroke::new(wide, color));
            ring(wide + EDGE, tokens::faded(tokens::HALO, button));
            ring(wide, tokens::faded(color, button));
        }
        self.letter(painter, color);
    }

    fn cone(&self, painter: &Painter, color: Color32) {
        let shape = hull(self.round.iter().copied().chain([self.tip()]).collect());
        painter.add(around(&shape, Stroke::new(EDGE, tokens::HALO)));
        painter.add(Shape::convex_polygon(shape.clone(), color, Stroke::NONE));
        // Light comes from above, so the colour goes over from one side of the cone to the other.
        let side = self.along.normalized().rot90();
        let up = if side.y > 0.0 { -side } else { side };
        let center = self.middle + self.base;
        let shade = |p: Pos2| {
            let n = ((p - center).dot(up) / CONE_WIDE).clamp(-1.0, 1.0);
            if n > 0.0 { tokens::mix(tokens::TEXT, n * LIGHT, color) } else { dark(color, -n * SHADE) }
        };
        // A little inside the shape, so its smooth edge stays.
        let inner = |p: Pos2| p + (center.lerp(self.tip(), 0.3) - p) * 0.08;
        painter.add(shaded(shape.iter().map(|p| (inner(*p), shade(*p)))));
    }

    fn letter(&self, painter: &Painter, color: Color32) {
        let from = self.along + self.along.normalized() * LETTER_FROM * self.seen.min(1.0);
        // Seen from the end it stands up and to the right of the button.
        let beside = (1.0 - from.length() / LETTER_NEAREST).max(0.0) * LETTER_NEAREST * 0.75;
        let at = self.middle + from + vec2(beside, -beside);
        let words = app_labels::text(letter(self.way));
        for way in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
            text(painter, at + way, Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::HALO);
        }
        text(painter, at, Align2::CENTER_CENTER, words, Type::NumberSmall, color);
    }
}

fn dark(color: Color32, amount: f32) -> Color32 {
    tokens::mix(tokens::NO_LIGHT, amount, color)
}

/// The corners of what holds all the points, round it once.
fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = Pos2>| {
        let mut half: Vec<Pos2> = Vec::new();
        for p in points {
            while let [.., a, b] = half[..] {
                if (b - a).rot90().dot(p - b) < 0.0 {
                    break;
                }
                half.pop();
            }
            half.push(p);
        }
        half.pop();
        half
    };
    let mut all = half(&mut points.iter().copied());
    all.extend(half(&mut points.iter().rev().copied()));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::{App, Registry, Side};
    use app_ui_kit::{Rect, pos2};

    fn stage() -> Stage {
        let body = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1000.0));
        Stage { body, open: body, corner: Pos2::ZERO, zoom: 0.225, pixels_per_point: 1.0, held: None }
    }

    /// Something in space, looked at from outside, straight from the front.
    fn from_the_front() -> App {
        let (mut app, registry) = (App::default(), Registry::default());
        ["layer.new_solid", "layer.three_d"].iter().for_each(|c| registry.run(c, &mut app).unwrap());
        app.look_from(Side::Front);
        app
    }

    fn arrows(app: &App) -> Arrows {
        Arrows::new(&stage(), &app.held_layers().unwrap(), false)
    }

    fn tip(app: &App, way: Way) -> Pos2 {
        arrows(app).0.iter().find(|a| a.way == way).unwrap().tip()
    }

    #[test]
    fn no_arrow_jumps_while_he_walks_around() {
        let mut app = from_the_front();
        let around = app.orbit_middle().unwrap();
        app.orbit(around, [-60.0, -10.0]);
        let mut last = Way::ALL.map(|w| tip(&app, w));
        for _ in 0..240 {
            app.orbit(around, [0.5, 0.07]);
            let now = Way::ALL.map(|w| tip(&app, w));
            for (a, b) in last.iter().zip(now) {
                assert!(a.distance(b) < 1.0, "{a} {b}");
            }
            last = now;
        }
    }

    #[test]
    fn an_axis_that_points_straight_away_is_a_button() {
        let mut app = from_the_front();
        let middle = tip(&app, Way::Z);
        assert_eq!(arrows(&app).under(middle + vec2(9.0, 0.0)), Some(Way::Z));
        assert_eq!(arrows(&app).under(middle + vec2(40.0, 0.0)), Some(Way::X));
        assert_eq!(arrows(&app).under(middle + vec2(-20.0, 0.0)), None);
        let around = app.orbit_middle().unwrap();
        app.orbit(around, [-60.0, -20.0]);
        assert_eq!(arrows(&app).under(middle + vec2(-9.0, 0.0)), None, "seen from the side it is an arrow");
        assert_eq!(arrows(&app).under(tip(&app, Way::Z)), Some(Way::Z));
    }

    #[test]
    fn on_a_picture_that_lies_askew_the_arrows_do_too() {
        let app = from_the_front();
        let held = app.held_layers().unwrap();
        let turned = app_geom::Mat3::rotated(90.0).after(&app_geom::Mat3::scaled([3.0, 3.0]));
        let all = Arrows::new(&stage().holding(Some(turned)), &held, false);
        let x = all.0.iter().find(|a| a.way == Way::X).unwrap();
        assert!(x.along.x.abs() < 0.1 && (x.along.y - LONG).abs() < 0.1, "{}", x.along);
    }

    #[test]
    fn a_hull_goes_round_once() {
        let points = [[0.0, 0.0], [4.0, 0.0], [2.0, 1.0], [4.0, 4.0], [0.0, 4.0], [2.0, 2.0]].map(|[x, y]| pos2(x, y));
        assert_eq!(hull(points.into()).len(), 4);
    }
}
