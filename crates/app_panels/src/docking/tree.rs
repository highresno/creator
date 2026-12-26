//! What is where in the window, as data: a tree of splits with an area at the end of every branch, and windows that
//! float over it. An area shows one panel, or has several behind tabs. Each panel is in one place only, so a panel is
//! also the name of the area it is in.

use app_commands::keys::Panel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Node {
    Split(Box<Split>),
    Area(Area),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Split {
    /// Side by side, else one over the other.
    pub across: bool,
    /// How much of the room the first has, 0 to 1.
    pub part: f32,
    pub first: Node,
    pub second: Node,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    /// Never empty.
    pub tabs: Vec<Panel>,
    /// Which of the tabs is seen.
    pub shown: usize,
    /// It has a row of tabs, also when there is only one.
    pub tabbed: bool,
}

/// A window over the others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    pub id: u32,
    /// Left, top, width and height as parts of the room.
    pub place: [f32; 4],
    pub root: Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    pub root: Node,
    pub floating: Vec<Floating>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    pub fn across(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// It comes before what it is put beside.
    pub fn first(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

/// Where something is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drop {
    /// Half of that area.
    Beside(Panel, Side),
    /// Along the whole edge of the window.
    Edge(Side),
    /// The two change places.
    Swap(Panel),
}

/// How much of the window something gets along its edge.
pub const EDGE_PART: f32 = 0.28;

impl Area {
    pub fn of(panel: Panel) -> Self {
        Self { tabs: vec![panel], shown: 0, tabbed: false }
    }

    pub fn panel(&self) -> Panel {
        self.tabs.get(self.shown).or(self.tabs.first()).copied().unwrap_or(Panel::Viewer)
    }

    fn drop_tab(&mut self, panel: Panel) {
        let Some(at) = self.tabs.iter().position(|t| *t == panel) else { return };
        self.tabs.remove(at);
        if self.shown > at || self.shown == self.tabs.len() {
            self.shown = self.shown.saturating_sub(1);
        }
    }
}

impl Node {
    pub fn area(panel: Panel) -> Self {
        Self::Area(Area::of(panel))
    }

    pub fn split(across: bool, part: f32, first: Self, second: Self) -> Self {
        Self::Split(Box::new(Split { across, part, first, second }))
    }

    pub fn areas(&self) -> Vec<&Area> {
        match self {
            Self::Area(area) => vec![area],
            Self::Split(s) => [s.first.areas(), s.second.areas()].concat(),
        }
    }

    pub fn has(&self, panel: Panel) -> bool {
        self.areas().iter().any(|a| a.tabs.contains(&panel))
    }

    fn find(&mut self, panel: Panel) -> Option<&mut Area> {
        match self {
            Self::Area(area) => area.tabs.contains(&panel).then_some(area),
            Self::Split(s) => {
                let side = if s.first.has(panel) { &mut s.first } else { &mut s.second };
                side.find(panel)
            }
        }
    }

    /// The splits are counted from the top, the first side before the second.
    pub fn nth_split(&mut self, n: usize) -> Option<&mut Split> {
        fn walk<'a>(node: &'a mut Node, left: &mut usize) -> Option<&'a mut Split> {
            let Node::Split(split) = node else { return None };
            if *left == 0 {
                return Some(split);
            }
            *left -= 1;
            let Split { first, second, .. } = &mut **split;
            walk(first, left).or_else(|| walk(second, left))
        }
        walk(self, &mut { n })
    }

    /// The area with this panel becomes something else.
    fn changed(self, panel: Panel, how: &mut dyn FnMut(Area) -> Self) -> Self {
        match self {
            Self::Area(area) if area.tabs.contains(&panel) => how(area),
            Self::Area(_) => self,
            Self::Split(s) => {
                let Split { across, part, first, second } = *s;
                Self::split(across, part, first.changed(panel, how), second.changed(panel, how))
            }
        }
    }

    /// Takes the area out; its neighbour gets the room. `None` when nothing is left.
    fn without(self, panel: Panel, taken: &mut Option<Area>) -> Option<Self> {
        match self {
            Self::Area(area) if area.tabs.contains(&panel) => {
                *taken = Some(area);
                None
            }
            Self::Area(_) => Some(self),
            Self::Split(s) => {
                let Split { across, part, first, second } = *s;
                match (first.without(panel, taken), second.without(panel, taken)) {
                    (Some(first), Some(second)) => Some(Self::split(across, part, first, second)),
                    (one, other) => one.or(other),
                }
            }
        }
    }

    /// `new` beside this, with `part` of the room.
    fn beside(self, new: Self, side: Side, part: f32) -> Self {
        if side.first() {
            Self::split(side.across(), part, new, self)
        } else {
            Self::split(side.across(), 1.0 - part, self, new)
        }
    }
}

impl Arrangement {
    pub fn of(root: Node) -> Self {
        Self { root, floating: Vec::new() }
    }

    fn trees(&self) -> impl Iterator<Item = &Node> {
        std::iter::once(&self.root).chain(self.floating.iter().map(|f| &f.root))
    }

    /// The tree in the window is 0, the floating ones follow.
    pub fn tree(&mut self, n: usize) -> Option<&mut Node> {
        match n {
            0 => Some(&mut self.root),
            n => self.floating.get_mut(n - 1).map(|f| &mut f.root),
        }
    }

    fn tree_of(&self, panel: Panel) -> Option<usize> {
        self.trees().position(|t| t.has(panel))
    }

    pub fn area(&mut self, panel: Panel) -> Option<&mut Area> {
        let tree = self.tree_of(panel)?;
        self.tree(tree)?.find(panel)
    }

    pub fn count(&self) -> usize {
        self.trees().map(|t| t.areas().len()).sum()
    }

    /// The panels that are nowhere, in their usual order.
    pub fn free(&self) -> Vec<Panel> {
        Panel::ALL.into_iter().filter(|p| self.tree_of(*p).is_none()).collect()
    }

    /// Read from a file, it may be anything.
    pub fn is_sound(&self) -> bool {
        fn parts(node: &Node) -> bool {
            match node {
                Node::Area(area) => area.shown < area.tabs.len(),
                Node::Split(s) => (0.0..=1.0).contains(&s.part) && parts(&s.first) && parts(&s.second),
            }
        }
        let panels: Vec<_> = self.trees().flat_map(Node::areas).flat_map(|a| a.tabs.clone()).collect();
        let once = Panel::ALL.iter().all(|p| panels.iter().filter(|q| *q == p).count() <= 1);
        let finite = self.floating.iter().flat_map(|f| f.place).all(f32::is_finite);
        once && finite && self.trees().all(parts)
    }

    fn change(&mut self, panel: Panel, mut how: impl FnMut(Area) -> Node) {
        let Some(tree) = self.tree_of(panel).and_then(|n| self.tree(n)) else { return };
        let old = std::mem::replace(tree, Node::area(panel));
        *tree = old.changed(panel, &mut how);
    }

    /// Takes a whole area out. The last one in the window stays.
    fn take(&mut self, panel: Panel) -> Option<Area> {
        let n = self.tree_of(panel)?;
        let mut taken = None;
        match (self.tree(n)?.clone().without(panel, &mut taken), n) {
            (Some(left), n) => *self.tree(n)? = left,
            (None, 0) => return None,
            (None, n) => _ = self.floating.remove(n - 1),
        }
        taken
    }

    /// Takes the panel alone when it has others beside it behind the tabs, else its area.
    fn take_panel(&mut self, panel: Panel) -> Option<Area> {
        let area = self.area(panel)?;
        if area.tabs.len() < 2 {
            return self.take(panel);
        }
        area.drop_tab(panel);
        Some(Area::of(panel))
    }

    /// Whether the area, or only this tab of it, can be somewhere else.
    pub fn can_leave(&self, panel: Panel, only_tab: bool) -> bool {
        let Some(tree) = self.tree_of(panel) else { return false };
        let mine = self.trees().flat_map(Node::areas).find(|a| a.tabs.contains(&panel));
        tree > 0 || self.root.areas().len() > 1 || (only_tab && mine.is_some_and(|a| a.tabs.len() > 1))
    }

    /// Lets go of an area, or of one tab. `false` = nothing changed.
    pub fn dock(&mut self, panel: Panel, only_tab: bool, drop: Drop) -> bool {
        match drop {
            Drop::Swap(other) => return self.swap(panel, other),
            Drop::Beside(other, _) if !self.can_be_beside(panel, only_tab, other) => return false,
            Drop::Edge(_) if !self.can_leave(panel, only_tab) => return false,
            _ => {}
        }
        let Some(area) = (if only_tab { self.take_panel(panel) } else { self.take(panel) }) else { return false };
        match drop {
            Drop::Beside(other, side) => {
                self.change(other, |there| Node::Area(there).beside(Node::Area(area.clone()), side, 0.5));
            }
            Drop::Edge(side) => {
                let old = std::mem::replace(&mut self.root, Node::area(panel));
                self.root = old.beside(Node::Area(area), side, EDGE_PART);
            }
            Drop::Swap(_) => {}
        }
        true
    }

    fn can_be_beside(&self, panel: Panel, only_tab: bool, other: Panel) -> bool {
        let same = self.trees().flat_map(Node::areas).find(|a| a.tabs.contains(&panel) && a.tabs.contains(&other));
        self.can_leave(panel, only_tab) && same.is_none_or(|a| only_tab && a.tabs.len() > 1)
    }

    /// The areas change places, with all their tabs.
    pub fn swap(&mut self, one: Panel, other: Panel) -> bool {
        let mut areas = self.areas_mut();
        let place = |panel| areas.iter().position(|a| a.tabs.contains(&panel));
        let (Some(a), Some(b)) = (place(one), place(other)) else { return false };
        let (before, after) = areas.split_at_mut(a.max(b));
        if let (Some(first), Some(second), true) = (before.get_mut(a.min(b)), after.first_mut(), a != b) {
            std::mem::swap(*first, *second);
        }
        a != b
    }

    /// `keep` takes the room of its neighbour `gone`. Only when what is left can be cut into areas again.
    pub fn join(&mut self, keep: Panel, gone: Panel) -> bool {
        let Some(tree) = self.tree_of(keep).filter(|t| self.tree_of(gone) == Some(*t)) else { return false };
        let Some(root) = self.tree(tree) else { return false };
        let mut pieces = pieces(root);
        let Some(lost) = pieces.iter().position(|p| p.area.tabs.contains(&gone)).map(|n| pieces.remove(n)) else {
            return false;
        };
        let Some(winner) = pieces.iter_mut().find(|p| p.area.tabs.contains(&keep)) else { return false };
        for side in 0..2 {
            winner.from[side] = winner.from[side].min(lost.from[side]);
            winner.to[side] = winner.to[side].max(lost.to[side]);
        }
        let Some(joined) = put_together(pieces, [0.0; 2], [1.0; 2]) else { return false };
        *root = joined;
        true
    }

    /// Cuts an area in two. The new one gets the first panel that is nowhere yet.
    pub fn split(&mut self, panel: Panel, across: bool, part: f32, new_first: bool) -> bool {
        let Some(new) = self.free().first().copied() else { return false };
        self.change(panel, |area| {
            let (old, new) = (Node::Area(area), Node::area(new));
            let (first, second) = if new_first { (new, old) } else { (old, new) };
            Node::split(across, part, first, second)
        });
        true
    }

    pub fn close(&mut self, panel: Panel) -> bool {
        self.take(panel).is_some()
    }

    /// Out of the layout, into a window of its own.
    pub fn float(&mut self, panel: Panel, only_tab: bool, place: [f32; 4]) -> Option<u32> {
        if self.tree_of(panel)? > 0 && !only_tab {
            return None;
        }
        let area = if only_tab { self.take_panel(panel)? } else { self.take(panel)? };
        let id = (0..).find(|id| self.floating.iter().all(|f| f.id != *id))?;
        self.floating.push(Floating { id, place, root: Node::Area(area) });
        Some(id)
    }

    /// The whole window that floats goes back, to the right.
    pub fn dock_window(&mut self, panel: Panel) -> bool {
        let Some(n) = self.tree_of(panel).filter(|n| *n > 0) else { return false };
        let window = self.floating.remove(n - 1);
        let old = std::mem::replace(&mut self.root, Node::area(panel));
        self.root = old.beside(window.root, Side::Right, EDGE_PART);
        true
    }

    /// Another panel in this place. When it is somewhere else already, the two change places.
    pub fn show_instead(&mut self, old: Panel, new: Panel) -> bool {
        if old == new {
            return false;
        }
        let behind_a_tab = self.area(old).is_some_and(|a| a.tabs.contains(&new));
        if behind_a_tab {
            return self.show(new);
        }
        for area in self.areas_mut() {
            for tab in &mut area.tabs {
                *tab = match *tab {
                    t if t == old => new,
                    t if t == new => old,
                    t => t,
                };
            }
        }
        true
    }

    fn areas_mut(&mut self) -> Vec<&mut Area> {
        fn walk(node: &mut Node) -> Vec<&mut Area> {
            match node {
                Node::Area(area) => vec![area],
                Node::Split(s) => {
                    let Split { first, second, .. } = &mut **s;
                    let mut all = walk(first);
                    all.extend(walk(second));
                    all
                }
            }
        }
        let trees = std::iter::once(&mut self.root).chain(self.floating.iter_mut().map(|f| &mut f.root));
        trees.flat_map(walk).collect()
    }

    /// Brings a panel to the front of its tabs.
    pub fn show(&mut self, panel: Panel) -> bool {
        let Some(area) = self.area(panel) else { return false };
        let at = area.tabs.iter().position(|t| *t == panel).unwrap_or(0);
        std::mem::replace(&mut area.shown, at) != at
    }

    /// To the front if it is somewhere, else as a tab where the timeline is, or in the first area. Easing is of the keys
    /// he picks in the timeline, so it comes where Properties is and both are seen. Assets go into the timeline too, so
    /// they come where Media is.
    pub fn bring(&mut self, panel: Panel) -> bool {
        if self.tree_of(panel).is_some() {
            return self.show(panel);
        }
        let first = self.root.areas().first().map(|a| a.panel());
        let wanted = match panel {
            Panel::Easing => Panel::Properties,
            Panel::Assets => Panel::Media,
            _ => Panel::Timeline,
        };
        let beside = [wanted, Panel::Timeline].into_iter().find(|p| self.tree_of(*p).is_some()).or(first);
        beside.is_some_and(|b| self.add_tab(b, panel))
    }

    /// One more tab beside `beside`. A panel that is somewhere else moves here.
    pub fn add_tab(&mut self, beside: Panel, new: Panel) -> bool {
        let elsewhere = self.tree_of(new).is_some();
        if beside == new || (elsewhere && self.take_panel(new).is_none()) {
            return false;
        }
        let Some(area) = self.area(beside) else { return false };
        area.tabs.push(new);
        (area.shown, area.tabbed) = (area.tabs.len() - 1, true);
        true
    }

    pub fn close_tab(&mut self, panel: Panel) -> bool {
        self.take_panel(panel).is_some()
    }

    /// Without tabs only the one that is seen is left.
    pub fn set_tabbed(&mut self, panel: Panel, on: bool) -> bool {
        let Some(area) = self.area(panel) else { return false };
        if !on {
            *area = Area::of(area.panel());
        }
        std::mem::replace(&mut area.tabbed, on) != on || !on
    }
}

/// An area and the room it has, in parts of the whole.
#[derive(Clone)]
struct Piece {
    area: Area,
    from: [f32; 2],
    to: [f32; 2],
}

fn pieces(root: &Node) -> Vec<Piece> {
    fn walk(node: &Node, from: [f32; 2], to: [f32; 2], out: &mut Vec<Piece>) {
        match node {
            Node::Area(area) => out.push(Piece { area: area.clone(), from, to }),
            Node::Split(s) => {
                let side = usize::from(!s.across);
                let cut = from[side] + (to[side] - from[side]) * s.part;
                let (mut end, mut start) = (to, from);
                (end[side], start[side]) = (cut, cut);
                walk(&s.first, from, end, out);
                walk(&s.second, start, to, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, [0.0; 2], [1.0; 2], &mut out);
    out
}

/// A tree for the pieces, when they can be cut apart from edge to edge.
fn put_together(pieces: Vec<Piece>, from: [f32; 2], to: [f32; 2]) -> Option<Node> {
    const NEAR: f32 = 1e-4;
    if let [only] = pieces.as_slice() {
        return Some(Node::Area(only.area.clone()));
    }
    for side in 0..2 {
        let inside = pieces.iter().map(|p| p.to[side]).filter(|cut| *cut < to[side] - NEAR);
        for cut in inside.collect::<Vec<_>>() {
            if pieces.iter().any(|p| p.from[side] < cut - NEAR && p.to[side] > cut + NEAR) {
                continue;
            }
            let (first, second) = pieces.iter().cloned().partition(|p| p.to[side] <= cut + NEAR);
            let (mut end, mut start) = (to, from);
            (end[side], start[side]) = (cut, cut);
            let part = (cut - from[side]) / (to[side] - from[side]);
            return Some(Node::split(
                side == 0,
                part,
                put_together(first, from, end)?,
                put_together(second, start, to)?,
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use Panel::{Media, Nodes, Properties, Timeline, Viewer};

    fn edit() -> Arrangement {
        let above = Node::split(true, 0.76, Node::area(Viewer), Node::area(Properties));
        Arrangement::of(Node::split(false, 0.68, above, Node::area(Timeline)))
    }

    fn shown(a: &Arrangement) -> Vec<Panel> {
        a.trees().flat_map(Node::areas).map(Area::panel).collect()
    }

    #[test]
    fn an_area_goes_beside_another_or_along_the_edge() {
        let mut a = edit();
        assert!(a.dock(Properties, false, Drop::Beside(Timeline, Side::Left)));
        assert_eq!(shown(&a), [Viewer, Properties, Timeline]);
        assert!(a.dock(Viewer, false, Drop::Edge(Side::Right)));
        assert_eq!(shown(&a), [Properties, Timeline, Viewer]);
        let Node::Split(top) = &a.root else { panic!() };
        assert!(top.across && (top.part - (1.0 - EDGE_PART)).abs() < 1e-6);
        assert!(!a.dock(Viewer, false, Drop::Beside(Viewer, Side::Left)));
        assert!(a.is_sound());
    }

    #[test]
    fn the_last_area_in_the_window_stays() {
        let mut a = Arrangement::of(Node::area(Viewer));
        assert!(!a.close(Viewer) && a.float(Viewer, false, [0.0; 4]).is_none());
        assert!(!a.dock(Viewer, false, Drop::Edge(Side::Left)));
        assert_eq!(a, Arrangement::of(Node::area(Viewer)));
    }

    #[test]
    fn swapping_moves_all_tabs() {
        let mut a = edit();
        assert!(a.add_tab(Timeline, Media));
        assert!(a.swap(Viewer, Media) && !a.swap(Media, Timeline));
        assert_eq!(a.root.areas()[0].tabs, [Timeline, Media]);
        assert_eq!(a.root.areas()[2].tabs, [Viewer]);
    }

    #[test]
    fn a_new_area_shows_what_is_nowhere_yet() {
        let mut a = edit();
        assert!(a.split(Viewer, true, 0.3, true));
        assert_eq!(shown(&a), [Nodes, Viewer, Properties, Timeline]);
        while !a.free().is_empty() {
            assert!(a.split(Viewer, true, 0.5, false));
        }
        assert!(!a.split(Viewer, true, 0.5, false), "every panel is shown");
    }

    #[test]
    fn joining_takes_the_neighbours_room_also_across_branches() {
        let mut a = edit();
        assert!(a.join(Viewer, Properties));
        assert_eq!(shown(&a), [Viewer, Timeline]);
        // Two columns, each cut at half: the two above join across the first split.
        let column = |one, other| Node::split(false, 0.5, Node::area(one), Node::area(other));
        let mut a = Arrangement::of(Node::split(true, 0.4, column(Viewer, Timeline), column(Properties, Media)));
        assert!(a.join(Viewer, Properties));
        assert_eq!(shown(&a), [Viewer, Timeline, Media]);
        assert!(!a.join(Timeline, Viewer) || a.is_sound());
    }

    #[test]
    fn what_can_not_be_cut_again_is_not_joined() {
        let mut a = edit();
        assert!(!a.join(Properties, Timeline));
        assert_eq!(a, edit());
    }

    #[test]
    fn a_window_floats_and_goes_back() {
        let mut a = edit();
        assert_eq!(a.float(Properties, false, [0.1, 0.1, 0.3, 0.3]), Some(0));
        assert_eq!(a.floating.len(), 1);
        assert!(a.close(Viewer) && a.count() == 2);
        assert!(a.dock_window(Properties) && a.floating.is_empty());
        assert_eq!(shown(&a), [Timeline, Properties]);
    }

    #[test]
    fn a_window_that_is_emptied_is_gone() {
        let mut a = edit();
        a.float(Properties, false, [0.1, 0.1, 0.3, 0.3]);
        assert!(a.dock(Properties, false, Drop::Beside(Viewer, Side::Bottom)));
        assert!(a.floating.is_empty());
    }

    #[test]
    fn tabs_come_and_go() {
        let mut a = edit();
        assert!(a.add_tab(Timeline, Media) && a.add_tab(Timeline, Properties));
        assert_eq!(shown(&a), [Viewer, Properties]);
        assert!(a.show(Media) && !a.show(Media));
        assert!(a.close_tab(Timeline));
        assert_eq!(shown(&a), [Viewer, Media]);
        assert!(a.dock(Properties, true, Drop::Beside(Media, Side::Right)), "out of its own area");
        assert_eq!(shown(&a), [Viewer, Media, Properties]);
        assert!(a.set_tabbed(Media, false) && a.is_sound());
    }

    #[test]
    fn a_panel_that_is_somewhere_else_changes_places() {
        let mut a = edit();
        assert!(a.show_instead(Viewer, Timeline));
        assert_eq!(shown(&a), [Timeline, Properties, Viewer]);
        assert!(a.show_instead(Properties, Nodes));
        assert_eq!(shown(&a), [Timeline, Nodes, Viewer]);
    }

    #[test]
    fn the_splits_are_counted_from_the_top() {
        let mut a = edit();
        assert!(a.root.nth_split(0).is_some_and(|s| !s.across));
        assert!(a.root.nth_split(1).is_some_and(|s| s.across));
        assert!(a.root.nth_split(2).is_none());
    }

    #[test]
    fn a_file_with_nonsense_is_seen() {
        let twice = Arrangement::of(Node::split(true, 0.5, Node::area(Viewer), Node::area(Viewer)));
        let empty = Arrangement::of(Node::Area(Area { tabs: Vec::new(), shown: 0, tabbed: false }));
        assert!(!twice.is_sound() && !empty.is_sound() && edit().is_sound());
    }
}
