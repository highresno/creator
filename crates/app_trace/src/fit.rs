//! From many places that were found again, to one movement of a surface.

use app_geom::{Mat3, Point};

/// How a surface may move, the simplest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Motion {
    /// Only from one place to another.
    Place,
    /// It turns and comes closer too.
    Turn,
    /// It leans and stretches too.
    Skew,
    /// All that a flat thing in a room can do.
    Perspective,
}

impl Motion {
    pub const ALL: [Self; 4] = [Self::Place, Self::Turn, Self::Skew, Self::Perspective];

    /// So many places it takes to know it.
    pub fn needs(self) -> usize {
        self as usize + 1
    }

    fn numbers(self) -> usize {
        self.needs() * 2
    }

    /// The most that can be known from so many places.
    pub fn most_for(places: usize) -> Self {
        Self::ALL.into_iter().rev().find(|m| m.needs() <= places).unwrap_or(Self::Place)
    }
}

/// Something that was seen in one place, and is seen in another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Match {
    pub from: Point,
    pub to: Point,
    /// How much it counts.
    pub weight: f64,
}

impl Match {
    fn off(&self, by: &Mat3) -> f64 {
        let ([x, y], [u, v]) = (by.point(self.from), self.to);
        (x - u).hypot(y - v)
    }
}

/// The movement nearest to all of them. `None` = they do not say enough.
pub fn nearest(motion: Motion, matches: &[Match]) -> Option<Mat3> {
    if matches.len() < motion.needs() {
        return None;
    }
    if motion == Motion::Place {
        let all: f64 = matches.iter().map(|m| m.weight).sum();
        let mean = |by: fn(&Match) -> f64| matches.iter().map(|m| by(m) * m.weight).sum::<f64>() / all;
        let by = [mean(|m| m.to[0] - m.from[0]), mean(|m| m.to[1] - m.from[1])];
        return by.iter().all(|n| n.is_finite()).then(|| Mat3::moved(by));
    }
    let (from, to) = (Frame::around(matches, |m| m.from), Frame::around(matches, |m| m.to));
    let (into, there, back) = (from.to_unit(), to.to_unit(), to.out_of_it());
    let mut sums = Sums::default();
    for m in matches {
        let ([x, y], [u, v]) = (into.point(m.from), there.point(m.to));
        let lines: [&[f64]; 2] = match motion {
            Motion::Place | Motion::Turn => [&[x, -y, 1.0, 0.0], &[y, x, 0.0, 1.0]],
            Motion::Skew => [&[x, y, 1.0, 0.0, 0.0, 0.0], &[0.0, 0.0, 0.0, x, y, 1.0]],
            Motion::Perspective => {
                [&[x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], &[0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y]]
            }
        };
        lines.into_iter().zip([u, v]).for_each(|(line, value)| sums.add(line, value, m.weight));
    }
    let n = sums.solved(motion.numbers())?;
    let rows = match (motion, n.as_slice()) {
        (Motion::Turn, [a, b, x, y, ..]) => [[*a, -*b, *x], [*b, *a, *y], [0.0, 0.0, 1.0]],
        (Motion::Skew, [a, b, c, d, e, f, ..]) => [[*a, *b, *c], [*d, *e, *f], [0.0, 0.0, 1.0]],
        (Motion::Perspective, [a, b, c, d, e, f, g, h]) => [[*a, *b, *c], [*d, *e, *f], [*g, *h, 1.0]],
        _ => return None,
    };
    let whole = one(back.after(&Mat3(rows)).after(&into));
    whole.0.iter().flatten().all(|n| n.is_finite()).then_some(whole)
}

/// The same matrix written so that its last number is 1.
pub fn one(matrix: Mat3) -> Mat3 {
    let [_, _, [_, _, last]] = matrix.0;
    if last.abs() < 1e-12 { matrix } else { Mat3(matrix.0.map(|row| row.map(|n| n / last))) }
}

/// The matrix that takes four corners to four others.
pub fn between(from: [Point; 4], to: [Point; 4]) -> Option<Mat3> {
    let pairs: Vec<_> = from.into_iter().zip(to).map(|(from, to)| Match { from, to, weight: 1.0 }).collect();
    nearest(Motion::Perspective, &pairs)
}

/// What is found when some of them are wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Agreed {
    pub by: Mat3,
    pub motion: Motion,
    /// Which of them agree.
    pub fits: Vec<bool>,
}

const ROUNDS: usize = 160;

/// How freely it may be taken to move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    /// It moves this freely at least.
    pub at_least: Motion,
    /// Neighbours see nearly the same: so many of them count as one.
    pub alike: f64,
}

/// The movement most of them agree on. `off` = so far from it one may be and still agree. With a `choice` it is the
/// simplest that explains what is seen, else exactly `motion`.
pub fn agreed(matches: &[Match], off: f64, motion: Motion, choice: Option<Choice>) -> Option<Agreed> {
    let most = motion.min(Motion::most_for(matches.len()));
    let mut fits = consensus(matches, off, most)?;
    let mut by = Mat3::IDENTITY;
    for _ in 0..3 {
        by = nearest(most, &chosen(matches, &fits))?;
        fits = matches.iter().map(|m| m.off(&by) <= off).collect();
    }
    let good = chosen(matches, &fits);
    if good.len() < most.needs() {
        return None;
    }
    let Some(choice) = choice else { return Some(Agreed { by, motion: most, fits }) };
    let free = simplest(&good, most, by, choice);
    let (motion, by) = free.unwrap_or((most, by));
    Some(Agreed { by, motion, fits })
}

fn chosen(matches: &[Match], fits: &[bool]) -> Vec<Match> {
    matches.iter().zip(fits).filter(|(_, fits)| **fits).map(|(m, _)| *m).collect()
}

/// How sure a place is at best, in pixels.
const SHARPEST: f64 = 0.04;
/// What one more number must explain to be worth having.
const PRICE: f64 = 4.0;

fn simplest(good: &[Match], most: Motion, full: Mat3, choice: Choice) -> Option<(Motion, Mat3)> {
    let rest = |by: &Mat3| good.iter().map(|m| m.weight.min(1.0) * m.off(by).powi(2)).sum::<f64>();
    let left = (good.len() * 2).saturating_sub(most.numbers()).max(1) as f64;
    let spread = (rest(&full) / left).max(SHARPEST * SHARPEST);
    let simple = Motion::ALL.into_iter().filter(|m| *m >= choice.at_least && *m < most);
    simple.into_iter().find_map(|motion| {
        let by = nearest(motion, good)?;
        let gain = (rest(&by) - rest(&full)) / spread / choice.alike;
        (gain < PRICE * (most.numbers() - motion.numbers()) as f64).then_some((motion, by))
    })
}

/// Tries small handfuls and keeps the one most others agree with. The same handfuls each time, so the same film gives
/// the same answer.
fn consensus(matches: &[Match], off: f64, motion: Motion) -> Option<Vec<bool>> {
    let needs = motion.needs();
    if matches.len() < needs {
        return None;
    }
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut best: Option<(f64, Vec<bool>)> = None;
    for _ in 0..ROUNDS {
        let mut few = Vec::with_capacity(needs);
        while few.len() < needs {
            let one = dice.below(matches.len());
            if !few.contains(&one) {
                few.push(one);
            }
        }
        let few: Vec<_> = few.into_iter().filter_map(|i| matches.get(i).copied()).collect();
        let Some(by) = nearest(motion, &few) else { continue };
        let fits: Vec<_> = matches.iter().map(|m| m.off(&by) <= off).collect();
        let score = matches.iter().zip(&fits).filter(|(_, f)| **f).map(|(m, _)| m.weight).sum();
        if best.as_ref().is_none_or(|(most, _)| score > *most) {
            best = Some((score, fits));
        }
    }
    best.map(|(_, fits)| fits).filter(|fits| fits.iter().filter(|f| **f).count() >= needs)
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, all: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % all.max(1) as u64) as usize
    }
}

/// Numbers near 1 around their middle, or the sums below lose their last figures.
struct Frame {
    middle: Point,
    scale: f64,
}

impl Frame {
    fn around(matches: &[Match], side: impl Fn(&Match) -> Point) -> Self {
        let all = matches.len().max(1) as f64;
        let [x, y] = matches.iter().map(&side).fold([0.0; 2], |[x, y], [u, v]| [x + u, y + v]);
        let middle = [x / all, y / all];
        let far = |[u, v]: Point| (u - middle[0]).hypot(v - middle[1]);
        let scale = matches.iter().map(|m| far(side(m))).sum::<f64>() / all;
        Self { middle, scale: scale.max(1e-9) }
    }

    fn to_unit(&self) -> Mat3 {
        Mat3::scaled([1.0 / self.scale; 2]).after(&Mat3::moved(self.middle.map(|n| -n)))
    }

    fn out_of_it(&self) -> Mat3 {
        Mat3::moved(self.middle).after(&Mat3::scaled([self.scale; 2]))
    }
}

/// Least squares, summed up line by line.
#[derive(Default)]
struct Sums([[f64; 9]; 8]);

impl Sums {
    fn add(&mut self, line: &[f64], value: f64, weight: f64) {
        for (a, row) in line.iter().zip(&mut self.0) {
            for (to, b) in row.iter_mut().zip(line) {
                *to += a * b * weight;
            }
            if let Some(last) = row.last_mut() {
                *last += a * value * weight;
            }
        }
    }

    /// With the largest number of each column first, so nothing is divided by next to nothing.
    fn solved(self, many: usize) -> Option<Vec<f64>> {
        let mut rows = self.0;
        let rows = rows.get_mut(..many)?;
        let at = |row: &[f64; 9], column: usize| row.get(column).copied().unwrap_or_default();
        for column in 0..many {
            let below = rows.iter().enumerate().skip(column);
            let (top, _) = below.max_by(|a, b| at(a.1, column).abs().total_cmp(&at(b.1, column).abs()))?;
            rows.swap(column, top);
            let own = *rows.get(column)?;
            let first = at(&own, column);
            if first.abs() < 1e-12 {
                return None;
            }
            for (_, row) in rows.iter_mut().enumerate().filter(|(i, _)| *i != column) {
                let share = at(row, column) / first;
                row.iter_mut().zip(own).for_each(|(n, o)| *n -= share * o);
            }
        }
        Some(rows.iter().enumerate().map(|(i, row)| at(row, 8) / at(row, i)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spread(by: &Mat3, rough: f64) -> Vec<Match> {
        let mut dice = Dice(77);
        let mut off = move || (dice.below(2001) as f64 / 1000.0 - 1.0) * rough;
        let places = (0..12).flat_map(|x| (0..8).map(move |y| [x as f64 * 40.0, y as f64 * 35.0]));
        let there = |from: Point| {
            let [x, y] = by.point(from);
            Match { from, to: [x + off(), y + off()], weight: 1.0 }
        };
        places.map(there).collect()
    }

    fn worst(a: &Mat3, b: &Mat3) -> f64 {
        let corners = |m: &Mat3| m.corners([440.0, 245.0]);
        corners(a).into_iter().zip(corners(b)).map(|([x, y], [u, v])| (x - u).hypot(y - v)).fold(0.0, f64::max)
    }

    #[test]
    fn each_kind_of_movement_is_found_again() {
        let place = Mat3::moved([12.0, -7.0]);
        let turn = place.after(&Mat3::rotated(9.0)).after(&Mat3::scaled([1.2; 2]));
        let skew = turn.after(&Mat3([[1.0, 0.2, 0.0], [0.0, 1.1, 0.0], [0.0, 0.0, 1.0]]));
        let room = skew.after(&Mat3([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2e-4, -3e-4, 1.0]]));
        for (motion, by) in Motion::ALL.into_iter().zip([place, turn, skew, room]) {
            let found = nearest(motion, &spread(&by, 0.0)).unwrap();
            assert!(worst(&found, &by) < 1e-6, "{motion:?}");
            // Free to choose, it takes no more than it needs.
            let free = agreed(
                &spread(&by, 0.1),
                1.5,
                Motion::Perspective,
                Some(Choice { at_least: Motion::Place, alike: 1.0 }),
            )
            .unwrap();
            assert_eq!(free.motion, motion);
            assert!(worst(&free.by, &by) < 0.2, "{motion:?} {}", worst(&free.by, &by));
        }
    }

    #[test]
    fn those_that_went_with_something_else_are_left_out() {
        let by = Mat3::moved([3.0, 4.0]).after(&Mat3::rotated(2.0));
        let mut matches = spread(&by, 0.05);
        matches.iter_mut().step_by(3).for_each(|m| m.to[0] += 25.0);
        let found = agreed(&matches, 1.5, Motion::Perspective, None).unwrap();
        assert!(worst(&found.by, &by) < 0.2);
        assert_eq!(found.fits.iter().filter(|f| !**f).count(), 32);
        assert!(agreed(&[], 1.5, Motion::Place, None).is_none());
    }
}
