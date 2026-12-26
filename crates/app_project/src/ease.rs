//! How a value goes from one key to the next, as a shape: 0 to 1 of the time, 0 to 1 of the change. So it stays the same
//! whatever the keys are moved to or changed to, and can be used on any value.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    /// The two handles of a curve: x1, y1, x2, y2. The time is within 0..1; the value may shoot past.
    Curve([f64; 4]),
    Swing(Swing),
    /// Stays on the first value until the next key.
    Hold,
}

/// Goes on by itself after it has arrived, and stands exactly on the next value at the end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swing {
    pub kind: SwingKind,
    /// A spring: how far past the first swing goes. A bounce: how high the first jump is. Each next one is as much smaller.
    pub size: f64,
    /// How many swings or jumps.
    pub times: u8,
    /// It happens on the way out of the first key and not on the way in to the next.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwingKind {
    Spring,
    Bounce,
}

/// So alike that he sees no difference.
const ALIKE: f64 = 0.0051;
/// A curve that stands straight up has no speed to speak of.
const FASTEST: f64 = 50.0;

impl Ease {
    pub const LINEAR: Self = Self::Curve([1.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0]);

    /// How much of the change is done when `time` of the time has gone.
    pub fn at(&self, time: f64) -> f64 {
        match self {
            _ if time <= 0.0 => 0.0,
            _ if time >= 1.0 => 1.0,
            Self::Curve([x1, y1, x2, y2]) => bezier(*y1, *y2, solve(*x1, *x2, time)),
            Self::Swing(swing) => swing.at(time),
            Self::Hold => 0.0,
        }
    }

    /// How fast it goes, where 1 = the even speed of a straight line.
    pub fn speed(&self, time: f64) -> f64 {
        match self {
            Self::Curve([x1, y1, x2, y2]) => {
                let t = solve(*x1, *x2, time.clamp(0.0, 1.0));
                let (across, up) = (slope(*x1, *x2, t), slope(*y1, *y2, t));
                match () {
                    () if across > 1e-4 => (up / across).clamp(-FASTEST, FASTEST),
                    () if up.abs() < 1e-3 => 0.0,
                    () => FASTEST.copysign(up),
                }
            }
            Self::Swing(_) => {
                let (from, to) = ((time - 0.002).max(0.0), (time + 0.002).min(1.0));
                if to > from { (self.at(to) - self.at(from)) / (to - from) } else { 0.0 }
            }
            Self::Hold => 0.0,
        }
    }

    /// The same movement seen backwards: what was slow at the end is slow at the start.
    #[must_use]
    pub fn reversed(&self) -> Self {
        match *self {
            Self::Curve([x1, y1, x2, y2]) => Self::Curve([1.0 - x2, 1.0 - y2, 1.0 - x1, 1.0 - y1]),
            Self::Swing(swing) => Self::Swing(Swing { reversed: !swing.reversed, ..swing }),
            Self::Hold => Self::Hold,
        }
    }

    /// Those of the curve; the others have none of their own.
    pub(crate) fn handles(&self) -> [f64; 4] {
        match (self, Self::LINEAR) {
            (&Self::Curve(p), _) | (_, Self::Curve(p)) => p,
            _ => [0.0, 0.0, 1.0, 1.0],
        }
    }

    pub fn is_linear(&self) -> bool {
        matches!(self, Self::Curve([x1, y1, x2, y2]) if (x1 - y1).abs() < 1e-9 && (x2 - y2).abs() < 1e-9)
    }

    /// He sees no difference between them.
    pub fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Curve(a), Self::Curve(b)) => {
                (self.is_linear() && other.is_linear()) || a.iter().zip(b).all(|(a, b)| (a - b).abs() < ALIKE)
            }
            (Self::Swing(a), Self::Swing(b)) => {
                let same = |s: &Swing| (s.kind, s.times, s.reversed);
                same(a) == same(b) && (a.size - b.size).abs() < ALIKE
            }
            (Self::Hold, Self::Hold) => true,
            _ => false,
        }
    }

    pub fn is_sound(&self) -> bool {
        match self {
            Self::Curve(p) => p.iter().all(|n| n.is_finite()) && [p[0], p[2]].iter().all(|x| (0.0..=1.0).contains(x)),
            Self::Swing(swing) => swing.is_sound(),
            Self::Hold => true,
        }
    }
}

impl SwingKind {
    /// The least and the most of `Swing::size`.
    pub fn sizes(self) -> (f64, f64) {
        match self {
            Self::Spring => (0.01, 0.95),
            Self::Bounce => (0.01, 0.9),
        }
    }
}

impl Swing {
    pub const MOST_TIMES: u8 = 8;

    /// What he gets when he asks for one.
    pub fn new(kind: SwingKind) -> Self {
        let times = if kind == SwingKind::Spring { 4 } else { 3 };
        Self { kind, size: 0.3, times, reversed: false }
    }

    pub fn is_sound(&self) -> bool {
        let (least, most) = self.kind.sizes();
        (least..=most).contains(&self.size) && (1..=Self::MOST_TIMES).contains(&self.times)
    }

    pub fn at(&self, time: f64) -> f64 {
        if self.reversed { 1.0 - self.forward(1.0 - time) } else { self.forward(time) }
    }

    fn forward(&self, time: f64) -> f64 {
        match self.kind {
            _ if time <= 0.0 => 0.0,
            _ if time >= 1.0 => 1.0,
            SwingKind::Spring => {
                let (damping, turn) = self.spring();
                let angle = turn * time;
                1.0 - (-damping * angle).exp() * (angle.cos() + damping * angle.sin())
            }
            SwingKind::Bounce => self.bounce(time),
        }
    }

    /// How quickly it dies out, and how far it turns: just so far that it stands on 1 at the end.
    fn spring(&self) -> (f64, f64) {
        let damping = -self.size.max(0.001).ln() / PI;
        (damping, (f64::from(self.times) + 1.0) * PI - (1.0 / damping).atan())
    }

    /// Falls for a time of 1, then each jump lasts as long as its height asks for.
    fn bounce(&self, time: f64) -> f64 {
        let mut left = time * self.lasts();
        if left < 1.0 {
            return left * left;
        }
        left -= 1.0;
        for jump in 1..=i32::from(self.times) {
            let height = self.size.powi(jump);
            let long = 2.0 * height.sqrt();
            if left < long {
                let from_top = left / long * 2.0 - 1.0;
                return 1.0 - height * (1.0 - from_top * from_top);
            }
            left -= long;
        }
        1.0
    }

    fn lasts(&self) -> f64 {
        1.0 + (1..=i32::from(self.times)).map(|jump| 2.0 * self.size.powi(jump).sqrt()).sum::<f64>()
    }

    /// The one point he takes hold of: the top of the first swing or jump.
    pub fn knob(&self) -> [f64; 2] {
        let [x, y] = match self.kind {
            SwingKind::Spring => [PI / self.spring().1, 1.0 + self.size],
            SwingKind::Bounce => [(1.0 + self.size.sqrt()) / self.lasts(), 1.0 - self.size],
        };
        if self.reversed { [1.0 - x, 1.0 - y] } else { [x, y] }
    }

    /// The one with its knob as near to this place as it can come.
    #[must_use]
    pub fn pulled_to(&self, [x, y]: [f64; 2]) -> Self {
        let [x, y] = if self.reversed { [1.0 - x, 1.0 - y] } else { [x, y] };
        let (least, most) = self.kind.sizes();
        let size = if self.kind == SwingKind::Spring { y - 1.0 } else { 1.0 - y };
        let size = (size.clamp(least, most) * 1000.0).round() / 1000.0;
        let away = |times: u8| (Self { size, times, reversed: false, ..*self }.knob()[0] - x).abs();
        let times = (1..=Self::MOST_TIMES).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(self.times);
        Self { size, times, ..*self }
    }
}

/// From 0 to 1 by way of `a` and `b`.
fn bezier(a: f64, b: f64, t: f64) -> f64 {
    let s = 1.0 - t;
    3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t
}

fn slope(a: f64, b: f64, t: f64) -> f64 {
    let s = 1.0 - t;
    3.0 * s * s * a + 6.0 * s * t * (b - a) + 3.0 * t * t * (1.0 - b)
}

/// Where on the curve the time is `x`. Time only goes forward (handles stay inside 0..1), so halving always finds it.
fn solve(x1: f64, x2: f64, x: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = f64::midpoint(low, high);
        if bezier(x1, x2, middle) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    f64::midpoint(low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Ease> {
        let mut out = vec![Ease::LINEAR, Ease::Curve([0.33, 0.0, 0.67, 1.0]), Ease::Curve([0.5, 0.0, 0.2, 1.45])];
        for kind in [SwingKind::Spring, SwingKind::Bounce] {
            for (size, times) in [(0.01, 1), (0.3, 4), (0.9, 8)] {
                out.push(Ease::Swing(Swing { kind, size, times, reversed: false }));
            }
        }
        out.extend(out.clone().iter().map(Ease::reversed));
        out
    }

    #[test]
    fn every_ease_starts_at_nothing_and_lands_on_the_key() {
        for ease in all() {
            assert!(ease.is_sound());
            assert!(ease.at(1e-7).abs() < 1e-3 && (ease.at(1.0 - 1e-7) - 1.0).abs() < 1e-3, "{ease:?}");
            assert_eq!([ease.at(-1.0), ease.at(0.0), ease.at(1.0), ease.at(2.0)], [0.0, 0.0, 1.0, 1.0]);
        }
        assert_eq!([Ease::Hold.at(0.99), Ease::Hold.at(1.0)], [0.0, 1.0]);
    }

    #[test]
    fn backwards_is_the_same_movement_from_the_other_end() {
        for ease in all() {
            for x in [0.1, 0.35, 0.8] {
                assert!((ease.reversed().at(x) - (1.0 - ease.at(1.0 - x))).abs() < 1e-6, "{ease:?} {x}");
            }
            assert!(ease.reversed().reversed().is_like(&ease));
        }
    }

    #[test]
    fn the_knob_is_on_the_line_and_comes_back_when_pulled() {
        for kind in [SwingKind::Spring, SwingKind::Bounce] {
            for reversed in [false, true] {
                let swing = Swing { reversed, ..Swing::new(kind) };
                let [x, y] = swing.knob();
                assert!((swing.at(x) - y).abs() < 1e-9 && swing.at(x + 0.01) != y);
                assert_eq!(swing.pulled_to([x, y]), swing);
                assert!(swing.pulled_to([9.0, -9.0]).is_sound() && swing.pulled_to([-9.0, 9.0]).is_sound());
            }
        }
    }

    #[test]
    fn the_speed_is_that_of_the_line() {
        for ease in all() {
            for x in [0.13, 0.42, 0.77] {
                let steep = (ease.at(x + 1e-3) - ease.at(x - 1e-3)) / 2e-3;
                assert!((ease.speed(x) - steep).abs() < 0.25 + steep.abs() * 0.05, "{ease:?} {x}: {steep}");
            }
        }
        assert!((Ease::LINEAR.speed(0.0) - 1.0).abs() < 1e-9);
    }
}
