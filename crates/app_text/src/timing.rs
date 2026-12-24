//! When an animator does its thing to which unit: how much of the change each unit has at a moment. 0 = as the text is,
//! 1 = all of the change.

use app_project::Values;
use std::f64::consts::TAU;

/// The values that go their own way in a wiggle. The numbers decide which way, so they never change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channel {
    PositionX = 0,
    PositionY = 1,
    ScaleX = 2,
    ScaleY = 3,
    Rotation = 4,
    Skew = 5,
    Opacity = 6,
    Blur = 7,
    Color = 8,
    StrokeWidth = 9,
    Tracking = 20,
    LineHeight = 21,
    Axes = 22,
}

/// The layer's time, in its own comp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Clock {
    pub frame: f64,
    pub start: f64,
    /// The first frame after it.
    pub end: f64,
    pub per_second: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ease {
    Linear,
    Out,
    In,
    Both,
    Overshoot,
    Spring,
    Bounce,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Stagger { goes_in: bool, goes_out: bool, delay: f64, duration: f64, shift: f64, ease: Ease, strength: f64 },
    Range { start: f64, end: f64, softness: f64 },
    Wave { speed: f64, length: f64, phase: f64 },
    Wiggle { speed: f64 },
}

pub(crate) struct Timing {
    kind: Kind,
    clock: Clock,
    amount: f64,
    seed: i32,
    /// Which one each unit is in the order; several may go at once.
    ranks: Vec<usize>,
    /// How many different ones there are.
    steps: usize,
}

impl Timing {
    pub(crate) fn new(values: &Values<'_>, units: usize, clock: Clock) -> Self {
        let number = |key: &str| values.number(key);
        let seed = number("seed").round() as i32;
        let ranks = ranks(&values.choice("order"), units, seed);
        let steps = ranks.iter().max().map_or(1, |r| r + 1);
        let kind = match &*values.choice("timing") {
            "range" => {
                let (a, b, shift) = (values.share("start"), values.share("end"), values.share("range_shift"));
                // At least as soft as one unit, so a unit fades in while the edge passes it.
                let softness = values.share("softness").max(1.0 / units.max(1) as f64);
                Kind::Range { start: a.min(b) + shift, end: a.max(b) + shift, softness }
            }
            "wave" => Kind::Wave {
                speed: number("speed"),
                length: number("wave_length").max(0.1),
                phase: number("phase") / 360.0,
            },
            "wiggle" => Kind::Wiggle { speed: number("speed") },
            _ => {
                let (direction, delay) = (values.choice("direction"), number("delay"));
                let is_total = &*values.choice("delay_is") == "total";
                Kind::Stagger {
                    goes_in: &*direction != "out",
                    goes_out: &*direction != "in",
                    delay: if is_total { delay / steps.saturating_sub(1).max(1) as f64 } else { delay },
                    duration: number("duration").max(1e-4),
                    shift: number("time_shift"),
                    ease: Ease::from_code(&values.choice("ease")),
                    strength: values.share("ease_strength"),
                }
            }
        };
        Self { kind, clock, amount: values.share("amount"), seed, ranks, steps }
    }

    /// Waves and wiggles swing both ways for what moves. What can only go from one to the other, as a colour, swings
    /// between the two.
    pub(crate) fn weight(&self, unit: usize, channel: Channel) -> f64 {
        let weight = self.amount * self.swing(unit, channel);
        let is_between =
            matches!(channel, Channel::Opacity | Channel::Blur | Channel::Color | Channel::StrokeWidth | Channel::Axes);
        match self.kind {
            Kind::Wave { .. } | Kind::Wiggle { .. } if is_between => f64::midpoint(weight, self.amount),
            _ => weight,
        }
    }

    fn swing(&self, unit: usize, channel: Channel) -> f64 {
        let rank = self.ranks.get(unit).copied().unwrap_or(0);
        let place = rank as f64;
        let Clock { frame, start: first, end: after, per_second } = self.clock;
        let seconds = (frame - first) / per_second;
        match self.kind {
            Kind::Range { start, end, softness } => {
                let x = (place + 0.5) / self.steps as f64;
                let edge = |at: f64| at * (1.0 + softness) - softness / 2.0;
                let inside = |away: f64| (away / softness + 0.5).clamp(0.0, 1.0);
                inside(x - edge(start)).min(inside(edge(end) - x))
            }
            Kind::Wave { speed, length, phase } => (TAU * (seconds * speed - place / length + phase)).sin(),
            Kind::Wiggle { speed } => {
                let away = hash(rank as i32, self.seed.wrapping_add(3)) * 10.0;
                let which = (rank as i32).wrapping_mul(7).wrapping_add(channel as i32);
                noise(which, seconds * speed + away, self.seed)
            }
            Kind::Stagger { goes_in, goes_out, delay, duration, shift, ease, strength } => {
                let moved = |t: f64| ease.at(t, strength);
                let on_way_in = match goes_in {
                    true => 1.0 - moved((frame - first - shift - place * delay) / duration),
                    false => 0.0,
                };
                // The last unit is all gone on the layer's last frame.
                let all = (self.steps - 1) as f64 * delay + duration;
                let left = after - 1.0 - all - shift;
                let on_way_out = match goes_out {
                    true => 1.0 - moved(1.0 - ((frame - left - place * delay) / duration).clamp(0.0, 1.0)),
                    false => 0.0,
                };
                if on_way_out.abs() > on_way_in.abs() { on_way_out } else { on_way_in }
            }
        }
    }
}

fn ranks(order: &str, count: usize, seed: i32) -> Vec<usize> {
    // Twice the distance from the middle, so an even number has two in the middle.
    let away = |i: usize| (2 * i).abs_diff(count.saturating_sub(1)) / 2;
    let furthest = count.saturating_sub(1) / 2;
    let mut ranks: Vec<usize> = match order {
        "backward" => (0..count).rev().collect(),
        "center" => (0..count).map(away).collect(),
        "edges" => (0..count).map(|i| furthest - away(i).min(furthest)).collect(),
        _ => (0..count).collect(),
    };
    if order == "random" {
        for i in (1..count).rev() {
            let other = (hash(i as i32, seed.wrapping_add(11)) * (i + 1) as f64) as usize;
            ranks.swap(i, other.min(i));
        }
    }
    ranks
}

/// 0..1, always the same for the same numbers: a project looks the same on every computer and in every version.
fn hash(a: i32, b: i32) -> f64 {
    let mixed = (a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263)) as u32;
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    f64::from(mixed ^ (mixed >> 16)) / 4_294_967_296.0
}

/// A smooth line through random heights, one for every whole `t`. -1..1.
fn noise(which: i32, t: f64, seed: i32) -> f64 {
    let (whole, part) = (t.floor(), t - t.floor());
    let smooth = part * part * (3.0 - 2.0 * part);
    let row = which.wrapping_mul(131).wrapping_add(seed.wrapping_mul(7919));
    let height = |step: f64| hash(row, (whole + step) as i32) * 2.0 - 1.0;
    height(0.0) + (height(1.0) - height(0.0)) * smooth
}

impl Ease {
    fn from_code(code: &str) -> Self {
        match code {
            "linear" => Self::Linear,
            "in" => Self::In,
            "both" => Self::Both,
            "overshoot" => Self::Overshoot,
            "spring" => Self::Spring,
            "bounce" => Self::Bounce,
            _ => Self::Out,
        }
    }

    /// `strength` 0 is the calmest: a straight line for `Out`, `In` and `Both`. 1 is as much as it gets.
    fn at(self, t: f64, strength: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        let power = 1.0 + strength * 4.0;
        match self {
            Self::Linear => t,
            Self::Out => 1.0 - (1.0 - t).powf(power),
            Self::In => t.powf(power),
            Self::Both if t < 0.5 => 0.5 * (2.0 * t).powf(power),
            Self::Both => 1.0 - 0.5 * (2.0 - 2.0 * t).powf(power),
            Self::Overshoot => {
                let far = strength * 3.4;
                1.0 + (far + 1.0) * (t - 1.0).powi(3) + far * (t - 1.0).powi(2)
            }
            Self::Spring => 1.0 - (-5.0 * t).exp() * ((1.0 + strength * 3.0) * TAU * t).cos() * (1.0 - t),
            Self::Bounce => 1.0 - (1.0 - bounce(t)) * (strength * 2.0).min(1.0),
        }
    }
}

/// A ball that falls and jumps three times, each time lower.
fn bounce(t: f64) -> f64 {
    const FALL: f64 = 7.5625;
    const JUMPS: [(f64, f64, f64); 4] =
        [(1.0, 0.0, 0.0), (2.0, 1.5, 0.75), (2.5, 2.25, 0.9375), (f64::INFINITY, 2.625, 0.984_375)];
    let x = t * 2.75;
    let jump = JUMPS.iter().find(|(until, ..)| x < *until);
    jump.map_or(1.0, |(_, middle, height)| FALL * ((x - middle) / 2.75).powi(2) + height)
}
