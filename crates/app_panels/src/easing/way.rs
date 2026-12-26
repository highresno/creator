//! What the easing panel shows: the ways between the picked keys of one value, and how one number goes along them.

use app_commands::App;
use app_commands::eases::{EasePart, Stretch};
use app_project::{Address, Ease, KeyId, Prop};
use app_time::{Fps, Frame};

/// From one key to the next.
pub struct Way {
    pub part: EasePart,
    pub frames: [Frame; 2],
    pub ease: Ease,
    /// How the other number of a pair goes, when it goes another way.
    pub other: Option<Ease>,
    pub from: f64,
    pub change: f64,
}

pub struct Picture {
    pub at: Address,
    pub number: usize,
    pub ways: Vec<Way>,
    /// Nothing changes on any of them: the curve is drawn as if something did, and no numbers are said.
    pub is_still: bool,
    pub decimals: u8,
    pub fps: Fps,
}

impl Way {
    pub fn long(&self) -> f64 {
        ((self.frames[1] - self.frames[0]).0 as f64).max(1.0)
    }

    pub fn value(&self, share: f64) -> f64 {
        self.from + self.change * share
    }
}

impl Picture {
    pub fn ends(&self) -> [f64; 2] {
        let first = self.ways.first().map_or(0, |w| w.frames[0].0);
        let last = self.ways.last().map_or(1, |w| w.frames[1].0);
        [first as f64, last as f64]
    }

    /// The one he looks at: that of the way, or put together from the two sides of a key.
    pub fn ease(&self) -> (Ease, [bool; 2]) {
        let of = |leaving| self.ways.iter().find(|w| super::has(w.part, leaving));
        let sides = [of(true).is_some(), of(false).is_some()];
        let ease = match (of(true), of(false)) {
            (Some(out), Some(into)) => match (out.ease, into.ease) {
                (Ease::Curve([x1, y1, ..]), Ease::Curve([.., x2, y2])) => Ease::Curve([x1, y1, x2, y2]),
                (Ease::Curve(_), other) | (other, _) => other,
            },
            (one, other) => one.or(other).map_or(Ease::LINEAR, |w| w.ease),
        };
        (ease, sides)
    }

    /// Where the value is on this frame, also before and after what he has picked.
    pub fn value_at(&self, prop: &Prop, frame: f64) -> f64 {
        let number = |key: &app_project::Key| key.value.numbers().get(self.number).copied().unwrap_or(0.0);
        let after = prop.keys.iter().position(|k| k.frame.0 as f64 > frame).unwrap_or(prop.keys.len());
        let (before, after) = (after.checked_sub(1).and_then(|i| prop.keys.get(i)), prop.keys.get(after));
        match (before, after) {
            (Some(a), Some(b)) => {
                let ease = prop.ease(a.id, self.number).unwrap_or(Ease::LINEAR);
                let time = (frame - a.frame.0 as f64) / ((b.frame - a.frame).0 as f64).max(1.0);
                number(a) + (number(b) - number(a)) * ease.at(time)
            }
            (one, other) => one.or(other).map_or(0.0, number),
        }
    }
}

/// `None` = nothing with an easing is picked.
pub fn look(app: &App) -> Option<Picture> {
    let all = app.eased();
    let at = app.eased_value(&all)?;
    let (project, comp) = (app.store.project(), app.comp()?);
    let prop = project.prop(&at)?;
    let mut mine: Vec<&Stretch> = all.iter().filter(|s| s.at == at).collect();
    let main = *mine.first()?;
    if main.part != EasePart::Whole {
        // One key: the way to it, and the one from it.
        mine.retain(|s| s.from == main.from || (main.part == EasePart::Arriving && s.from == main.to));
    }
    let number = app.eased_number(main);
    let ways: Vec<_> = mine.iter().filter_map(|s| way(prop, s, number)).collect();
    let is_still = ways.iter().all(|w| w.change == 0.0);
    let ways = ways.into_iter().map(|w| Way { change: if is_still { 1.0 } else { w.change }, ..w }).collect();
    let decimals = project.spec(&at).map_or(1, |s| s.decimals);
    Some(Picture { at, number, ways, is_still, decimals, fps: comp.fps })
}

fn way(prop: &Prop, stretch: &Stretch, number: usize) -> Option<Way> {
    let eases = stretch.eases(prop);
    let ease = *eases.get(number).or(eases.first())?;
    let of = |key: KeyId| prop.key(key).map(|k| k.value.numbers());
    let (from, to) = (of(stretch.from)?, of(stretch.to)?);
    let pair = |i: usize| Some((*from.get(i)?, *to.get(i)?));
    let other = (eases.len() == 2).then(|| 1 - number.min(1)).filter(|i| pair(*i).is_some_and(|(a, b)| a != b));
    let other = other.and_then(|i| eases.get(i).copied()).filter(|o| !o.is_like(&ease));
    let (a, b) = pair(number).unwrap_or((0.0, 0.0));
    Some(Way { part: stretch.part, frames: stretch.frames, ease, other, from: a, change: b - a })
}
