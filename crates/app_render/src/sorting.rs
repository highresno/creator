//! Which part of which flat picture in space lies in front of which. Where two go through each other, one is cut along
//! the line where they meet, and the parts are laid on from the farthest to the nearest.

use app_geom::NEAREST;
use app_geom::space::{Space, Spot, View, dot};

/// Closer to a plane than this, in pixels of the comp, is in it. So layers in the same plane keep their order.
const SAME_PLANE: f64 = 0.02;
/// How many planes are tried as the first to divide by.
const TRIED: usize = 12;
/// With more parts than this nobody sees what is in front, and the card would never finish.
const MOST_PIECES: usize = 2000;

/// A line on the layer: this much times x, y and 1. One of its sides is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cut {
    pub line: [f64; 3],
    /// The side where the line is 0 or above. Otherwise the one where it is below.
    pub is_above: bool,
}

/// A layer, or what is seen of it between others.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    /// Which of the sheets it is of.
    pub sheet: usize,
    pub cuts: Vec<Cut>,
    /// Around it, and which cut each side that follows a corner comes from.
    corners: Vec<(Spot, Option<usize>)>,
}

/// A flat picture in space.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sheet {
    pub place: Space,
    /// Left, top, right, bottom of what it covers, in its own pixels.
    pub area: [f64; 4],
}

/// Everything where `facing` times a spot is `far`.
#[derive(Clone, Copy)]
struct Plane {
    facing: Spot,
    far: f64,
}

impl Plane {
    fn of(place: &Space) -> Option<Self> {
        let facing = place.facing()?;
        Some(Self { facing, far: dot(facing, place.at) })
    }

    fn side(&self, spot: Spot) -> f64 {
        let side = dot(self.facing, spot) - self.far;
        if side.abs() < SAME_PLANE { 0.0 } else { side }
    }

    /// Where it meets a sheet, as a line on that sheet.
    fn line_on(&self, place: &Space) -> [f64; 3] {
        [dot(self.facing, place.x), dot(self.facing, place.y), dot(self.facing, place.at) - self.far]
    }
}

/// Where a piece lies: does any of it lie above a plane, and below it.
fn lies(piece: &Piece, plane: &Plane) -> (bool, bool) {
    let sides = piece.corners.iter().map(|(spot, _)| plane.side(*spot));
    sides.fold((false, false), |(above, below), side| (above || side > 0.0, below || side < 0.0))
}

/// One sheet and the planes of all, to divide by.
struct Room<'a> {
    sheets: &'a [Sheet],
    planes: Vec<Option<Plane>>,
    eye: Spot,
    made: usize,
}

/// All that is seen of them, the farthest first. In the same plane the later lies on top.
pub(crate) fn sorted(sheets: &[Sheet], view: &View) -> Vec<Piece> {
    let planes: Vec<_> = sheets.iter().map(|s| Plane::of(&s.place)).collect();
    let whole: Vec<_> = sheets
        .iter()
        .enumerate()
        .filter(|(i, _)| matches!(planes.get(*i), Some(Some(_))))
        .filter_map(seen(view))
        .collect();
    let made = whole.len();
    let mut room = Room { sheets, planes, eye: view.at, made };
    let mut out = Vec::with_capacity(made);
    room.walk(whole.clone(), &mut out);
    if room.made > MOST_PIECES {
        return by_distance(whole, sheets, view);
    }
    out.iter_mut().for_each(Piece::forget_cuts_that_do_nothing);
    out
}

/// The part of a sheet that lies in front of who looks.
fn seen(view: &View) -> impl Fn((usize, &Sheet)) -> Option<Piece> + '_ {
    |(sheet, Sheet { place, area: [left, top, right, bottom] })| {
        let around = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let corners = around.map(|[x, y]| (place.point([*x, *y, 0.0]), None)).to_vec();
        let nearest = view.distance * NEAREST;
        let corners = part(&corners, &|spot| view.depth(spot) - nearest, None);
        (corners.len() > 2).then_some(Piece { sheet, cuts: Vec::new(), corners })
    }
}

fn by_distance(mut whole: Vec<Piece>, sheets: &[Sheet], view: &View) -> Vec<Piece> {
    let far = |piece: &Piece| {
        let Some(Sheet { place, area: [l, t, r, b] }) = sheets.get(piece.sheet) else { return 0.0 };
        view.depth(place.point([f64::midpoint(*l, *r), f64::midpoint(*t, *b), 0.0]))
    };
    whole.sort_by(|a, b| far(b).total_cmp(&far(a)));
    whole
}

impl Room<'_> {
    fn walk(&mut self, pieces: Vec<Piece>, out: &mut Vec<Piece>) {
        let Some(plane) = self.divider(&pieces).filter(|_| pieces.len() > 1 && self.made <= MOST_PIECES) else {
            out.extend(pieces);
            return;
        };
        let (mut above, mut below, mut on) = (Vec::new(), Vec::new(), Vec::new());
        for piece in pieces {
            match lies(&piece, &plane) {
                (true, true) => {
                    self.made += 1;
                    let Some(sheet) = self.sheets.get(piece.sheet) else { continue };
                    let line = plane.line_on(&sheet.place);
                    above.extend(piece.cut(&plane, Cut { line, is_above: true }));
                    below.extend(piece.cut(&plane, Cut { line, is_above: false }));
                }
                (true, false) => above.push(piece),
                (false, true) => below.push(piece),
                (false, false) => on.push(piece),
            }
        }
        on.sort_by_key(|p| p.sheet);
        let (far, near) = if plane.side(self.eye) >= 0.0 { (below, above) } else { (above, below) };
        self.walk(far, out);
        out.extend(on);
        self.walk(near, out);
    }

    /// The plane of the piece that cuts the fewest of the others.
    fn divider(&self, pieces: &[Piece]) -> Option<Plane> {
        let plane = |piece: &Piece| self.planes.get(piece.sheet).copied().flatten();
        let cuts = |plane: &Plane| pieces.iter().filter(|p| lies(p, plane) == (true, true)).count();
        let tried = pieces.iter().step_by(pieces.len().div_ceil(TRIED).max(1)).filter_map(plane);
        tried.min_by_key(cuts)
    }
}

impl Piece {
    fn cut(&self, plane: &Plane, cut: Cut) -> Option<Self> {
        let sign = if cut.is_above { 1.0 } else { -1.0 };
        let corners = part(&self.corners, &|spot| plane.side(spot) * sign, Some(self.cuts.len()));
        let cuts = self.cuts.iter().copied().chain([cut]).collect();
        (corners.len() > 2).then_some(Self { sheet: self.sheet, cuts, corners })
    }

    /// A line that no side of it lies on any more was passed by a later one.
    fn forget_cuts_that_do_nothing(&mut self) {
        let is_used = |i: usize| self.corners.iter().any(|(_, side)| *side == Some(i));
        self.cuts = self.cuts.iter().enumerate().filter(|(i, _)| is_used(*i)).map(|(_, cut)| *cut).collect();
    }
}

/// The part of an outline where `side` is not below 0. The side that is new gets the name `new`.
fn part(
    corners: &[(Spot, Option<usize>)],
    side: &dyn Fn(Spot) -> f64,
    new: Option<usize>,
) -> Vec<(Spot, Option<usize>)> {
    let mut out = Vec::with_capacity(corners.len() + 1);
    for ((a, name), (b, _)) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let (from, to) = (side(*a), side(*b));
        if from >= 0.0 {
            out.push((*a, if from == 0.0 && to < 0.0 { new } else { *name }));
        }
        if from * to < 0.0 {
            let share = from / (from - to);
            let ([ax, ay, az], [bx, by, bz]) = (*a, *b);
            let meet = [ax + (bx - ax) * share, ay + (by - ay) * share, az + (bz - az) * share];
            out.push((meet, if to < 0.0 { new } else { *name }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_geom::space::Parts;

    const SIZE: [f64; 2] = [1000.0, 500.0];

    fn sheet(z: f64, turn: f64) -> Sheet {
        let parts = Parts { position: [500.0, 250.0, z], scale: [1.0; 3], turn: [0.0, turn, 0.0] };
        Sheet { place: Space::placed(&parts, [100.0, 100.0, 0.0]), area: [0.0, 0.0, 200.0, 200.0] }
    }

    fn order(sheets: &[Sheet]) -> Vec<usize> {
        sorted(sheets, &View::still(SIZE)).iter().map(|p| p.sheet).collect()
    }

    #[test]
    fn the_farthest_comes_first_and_in_one_plane_the_timeline_decides() {
        assert_eq!(order(&[sheet(-100.0, 0.0), sheet(300.0, 0.0), sheet(50.0, 0.0)]), [1, 2, 0]);
        assert_eq!(order(&[sheet(5.0, 0.0), sheet(5.0, 0.0), sheet(5.0, 0.0)]), [0, 1, 2]);
        assert!(order(&[sheet(-5000.0, 0.0)]).is_empty(), "behind who looks");
    }

    #[test]
    fn two_that_cross_are_cut_once_and_the_parts_fit_together() {
        let sheets = [sheet(0.0, 0.0), sheet(0.0, 90.0 - 45.0)];
        let pieces = sorted(&sheets, &View::still(SIZE));
        assert_eq!(pieces.len(), 3, "{pieces:?}");
        let (first, last) = (&pieces[0], &pieces[2]);
        assert_eq!((first.sheet, pieces[1].sheet, last.sheet), (last.sheet, 1 - first.sheet, last.sheet));
        assert!(pieces[1].cuts.is_empty());
        assert_eq!(first.cuts[0].line, last.cuts[0].line);
        assert_ne!(first.cuts[0].is_above, last.cuts[0].is_above);
    }

    #[test]
    fn a_dozen_that_all_cross_keep_only_the_lines_they_need() {
        let sheets: Vec<_> = (0..12).map(|i| sheet(f64::from(i), f64::from(i) * 14.0)).collect();
        let pieces = sorted(&sheets, &View::still(SIZE));
        assert!(pieces.len() > 12 && pieces.len() < 100, "{}", pieces.len());
        assert!(pieces.iter().all(|p| p.cuts.len() <= 4), "between two others at most, and a little more");
    }
}
