//! From the tree to pixels: where every area, every space between two and every floating window is.

use super::tree::{Area, Arrangement, Node, Side};
use app_commands::keys::Panel;
use app_ui_kit::tokens::{AREA_GAP as GAP, AREA_LEAST, AREA_SNAP};
use app_ui_kit::{Pos2, Rect, pos2, vec2};

#[derive(Debug, Clone, PartialEq)]
pub struct AreaAt {
    pub tree: usize,
    pub rect: Rect,
    pub area: Area,
}

/// The space between two sides of a split.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividerAt {
    pub tree: usize,
    /// Its split, counted as [`Node::nth_split`] does.
    pub split: usize,
    pub across: bool,
    pub rect: Rect,
    /// The room of the whole split.
    room: Rect,
    /// How little each side can do with.
    least: [f32; 2],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Places {
    pub areas: Vec<AreaAt>,
    pub dividers: Vec<DividerAt>,
    /// One for each floating window, with its edge.
    pub windows: Vec<Rect>,
}

/// A little gap or a rounding may lie between edges that are on one line.
const ON_ONE_LINE: f32 = 1.5;
const SNAPS: [f32; 5] = [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75];

impl Places {
    pub fn of(all: &Arrangement, room: Rect) -> Self {
        let mut out = Self::default();
        out.place(&all.root, room, 0, &mut 0);
        for (n, window) in all.floating.iter().enumerate() {
            let rect = window_rect(window.place, room);
            out.windows.push(rect);
            out.place(&window.root, rect.shrink(GAP), n + 1, &mut 0);
        }
        out
    }

    fn place(&mut self, node: &Node, room: Rect, tree: usize, split: &mut usize) {
        let s = match node {
            Node::Area(area) => return self.areas.push(AreaAt { tree, rect: room, area: area.clone() }),
            Node::Split(s) => s,
        };
        let least = [&s.first, &s.second].map(|side| smallest(side, s.across));
        let size = if s.across { room.width() } else { room.height() } - GAP;
        let first = (size * s.part).min(size - least[1]).max(least[0]).round();
        let (a, gap, b) = cut(room, s.across, first);
        let mine = *split;
        *split += 1;
        self.place(&s.first, a, tree, split);
        self.place(&s.second, b, tree, split);
        self.dividers.push(DividerAt { tree, split: mine, across: s.across, rect: gap, room, least });
    }

    pub fn area(&self, panel: Panel) -> Option<&AreaAt> {
        self.areas.iter().find(|a| a.area.tabs.contains(&panel))
    }

    /// The other dividers that go on where this one ends: they move with it.
    pub fn in_line(&self, with: &DividerAt) -> Vec<DividerAt> {
        let mut group = vec![*with];
        loop {
            let touches = |d: &DividerAt| {
                let [from, to] = d.length();
                group.iter().any(|m| from <= m.length()[1] + GAP + 1.0 && to >= m.length()[0] - GAP - 1.0)
            };
            let same = |d: &&DividerAt| {
                d.across == with.across && d.tree == with.tree && (d.at() - with.at()).abs() < ON_ONE_LINE
            };
            let Some(more) = self.dividers.iter().filter(same).find(|d| !group.contains(d) && touches(d)) else {
                return group;
            };
            group.push(*more);
        }
    }

    /// Where a divider lands when it snaps: a half, thirds, quarters, and the other edges in its direction.
    pub fn snapped(&self, divider: &DividerAt, moving: &[DividerAt], at: f32) -> f32 {
        let [from, to] = divider.ends();
        let parts = SNAPS.map(|part| from + GAP / 2.0 + (to - from - GAP) * part);
        let mine = |d: &DividerAt| moving.iter().any(|m| (m.tree, m.split) == (d.tree, d.split));
        let edges = self.dividers.iter().filter(|d| d.across == divider.across && d.tree == divider.tree && !mine(d));
        let near = parts.into_iter().chain(edges.map(DividerAt::at)).filter(|p| (p - at).abs() < AREA_SNAP);
        near.min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(at)
    }

    /// The side of `area` where `other` lies along its whole edge, so that they can join.
    pub fn neighbour(area: Rect, other: Rect) -> Option<Side> {
        let near = |a: f32, b: f32| (a - b).abs() < ON_ONE_LINE;
        let same_rows = near(area.top(), other.top()) && near(area.bottom(), other.bottom());
        let same_columns = near(area.left(), other.left()) && near(area.right(), other.right());
        match () {
            () if same_rows && near(area.right() + GAP, other.left()) => Some(Side::Right),
            () if same_rows && near(other.right() + GAP, area.left()) => Some(Side::Left),
            () if same_columns && near(area.bottom() + GAP, other.top()) => Some(Side::Bottom),
            () if same_columns && near(other.bottom() + GAP, area.top()) => Some(Side::Top),
            () => None,
        }
    }
}

impl DividerAt {
    fn along(&self, rect: Rect) -> [f32; 2] {
        if self.across { [rect.left(), rect.right()] } else { [rect.top(), rect.bottom()] }
    }

    fn ends(&self) -> [f32; 2] {
        self.along(self.room)
    }

    fn length(&self) -> [f32; 2] {
        if self.across { [self.rect.top(), self.rect.bottom()] } else { [self.rect.left(), self.rect.right()] }
    }

    /// Its middle.
    pub fn at(&self) -> f32 {
        let [from, to] = self.along(self.rect);
        f32::midpoint(from, to)
    }

    /// How far it can go to each side.
    pub fn reach(&self) -> [f32; 2] {
        let [from, to] = self.ends();
        [from + self.least[0] + GAP / 2.0, to - self.least[1] - GAP / 2.0]
    }

    /// The part the first side has when the middle of the gap is `at`.
    pub fn part_at(&self, at: f32) -> f32 {
        let [from, to] = self.ends();
        ((at - GAP / 2.0 - from) / (to - from - GAP)).clamp(0.0, 1.0)
    }
}

/// The first side, the gap, the second side.
pub fn cut(room: Rect, across: bool, first: f32) -> (Rect, Rect, Rect) {
    if across {
        let x = room.left() + first;
        let gap = Rect::from_min_max(pos2(x, room.top()), pos2(x + GAP, room.bottom()));
        (room.with_max_x(x), gap, room.with_min_x(x + GAP))
    } else {
        let y = room.top() + first;
        let gap = Rect::from_min_max(pos2(room.left(), y), pos2(room.right(), y + GAP));
        (room.with_max_y(y), gap, room.with_min_y(y + GAP))
    }
}

fn smallest(node: &Node, across: bool) -> f32 {
    match node {
        Node::Area(_) => AREA_LEAST[usize::from(!across)],
        Node::Split(s) => {
            let [a, b] = [&s.first, &s.second].map(|side| smallest(side, across));
            if s.across == across { a + GAP + b } else { a.max(b) }
        }
    }
}

/// The least size of a floating window.
pub fn window_least() -> [f32; 2] {
    AREA_LEAST.map(|n| n + 2.0 * GAP)
}

fn window_rect([x, y, w, h]: [f32; 4], room: Rect) -> Rect {
    let [least_w, least_h] = window_least();
    let size = vec2((w * room.width()).max(least_w), (h * room.height()).max(least_h)).round();
    let far = |space: f32| space.max(0.0);
    let at = vec2(
        (x * room.width()).min(room.width() - size.x).max(0.0),
        (y * room.height()).min(room.height() - size.y).max(0.0),
    );
    Rect::from_min_size(room.min + at.round(), size.min(vec2(far(room.width()), far(room.height()))))
}

/// The other way: the place of a window in parts of the room.
pub fn window_place(rect: Rect, room: Rect) -> [f32; 4] {
    let at = rect.min - room.min;
    [at.x / room.width(), at.y / room.height(), rect.width() / room.width(), rect.height() / room.height()]
}

/// The same, moved so that all of it is seen.
pub fn kept_inside(place: [f32; 4], room: Rect) -> [f32; 4] {
    window_place(window_rect(place, room), room)
}

/// What is left when something is put on one side of `rect` with `part` of it.
pub fn side_of(rect: Rect, side: Side, part: f32) -> Rect {
    let size = rect.size() * part;
    match side {
        Side::Left => rect.with_max_x(rect.left() + size.x),
        Side::Right => rect.with_min_x(rect.right() - size.x),
        Side::Top => rect.with_max_y(rect.top() + size.y),
        Side::Bottom => rect.with_min_y(rect.bottom() - size.y),
    }
}

/// The four corners, and whether they are at the left and at the top.
pub fn corners(rect: Rect) -> [(Pos2, bool, bool); 4] {
    [
        (rect.left_top(), true, true),
        (rect.right_top(), false, true),
        (rect.left_bottom(), true, false),
        (rect.right_bottom(), false, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use Panel::{Media, Properties, Timeline, Viewer};

    const ROOM: Rect = Rect { min: pos2(4.0, 40.0), max: pos2(1596.0, 900.0) };

    fn columns(left: f32, right: f32) -> Arrangement {
        let column = |part, one, other| Node::split(false, part, Node::area(one), Node::area(other));
        Arrangement::of(Node::split(true, 0.5, column(left, Viewer, Timeline), column(right, Properties, Media)))
    }

    #[test]
    fn everything_is_filled_with_a_gap_between() {
        let places = Places::of(&columns(0.5, 0.5), ROOM);
        let rect = |p| places.area(p).unwrap().rect;
        assert_eq!(rect(Viewer).min, ROOM.min);
        assert_eq!(rect(Media).max, ROOM.max);
        assert!((rect(Properties).left() - rect(Viewer).right() - GAP).abs() < 1e-3);
    }

    #[test]
    fn dividers_on_one_line_move_together() {
        let places = Places::of(&columns(0.5, 0.5), ROOM);
        let lying: Vec<_> = places.dividers.iter().filter(|d| !d.across).collect();
        assert_eq!(places.in_line(lying[0]).len(), 2);
        let places = Places::of(&columns(0.5, 0.6), ROOM);
        let lying: Vec<_> = places.dividers.iter().filter(|d| !d.across).collect();
        assert_eq!(places.in_line(lying[0]).len(), 1);
    }

    #[test]
    fn a_divider_snaps_to_parts_and_to_other_edges() {
        let places = Places::of(&columns(0.5, 0.6), ROOM);
        let lying: Vec<_> = places.dividers.iter().filter(|d| !d.across).collect();
        let (one, other) = (lying[0], lying[1]);
        assert!((places.snapped(one, &[*one], other.at() + 5.0) - other.at()).abs() < 1e-3);
        let half = one.at();
        assert!((one.part_at(places.snapped(one, &[*one], half + 9.0)) - 0.5).abs() < 0.01);
        assert!((places.snapped(one, &[*one], half + 40.0) - half - 40.0).abs() < 1e-3);
    }

    #[test]
    fn no_side_is_smaller_than_it_can_be() {
        let places = Places::of(&columns(0.0, 1.0), ROOM);
        assert!(places.areas.iter().all(|a| a.rect.height() >= AREA_LEAST[1] && a.rect.width() >= AREA_LEAST[0]));
    }

    #[test]
    fn only_a_neighbour_along_the_whole_edge_can_join() {
        let places = Places::of(&columns(0.5, 0.6), ROOM);
        let rect = |p| places.area(p).unwrap().rect;
        assert_eq!(Places::neighbour(rect(Viewer), rect(Timeline)), Some(Side::Bottom));
        assert_eq!(Places::neighbour(rect(Viewer), rect(Properties)), None);
    }

    #[test]
    fn a_window_stays_inside_the_room() {
        let rect = window_rect([0.9, -1.0, 0.3, 0.01], ROOM);
        assert!(ROOM.contains_rect(rect));
        assert_eq!(rect.height(), window_least()[1]);
    }
}
