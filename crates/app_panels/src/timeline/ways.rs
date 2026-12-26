//! The shape of the easing between the keys of a value, on its row: up, then down, so that they hang together, and
//! always as high as the row allows. Standing still is flat. How far the value really goes is seen in the easing panel.

use super::sight::Sight;
use crate::easing::small::{self, line};
use app_commands::eases::{furthest, has_a_way};
use app_project::{Ease, Key, KeyId, Prop};
use app_ui_kit::{Rect, Ui, pos2, tokens};
use std::collections::BTreeSet;

/// Over and under the curve on its row.
const INSET: f32 = 5.0;

struct Way {
    from: KeyId,
    /// Of the two keys, on the screen.
    x: [f32; 2],
    /// Where it begins, and which way it goes: 1 up, -1 down, 0 stays.
    begins: f64,
    goes: f64,
    ease: Ease,
}

/// The ways of one value, and the heights of its keys.
pub struct Ways {
    ways: Vec<Way>,
    heights: Vec<f64>,
    reach: [f64; 2],
}

impl Ways {
    /// `None` = nothing can be between its keys, or something else than its keys says what it is.
    pub fn of(sight: &Sight, prop: &Prop) -> Option<Self> {
        let has_code = prop.expression.as_ref().is_some_and(|e| e.enabled);
        if has_code || prop.keys.len() < 2 || !has_a_way(&prop.base) {
            return None;
        }
        let (mut ways, mut heights) = (Vec::new(), vec![0.0]);
        let mut height = 0.0;
        for (a, b) in prop.keys.iter().zip(prop.keys.iter().skip(1)) {
            let goes = match (a.value == b.value, height > 0.0) {
                (true, _) => 0.0,
                (_, true) => -1.0,
                _ => 1.0,
            };
            let ease = prop.ease(a.id, furthest(prop, a.id, b.id)).unwrap_or(Ease::LINEAR);
            ways.push(Way { from: a.id, x: [sight.at(a.frame), sight.at(b.frame)], begins: height, goes, ease });
            height += goes;
            heights.push(height);
        }
        let reach = ways.iter().fold([0.0, 1.0], |[lo, hi]: [f64; 2], way| {
            let [least, most] = way.reach();
            [lo.min(least), hi.max(most)]
        });
        Some(Self { ways, heights, reach })
    }

    fn y(&self, strip: Rect, height: f64) -> f32 {
        let [lo, hi] = self.reach;
        let room = strip.shrink2(app_ui_kit::vec2(0.0, INSET));
        room.top() + room.height() * ((hi - height) / (hi - lo)) as f32
    }

    /// How high key number `n` stands.
    fn key(&self, strip: Rect, n: usize) -> Option<f32> {
        self.heights.get(n).map(|height| self.y(strip, *height))
    }

    /// The same when there may be no ways: then the keys stand in the middle of their row.
    pub fn stand(ways: Option<&Self>, strip: Rect, n: usize) -> f32 {
        ways.and_then(|w| w.key(strip, n)).unwrap_or(strip.center().y)
    }

    /// `lit` = those the easing panel works on, and the one he is about to take from.
    pub fn draw(&self, ui: &Ui, strip: Rect, lit: &BTreeSet<KeyId>) {
        let seen = strip.intersect(ui.clip_rect()).x_range();
        for way in self.ways.iter().filter(|w| w.x[1] >= seen.min && w.x[0] <= seen.max) {
            let wide = way.x[1] - way.x[0];
            let steps = (wide / tokens::CURVE_STEP).clamp(2.0, 120.0) as u16;
            let place =
                |[t, share]: [f64; 2]| pos2(way.x[0] + wide * t as f32, self.y(strip, way.begins + way.goes * share));
            let points = small::points(way.ease, steps).into_iter().map(place);
            let stroke = if lit.contains(&way.from) {
                line(2.0, tokens::accent())
            } else {
                line(1.5, tokens::faded(tokens::TEXT_MUTED, 0.7))
            };
            small::draw(ui.painter(), points, stroke);
        }
    }
}

impl Way {
    /// How far down and up it goes on the row.
    fn reach(&self) -> [f64; 2] {
        let stays_between = match self.ease {
            Ease::Curve([_, y1, _, y2]) => (0.0..=1.0).contains(&y1) && (0.0..=1.0).contains(&y2),
            _ => false,
        };
        if stays_between || self.goes == 0.0 || self.ease == Ease::Hold {
            return [0.0, 1.0];
        }
        let points: Vec<_> = small::points(self.ease, 40);
        let [lo, hi] = small::reach(&points);
        let ends = [self.begins + self.goes * lo, self.begins + self.goes * hi];
        [ends[0].min(ends[1]), ends[0].max(ends[1])]
    }
}

/// The two keys with this place between them.
pub fn around(sight: &Sight, keys: &[Key], x: f32) -> Option<[KeyId; 2]> {
    let pairs = keys.iter().zip(keys.iter().skip(1));
    let mut found = pairs.filter(|(a, b)| sight.at(a.frame) <= x && x <= sight.at(b.frame));
    found.next().map(|(a, b)| [a.id, b.id])
}
