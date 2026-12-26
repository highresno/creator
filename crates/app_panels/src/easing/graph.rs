//! The large curve. He takes hold of a handle, or of anywhere, and then the nearest one comes along. In a spring or a
//! bounce there is one point: how far the first one goes, and when.

use super::small::{self, line};
use super::way::{Picture, Way};
use app_commands::eases::EaseSide;
use app_project::{Ease, Swing};
use app_time::Frame;
use app_ui_kit::grip::{Grip, grip};
use app_ui_kit::menu;
use app_ui_kit::paint::{self, dashes, diamond, hairline, text};
use app_ui_kit::panel::inside;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Pos2, Rect, Sense, Stroke, Ui, Vec2, keys, numbers, pos2, vec2};

/// So fast that the curve would be all steepness and nothing else. Faster is drawn as this.
const FASTEST: f64 = 12.0;
/// A swing over the end that is worth a number.
const SEEN: f64 = 0.02;
/// How much is seen before and after, of what is between.
const AROUND: f64 = 0.2;

/// Where frames and values are on the screen.
#[derive(Debug, Clone, Copy)]
struct Sight {
    x: [f32; 2],
    y: [f32; 2],
    frames: [f64; 2],
    values: [f64; 2],
}

impl Sight {
    fn at(&self, frame: f64, value: f64) -> Pos2 {
        let part = |n: f64, [a, b]: [f64; 2]| ((n - a) / (b - a)) as f32;
        let (x, y) = (part(frame, self.frames), part(value, self.values));
        pos2(self.x[0] + (self.x[1] - self.x[0]) * x, self.y[1] + (self.y[0] - self.y[1]) * y)
    }

    fn place(&self, at: Pos2) -> [f64; 2] {
        let part = |n: f32, [a, b]: [f32; 2]| f64::from((n - a) / (b - a));
        let (x, y) = (part(at.x, self.x), part(at.y, [self.y[1], self.y[0]]));
        [self.frames[0] + (self.frames[1] - self.frames[0]) * x, self.values[0] + (self.values[1] - self.values[0]) * y]
    }
}

/// What he can take hold of.
#[derive(Debug, Clone, Copy)]
struct Handle {
    way: usize,
    /// `None` = the point of a spring or a bounce.
    side: Option<EaseSide>,
    /// The part of the time, and of the change or of an even speed.
    at: [f64; 2],
}

/// What he holds, and how things were when he took it.
#[derive(Debug, Clone, Copy)]
struct Hand {
    side: Option<EaseSide>,
    swing: Option<Swing>,
    /// From the pointer to the handle.
    off: Vec2,
    sight: Sight,
    /// First frame, how long, first value, how much it changes.
    way: [f64; 4],
}

#[derive(Default)]
pub struct Graph {
    hand: Option<Hand>,
}

/// How the numbers of an easing become values on the screen.
#[derive(Clone, Copy)]
struct Scale {
    speed: bool,
    per_second: f64,
}

impl Scale {
    fn value(self, way: &Way, share: f64) -> f64 {
        if self.speed { share * way.change / way.long() * self.per_second } else { way.value(share) }
    }

    fn points(self, way: &Way, ease: Ease, steps: u16) -> Vec<[f64; 2]> {
        let shares = if self.speed {
            let even = |i: u16| (f64::from(i) / f64::from(steps)).clamp(1e-4, 1.0 - 1e-4);
            (0..=steps).map(even).map(|t| [t, ease.speed(t).clamp(-FASTEST, FASTEST)]).collect()
        } else {
            small::points(ease, steps)
        };
        let first = way.frames[0].0 as f64;
        shares.into_iter().map(|[t, share]| [first + way.long() * t, self.value(way, share)]).collect()
    }
}

fn handles(picture: &Picture, speed: bool) -> Vec<Handle> {
    let mut all = Vec::new();
    for (i, way) in picture.ways.iter().enumerate() {
        let mut add = |side, at| all.push(Handle { way: i, side, at });
        match way.ease {
            Ease::Curve([x1, y1, x2, y2]) => {
                let pace = |y: f64, x: f64| (y / x.max(0.01)).clamp(-FASTEST, FASTEST);
                if super::has(way.part, true) {
                    add(Some(EaseSide::Leaving), [x1, if speed { pace(y1, x1) } else { y1 }]);
                }
                if super::has(way.part, false) {
                    add(Some(EaseSide::Arriving), [x2, if speed { pace(1.0 - y2, 1.0 - x2) } else { y2 }]);
                }
            }
            Ease::Swing(swing) if !speed => add(None, swing.knob()),
            Ease::Swing(_) | Ease::Hold => {}
        }
    }
    all
}

/// All that must be seen, with some room around it.
fn sight(rect: Rect, picture: &Picture, scale: Scale, handles: &[Handle], lines: &[Vec<[f64; 2]>]) -> Sight {
    let [side, top, bottom] = tokens::EASE_MARGIN;
    let side = side.min(rect.width() * 0.13);
    let held = handles.iter().filter_map(|h| Some(scale.value(picture.ways.get(h.way)?, h.at[1])));
    let ends = picture.ways.iter().flat_map(|w| [0.0, if scale.speed { 0.0 } else { 1.0 }].map(|u| scale.value(w, u)));
    let all = lines.iter().flatten().map(|p| p[1]).chain(held).chain(ends);
    let (lo, hi) = all.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let room = if hi - lo < 1e-9 { 1.0 } else { (hi - lo) * AROUND };
    let y = [rect.top() + top, (rect.bottom() - bottom).max(rect.top() + top + 1.0)];
    let x = [rect.left() + side, (rect.right() - side).max(rect.left() + side + 1.0)];
    Sight { x, y, frames: picture.ends(), values: [lo - room, hi + room] }
}

impl Graph {
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect, picture: Option<&Picture>, speed: bool) {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::bg());
        let id = ui.scope_id().with("curve");
        let response = ui.interact(rect, id, Sense::click_and_drag());
        if let Some(at) = keys::menu_wanted(&response) {
            menu::open(ui.ctx(), id, at, 0.0);
        }
        menu::show(ui.ctx(), id, |m| {
            ["ease.copy", "ease.paste", "ease.reverse"].iter().for_each(|c| m.command(desk, c));
            m.line();
            ["key.hold", "ease.keep"].iter().for_each(|c| m.command(desk, c));
        });
        let Some(picture) = picture else {
            self.hand = None;
            let quiet = tokens::faded(tokens::TEXT_MUTED, tokens::EMPTY);
            app_ui_kit::icons::icon(ui.painter(), "panel_easing", rect.center(), tokens::ICON_EMPTY, quiet);
            return;
        };
        let scale = Scale { speed, per_second: picture.fps.per_second() };
        let wide = rect.width() as f64 / (picture.ends()[1] - picture.ends()[0]).max(1.0);
        let lines: Vec<_> = picture.ways.iter().map(|w| scale.points(w, w.ease, steps(w, wide))).collect();
        let handles = handles(picture, speed);
        let mut sight = sight(rect, picture, scale, &handles, &lines);
        // It stands still under his hand.
        if let Some(hand) = self.hand {
            sight.values = hand.sight.values;
        }
        let spots: Vec<_> = handles.iter().filter_map(|h| spot(picture, scale, &sight, h)).collect();
        inside(ui, rect, "in_the_curve", |ui| {
            grid(ui, rect, &sight, speed);
            if !speed && !picture.is_still {
                around(ui, desk, picture, &sight);
            }
            for (way, points) in picture.ways.iter().zip(&lines) {
                if let Some(other) = way.other {
                    curve(ui, &sight, &scale.points(way, other, steps(way, wide)), (2.0, tokens::OTHER_LINE));
                }
                small::draw(
                    ui.painter(),
                    points.iter().map(|[f, v]| sight.at(*f, *v)),
                    line(tokens::EASE_LINE, tokens::accent()),
                );
            }
            tops(ui, picture, scale, &sight, &lines);
            ends(ui, picture, rect, &sight, speed);
            let near = ui.ctx().pointer_latest_pos().filter(|_| response.hovered() || self.hand.is_some());
            draw_handles(ui, &spots, near);
            now(ui, desk, picture, rect, &sight);
        });
        self.follow(ui, desk, picture, (&handles, &spots), &sight, (speed, grip(&response)));
    }

    /// What his hand does.
    fn follow(
        &mut self,
        ui: &Ui,
        desk: &mut Desk,
        picture: &Picture,
        (handles, spots): (&[Handle], &[Spot]),
        sight: &Sight,
        (speed, grip): (bool, Grip),
    ) {
        match grip {
            Grip::No => {}
            Grip::Pressed(at) => {
                let far = |s: &Spot| s.at.distance_sq(at);
                let nearest = spots.iter().zip(handles).min_by(|(a, _), (b, _)| far(a).total_cmp(&far(b)));
                self.hand = nearest.and_then(|(spot, handle)| {
                    let way = picture.ways.get(handle.way)?;
                    let swing = if let Ease::Swing(swing) = way.ease { Some(swing) } else { None };
                    let way = [way.frames[0].0 as f64, way.long(), way.from, way.change];
                    Some(Hand { side: handle.side, swing, off: spot.at - at, sight: *sight, way })
                });
            }
            Grip::Moved(at) => {
                if let Some(hand) = self.hand {
                    let to = hand.to(at, speed.then(|| picture.fps.per_second()), keys::held_keys(ui.ctx()).ctrl);
                    let done = match (hand.side, hand.swing) {
                        (Some(side), _) => desk.app.pull_ease(side, to),
                        (None, Some(swing)) => desk.app.set_swing(swing.pulled_to(to), true),
                        (None, None) => Ok(()),
                    };
                    desk.check(done);
                }
            }
            Grip::LetGo | Grip::Cancelled => {
                if self.hand.take().is_some() {
                    super::end(desk, grip == Grip::LetGo);
                }
            }
        }
    }
}

impl Hand {
    /// Where the handle goes, as a part of the time and of the change. `speed` = frames in a second, when he pulls in
    /// the speed.
    fn to(&self, at: Pos2, speed: Option<f64>, steps: bool) -> [f64; 2] {
        let [first, long, from, change] = self.way;
        let [frame, value] = self.sight.place(at + self.off);
        let mut x = ((frame - first) / long).clamp(0.0, 1.0);
        let mut y = match speed {
            Some(per_second) => value / per_second * long / change,
            None => (value - from) / change,
        };
        if steps {
            [x, y] = [x, y].map(|n| (n * 20.0).round() / 20.0);
        }
        y = y.clamp(-FASTEST, FASTEST);
        match (speed, self.side) {
            (Some(_), Some(EaseSide::Leaving)) => [x.max(0.01), y * x.max(0.01)],
            (Some(_), Some(EaseSide::Arriving)) => {
                x = x.min(0.99);
                [x, 1.0 - y * (1.0 - x)]
            }
            _ => [x, y],
        }
    }
}

/// As many as he can see.
fn steps(way: &Way, wide: f64) -> u16 {
    (way.long() * wide / 3.0).clamp(12.0, 240.0) as u16
}

struct Spot {
    at: Pos2,
    /// The key it belongs to; a point of a spring has none.
    key: Option<Pos2>,
}

fn spot(picture: &Picture, scale: Scale, sight: &Sight, handle: &Handle) -> Option<Spot> {
    let way = picture.ways.get(handle.way)?;
    let [first, last] = way.frames.map(|f| f.0 as f64);
    let value = scale.value(way, handle.at[1]);
    let at = sight.at(first + way.long() * handle.at[0], value);
    let key = handle.side.map(|side| {
        let (frame, share) = if side == EaseSide::Leaving { (first, 0.0) } else { (last, 1.0) };
        sight.at(frame, if scale.speed { value } else { scale.value(way, share) })
    });
    Some(Spot { at, key })
}

fn grid(ui: &Ui, rect: Rect, sight: &Sight, speed: bool) {
    let color = tokens::border();
    for i in 0..=4 {
        let part = i as f32 / 4.0;
        let x = sight.x[0] + (sight.x[1] - sight.x[0]) * part;
        let y = sight.y[0] + (sight.y[1] - sight.y[0]) * part;
        paint::standing_line(ui.painter(), x, sight.y[0], sight.y[1], color);
        ui.painter().hline(sight.x[0]..=sight.x[1], y, hairline(color));
    }
    if speed {
        let zero = sight.at(sight.frames[0], 0.0).y;
        ui.painter().hline(rect.x_range(), zero, hairline(tokens::BORDER_CONTROL));
    }
}

fn curve(ui: &Ui, sight: &Sight, points: &[[f64; 2]], (wide, quiet): (f32, f32)) {
    let color = tokens::faded(tokens::TEXT, quiet);
    small::draw(ui.painter(), points.iter().map(|[f, v]| sight.at(*f, *v)), line(wide, color));
}

/// What the value does before, after and between them, quiet.
fn around(ui: &Ui, desk: &Desk, picture: &Picture, sight: &Sight) {
    let Some(prop) = desk.app.store.project().prop(&picture.at) else { return };
    let [first, last] = picture.ends();
    let more = (last - first) * AROUND;
    let part = |from: f64, to: f64| {
        let at = |i: i32| from + (to - from) * f64::from(i) / 40.0;
        let points: Vec<_> = (0..=40).map(at).map(|f| [f, picture.value_at(prop, f)]).collect();
        curve(ui, sight, &points, (1.5, tokens::OTHER_LINE));
    };
    part(first - more, first);
    part(last, last + more);
    for (a, b) in picture.ways.iter().zip(picture.ways.iter().skip(1)).filter(|(a, b)| a.frames[1] != b.frames[0]) {
        part(a.frames[1].0 as f64, b.frames[0].0 as f64);
    }
}

/// How far it goes past the ends, or how fast at the most.
fn tops(ui: &Ui, picture: &Picture, scale: Scale, sight: &Sight, lines: &[Vec<[f64; 2]>]) {
    if picture.is_still {
        return;
    }
    let muted = tokens::TEXT_MUTED;
    let said = |at: Pos2, up: bool, words: &str| {
        let (align, off) = if up { (Align2::CENTER_BOTTOM, -6.0) } else { (Align2::CENTER_TOP, 6.0) };
        text(ui.painter(), at + vec2(0.0, off), align, words, Type::NumberSmall, muted);
    };
    for (way, points) in picture.ways.iter().zip(lines) {
        if scale.speed {
            let fastest = points.iter().max_by(|a, b| a[1].abs().total_cmp(&b[1].abs()));
            if let Some([frame, value]) = fastest.filter(|p| p[1] != 0.0) {
                let words = format!("{}/s", numbers::shown(*value, 0));
                said(sight.at(*frame, *value), *value > 0.0, &words);
            }
            continue;
        }
        let share = |p: &[f64; 2]| (p[1] - way.from) / way.change;
        let past = |p: &[f64; 2]| (share(p) - 1.0).max(-share(p));
        let furthest = points.iter().max_by(|a, b| past(a).total_cmp(&past(b)));
        if let Some(top) = furthest.filter(|p| way.change != 0.0 && past(p) > SEEN) {
            let at = sight.at(top[0], top[1]);
            let [from, to] = way.frames.map(|f| sight.at(f.0 as f64, top[1]));
            dashes(ui.painter(), from, to, hairline(tokens::faded(muted, 0.6)));
            let is_up = (share(top) > 1.0) == (way.change > 0.0);
            // Above the point he pulls in, when that is where it is.
            let off = if matches!(way.ease, Ease::Swing(_)) { tokens::EASE_HANDLE } else { 0.0 };
            said(
                at + vec2(0.0, if is_up { -off } else { off }),
                is_up,
                &numbers::shown(top[1], if way.change.abs() < 20.0 { picture.decimals } else { 0 }),
            );
        }
    }
}

/// The keys, their values and their frames.
fn ends(ui: &Ui, picture: &Picture, rect: Rect, sight: &Sight, speed: bool) {
    let last = picture.ways.len().saturating_sub(1);
    for (i, way) in picture.ways.iter().enumerate() {
        let is_new = i == 0 || picture.ways.get(i - 1).is_some_and(|w| w.frames[1] != way.frames[0]);
        let both = [(way.frames[0], 0.0, is_new), (way.frames[1], 1.0, true)];
        for (frame, share, _) in both.into_iter().filter(|b| b.2) {
            let value = way.value(share);
            let at = sight.at(frame.0 as f64, if speed { 0.0 } else { value });
            diamond(ui.painter(), at, tokens::EASE_KEY, tokens::KEY, Stroke::NONE);
            let is_first = share == 0.0;
            if i == 0 && is_first || i == last && !is_first {
                let words = app_time::format_timecode(frame, picture.fps);
                let under = pos2(at.x, rect.bottom() - tokens::SPACE_2);
                text(ui.painter(), under, Align2::CENTER_BOTTOM, words, Type::NumberSmall, tokens::TEXT_MUTED);
            }
            if speed || picture.is_still {
                continue;
            }
            let words = numbers::shown(value, picture.decimals);
            // Out to the side, over the first and under the others: away from the curve.
            let is_last = i == last && !is_first;
            let align = if is_last { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER };
            let side = if is_last { tokens::SPACE_3 } else { -tokens::SPACE_3 };
            let off = vec2(side, if i == 0 && is_first { -tokens::SPACE_2 } else { tokens::SPACE_4 });
            text(ui.painter(), at + off, align, words, Type::NumberSmall, tokens::TEXT);
        }
    }
}

fn draw_handles(ui: &Ui, spots: &[Spot], pointer: Option<Pos2>) {
    let painter = ui.painter();
    let far = |s: &Spot| pointer.map_or(f32::MAX, |p| s.at.distance(p));
    let near = spots.iter().map(far).fold(f32::MAX, f32::min);
    for spot in spots {
        if let Some(key) = spot.key {
            painter.line_segment([key, spot.at], line(1.3, tokens::faded(tokens::TEXT, 0.7)));
        }
    }
    for spot in spots {
        let lit = far(spot) == near && near <= tokens::EASE_REACH;
        let color: Color32 = if lit { tokens::accent() } else { tokens::TEXT };
        if spot.key.is_some() {
            painter.circle_filled(spot.at, tokens::EASE_HANDLE, color);
        } else {
            painter.circle(spot.at, tokens::EASE_HANDLE + 1.0, tokens::bg(), line(2.0, color));
        }
    }
}

/// The playhead, while it is between them.
fn now(ui: &Ui, desk: &Desk, picture: &Picture, rect: Rect, sight: &Sight) {
    let Frame(frame) = desk.app.session.frame;
    let frame = frame as f64;
    let [first, last] = picture.ends();
    if frame >= first && frame <= last {
        let x = sight.at(frame, 0.0).x;
        paint::standing_line(ui.painter(), x, rect.top(), rect.bottom(), tokens::faded(tokens::accent(), 0.8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::eases::EasePart;

    const SIGHT: Sight = Sight { x: [100.0, 200.0], y: [0.0, 100.0], frames: [10.0, 30.0], values: [0.0, 50.0] };

    fn hand(side: Option<EaseSide>) -> Hand {
        Hand { side, swing: None, off: Vec2::ZERO, sight: SIGHT, way: [10.0, 20.0, 50.0, -50.0] }
    }

    #[test]
    fn a_place_on_the_screen_and_back() {
        let at = SIGHT.at(20.0, 40.0);
        assert_eq!(at, pos2(150.0, 20.0));
        assert_eq!(SIGHT.place(at).map(f64::round), [20.0, 40.0]);
    }

    #[test]
    fn a_handle_is_a_part_of_the_time_and_of_the_change_also_when_the_value_falls() {
        let to = hand(Some(EaseSide::Leaving)).to(pos2(150.0, 20.0), None, false);
        assert!((to[0] - 0.5).abs() < 1e-6 && (to[1] - 0.2).abs() < 1e-6, "{to:?}");
        assert_eq!(hand(None).to(pos2(400.0, 23.0), None, true), [1.0, 0.25], "no later than the key, and in steps");
    }

    #[test]
    fn in_the_speed_an_even_one_is_a_straight_line() {
        // 50 down in 20 frames at 25 frames a second.
        let sight = Sight { values: [-100.0, 0.0], ..SIGHT };
        let at = sight.at(16.0, -62.5);
        let to = |side| Hand { sight, ..hand(Some(side)) }.to(at, Some(25.0), false);
        let (out, into) = (to(EaseSide::Leaving), to(EaseSide::Arriving));
        assert!((out[0] - out[1]).abs() < 1e-5 && (into[0] - into[1]).abs() < 1e-5, "{out:?} {into:?}");
    }

    #[test]
    fn only_the_picked_side_of_a_way_has_a_handle() {
        assert!(super::super::has(EasePart::Whole, true) && super::super::has(EasePart::Whole, false));
        assert!(super::super::has(EasePart::Leaving, true) && !super::super::has(EasePart::Leaving, false));
    }
}
