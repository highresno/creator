//! Where a Crop node cuts, seen on what the film is made of: he moves the frame there with the pointer.

use super::{Flat, Spot, kind};
use crate::ParamKey;

type Pair = [f64; 2];

/// How large something is shown in a room of this size.
pub fn fitted(own: [f64; 2], [w, h]: [f64; 2], how: &str) -> [f64; 2] {
    let [across, down] = [w / own[0].max(1.0), h / own[1].max(1.0)];
    match how {
        "stretch" => [w, h],
        "fill" => own.map(|n| n * across.max(down)),
        "original" => own,
        _ => own.map(|n| n * across.min(down)),
    }
}

/// Where the frame of a Crop node lies on what the film is made of, in its pixels: left, top, right and bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Framing {
    /// All of the picture that comes into the node.
    pub picture: [f64; 4],
    pub frame: [f64; 4],
    /// The line that has a place of its own for it, when he gives it one.
    pub source: Spot,
    pub line: ParamKey,
    pub is_own: bool,
}

/// How a picture lies on the one that came before.
#[derive(Clone, Copy)]
struct Laid {
    times: Pair,
    first: Pair,
}

impl Laid {
    fn then(self, times: Pair, first: Pair) -> Self {
        let ([tx, ty], [fx, fy]) = (self.times, self.first);
        Self { times: [tx * times[0], ty * times[1]], first: [fx * times[0] + first[0], fy * times[1] + first[1]] }
    }

    fn back(self, [x, y]: Pair) -> Pair {
        let least = 1e-9;
        [(x - self.first[0]) / self.times[0].max(least), (y - self.first[1]) / self.times[1].max(least)]
    }
}

impl Flat<'_> {
    pub fn framing(&self, crop: &Spot) -> Option<Framing> {
        let way = self.way_to(crop)?;
        let source = way.last()?.clone();
        let mut size = self.lead_size(&source)?;
        let mut laid = Laid { times: [1.0; 2], first: [0.0; 2] };
        for spot in way.iter().rev().filter(|s| !self.is_off(s)) {
            match self.item(spot).map(|i| i.kind.as_str()) {
                Some(kind::RESIZE) => {
                    let onto = self.canvas(spot).unwrap_or(size);
                    let (own, [w, h]) = (size.map(f64::from), onto.map(f64::from));
                    let shown = fitted(own, [w, h], &self.code(spot, "frame_fit"));
                    let times = [shown[0] / own[0].max(1.0), shown[1] / own[1].max(1.0)];
                    laid = laid.then(times, [(w - shown[0]) / 2.0, (h - shown[1]) / 2.0]);
                    size = onto;
                }
                Some(kind::CROP) => {
                    let (corner, onto) = self.crop_frame(spot)?;
                    laid = laid.then([1.0; 2], corner.map(|n| -n));
                    size = onto;
                }
                _ => {}
            }
        }
        let ([x, y], inside) = self.crop_frame(crop)?;
        let [w, h] = inside.map(f64::from);
        let area = |from, to| {
            let ([l, t], [r, b]) = (laid.back(from), laid.back(to));
            [l, t, r, b]
        };
        Some(Framing {
            picture: area([0.0; 2], size.map(f64::from)),
            frame: area([x, y], [x + w, y + h]),
            is_own: self.own_frame(&source).is_some(),
            line: self.line_at(&source)?.key.clone(),
            source,
        })
    }
}

impl Framing {
    /// The place, in shares of the room there is, that puts the corner of the frame here. `None` = it can not move.
    pub fn share_at(&self, [x, y]: Pair) -> Option<Pair> {
        let ([l, t, r, b], [x0, y0, x1, y1]) = (self.picture, self.frame);
        let least = 1e-6;
        let share = |room: f64, from: f64| if room > least { (from / room * 100.0).clamp(0.0, 100.0) } else { 50.0 };
        let [across, down] = [(r - l) - (x1 - x0), (b - t) - (y1 - y0)];
        (across > least || down > least).then(|| [share(across, x - l), share(down, y - t)])
    }
}
