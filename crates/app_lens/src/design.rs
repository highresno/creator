//! Real lenses, from patents that have run out.

use crate::{Pair, scattered};
use std::sync::OnceLock;

/// Radius (0 = flat), the way to the next one, index and Abbe number of what comes after, and half its width.
type Row = [f64; 5];

struct Design {
    /// The patent has it larger.
    scale: f64,
    /// The f-stop with the iris all open.
    widest: f64,
    rows: &'static [Row],
    iris: usize,
}

/// US 3,560,079, example 1.
#[rustfmt::skip]
const GAUSS: Design = Design { scale: 1.0, widest: 1.4, iris: 5, rows: &[
    [38.275, 6.3, 1.66446, 36.0, 19.6], [125.265, 0.095, 1.0, 0.0, 19.2], [28.68, 8.43, 1.6935, 53.2, 17.8],
    [620.205, 1.645, 1.64769, 33.82, 17.0], [16.2, 6.03, 1.0, 0.0, 12.9], [0.0, 10.25, 1.0, 0.0, 12.29],
    [-14.46, 2.035, 1.69892, 30.2, 12.5], [-193.8, 8.235, 1.713, 53.83, 16.4], [-22.675, 0.195, 1.0, 0.0, 17.2],
    [-116.28, 4.165, 1.6779, 55.2, 17.3], [-31.785, 0.095, 1.0, 0.0, 17.3], [77.52, 3.1, 1.713, 53.83, 19.3],
    [-843.87, 37.445, 1.0, 0.0, 19.3],
] };

/// US 1,975,678.
#[rustfmt::skip]
const SONNAR: Design = Design { scale: 0.5, widest: 1.5, iris: 6, rows: &[
    [60.615, 10.5, 1.6375, 56.1, 34.2], [416.77, 0.5, 1.0, 0.0, 33.6], [37.26, 11.7, 1.6727, 47.3, 26.7],
    [104.34, 7.6, 1.4675, 65.7, 24.8], [-247.0, 1.9, 1.689, 31.0, 22.6], [22.14, 11.95, 1.0, 0.0, 17.1],
    [0.0, 1.95, 1.0, 0.0, 16.65], [1904.0, 3.4, 1.5481, 45.9, 18.3], [59.85, 22.4, 1.6578, 51.2, 21.6],
    [-22.06, 8.4, 1.5488, 63.0, 21.7], [-89.06, 34.75, 1.0, 0.0, 26.7],
] };

/// US 2,645,156.
#[rustfmt::skip]
const HELIAR: Design = Design { scale: 0.5, widest: 3.5, iris: 5, rows: &[
    [30.81, 7.702, 1.6511, 58.6, 17.0], [-89.35, 1.849, 1.60266, 38.4, 17.0], [580.4, 3.521, 1.0, 0.0, 14.9],
    [-80.63, 1.849, 1.64282, 47.9, 12.8], [28.34, 4.625, 1.0, 0.0, 11.5], [0.0, 2.554, 1.0, 0.0, 11.65],
    [0.0, 1.849, 1.58241, 40.6, 13.0], [32.19, 7.271, 1.69347, 53.5, 16.0], [-52.99, 82.05, 1.0, 0.0, 16.0],
] };

/// US 3,749,477: four cylinders that squeeze the picture. There to show films, here turned round to make them.
#[rustfmt::skip]
const SQUEEZER: &[Row] = &[
    [1.2541, 0.25, 1.492, 57.0, 0.50], [0.5, 0.3034, 1.0, 0.0, 0.42], [4.0, 0.225, 1.492, 57.0, 0.50],
    [-1.233, 0.0837, 1.0, 0.0, 0.52], [-0.8225, 0.06, 1.492, 57.0, 0.50], [0.74, 0.325, 1.0, 0.0, 0.5],
    [0.0, 0.185, 1.492, 57.0, 0.62], [-0.6335, 0.12, 1.0, 0.0, 0.62],
];
/// So many times it squeezes.
const SQUEEZE: f64 = 1.8004;
/// The patent has inches, for a smaller lens.
const SQUEEZER_SCALE: f64 = 25.4 * 1.65;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Glass {
    #[default]
    Gauss,
    Sonnar,
    Heliar,
}

impl Glass {
    pub const ALL: [Self; 3] = [Self::Gauss, Self::Sonnar, Self::Heliar];

    pub fn code(self) -> &'static str {
        match self {
            Self::Gauss => "gauss",
            Self::Sonnar => "sonnar",
            Self::Heliar => "heliar",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.code() == code)
    }

    fn design(self) -> &'static Design {
        match self {
            Self::Gauss => &GAUSS,
            Self::Sonnar => &SONNAR,
            Self::Heliar => &HELIAR,
        }
    }
}

/// One side of a piece of glass, or the iris.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub z: f64,
    /// 1 / radius.
    pub curve: f64,
    /// Half its width.
    pub half: f64,
    /// It bends light up and down too, and not only sideways.
    pub is_round: bool,
    /// The index of what comes after: this, and so much more for each 1 / wavelength squared.
    pub index: [f64; 2],
    /// Its coating is thinner or thicker than the others by this.
    pub tint: f64,
    pub is_iris: bool,
}

impl Surface {
    pub fn index_at(&self, wave: f64) -> f64 {
        let [a, b] = self.index;
        a + b / (wave * wave)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lens {
    pub surfaces: Vec<Surface>,
    /// Where the picture is sharp.
    pub film: f64,
    pub focal: f64,
    /// How much wider the picture is shown than it was filmed.
    pub squeeze: f64,
    /// The f-stop with the iris all open.
    pub widest: f64,
    /// The index before and after each surface, for a colour in the middle.
    pub(crate) middle: Vec<[f64; 2]>,
    iris: usize,
    /// How wide the iris is for each millimetre of the opening.
    iris_share: f64,
}

/// The wavelength it is made sharp for: close to the deep violet, as the numbers of the glass are counted from there.
const SHARP: f64 = 0.547_722_557_505;

/// For where things are, one colour in the middle is enough. In thousandths of a millimetre, as all of them.
const MIDDLE: f64 = 0.545;

impl Lens {
    pub fn of(glass: Glass, squeezed: bool) -> &'static Self {
        static ALL: [OnceLock<Lens>; 6] = [const { OnceLock::new() }; 6];
        let at = glass as usize * 2 + usize::from(squeezed);
        let make = || Self::new(glass.design(), squeezed);
        // There is one for each, so the first is never asked for in its place.
        ALL.get(at).unwrap_or(&ALL[0]).get_or_init(make)
    }

    fn new(design: &Design, squeezed: bool) -> Self {
        let before = if squeezed { SQUEEZER } else { &[] };
        let iris = before.len() + design.iris;
        let cylinders = before.iter().map(|r| (r, SQUEEZER_SCALE, false));
        let (mut surfaces, mut z) = (Vec::new(), 0.0);
        for ([radius, way, index, abbe, half], scale, is_round) in
            cylinders.chain(design.rows.iter().map(|r| (r, design.scale, true)))
        {
            let n = surfaces.len();
            let more = if *index > 1.0 { (index - 1.0) / abbe / 1.9103 } else { 0.0 };
            surfaces.push(Surface {
                z,
                curve: if *radius == 0.0 { 0.0 } else { 1.0 / (radius * scale) },
                half: half * scale,
                is_round,
                index: [index - more / 0.34526, more],
                tint: 1.0 + 0.32 * (scattered(n + 3) - 0.5),
                is_iris: n == iris,
            });
            z += way * scale;
        }
        let squeeze = if squeezed { SQUEEZE } else { 1.0 };
        let (widest, middle) = (design.widest, Vec::new());
        let mut lens = Self { surfaces, film: z, focal: 0.0, squeeze, widest, middle, iris, iris_share: 1.0 };
        lens.middle = (0..lens.surfaces.len()).map(|at| lens.indices(at, MIDDLE)).collect();
        let (height, slope) = lens.ray_near_the_middle(lens.surfaces.len());
        lens.focal = -1.0 / slope;
        lens.film = lens.surfaces.last().map_or(0.0, |s| s.z) - height / slope;
        lens.iris_share = lens.ray_near_the_middle(iris).0;
        lens
    }

    /// Up and down, where no cylinder bends it: how high it stands, and which way it goes, when it leaves the first
    /// `many`. Before the last of all it has gone on to the next.
    fn ray_near_the_middle(&self, many: usize) -> (f64, f64) {
        let (mut height, mut slope, mut index) = (1.0, 0.0, 1.0);
        for (i, surface) in self.surfaces.iter().enumerate().take(many) {
            let after = surface.index_at(SHARP);
            let bent = if surface.is_round { height * surface.curve * (after - index) } else { 0.0 };
            slope = (index * slope - bent) / after;
            index = after;
            if let Some(next) = self.surfaces.get(i + 1) {
                height += slope * (next.z - surface.z);
            }
        }
        (height, slope)
    }

    /// The radius of the iris at an f-stop.
    pub fn iris_at(&self, stop: f64) -> f64 {
        let most = self.surfaces.get(self.iris).map_or(1.0, |s| s.half);
        (self.focal / (2.0 * stop) * self.iris_share).min(most)
    }

    /// Everything that can throw light back, two and two: first off the one behind, then off the one before it. The film
    /// itself is the last.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = [usize; 2]> + '_ {
        let all = |n: &usize| *n != self.iris;
        (1..=self.surfaces.len()).filter(all).flat_map(move |b| (0..b).filter(all).map(move |a| [a, b]))
    }

    /// Can light be thrown back by these two?
    pub fn has(&self, Pair(front, behind): Pair) -> bool {
        self.pairs().any(|pair| pair == [front, behind].map(usize::from))
    }

    /// The index on both sides of a surface.
    pub(crate) fn indices(&self, at: usize, wave: f64) -> [f64; 2] {
        let index = |n: usize| self.surfaces.get(n).map_or(1.0, |s| s.index_at(wave));
        [if at == 0 { 1.0 } else { index(at - 1) }, index(at)]
    }
}
