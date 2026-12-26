//! His layouts: named arrangements in the top bar, each with the one he saved and its own way back.

use super::tree::{Arrangement, Node};
use app_commands::keys::Panel;
use app_project::Name;
use serde::{Deserialize, Serialize};

const STEPS: usize = 200;

/// What was done with the panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutStep {
    Split,
    Join,
    Swap,
    Close,
    Float,
    Dock,
    DockWindow,
    ChangePanel,
    AddTab,
    CloseTab,
    Tabs,
    SwapSides,
    EqualSizes,
    Resize,
    Revert,
}

impl LayoutStep {
    pub fn label(self) -> &'static str {
        match self {
            Self::Split => "layout_step.split",
            Self::Join => "layout_step.join",
            Self::Swap => "layout_step.swap",
            Self::Close => "layout_step.close",
            Self::Float => "layout_step.float",
            Self::Dock => "layout_step.dock",
            Self::DockWindow => "layout_step.dock_window",
            Self::ChangePanel => "layout_step.change_panel",
            Self::AddTab => "layout_step.add_tab",
            Self::CloseTab => "layout_step.close_tab",
            Self::Tabs => "layout_step.tabs",
            Self::SwapSides => "layout_step.swap_sides",
            Self::EqualSizes => "layout_step.equal_sizes",
            Self::Resize => "layout_step.resize",
            Self::Revert => "layout_step.revert",
        }
    }

    /// He sees it happen under his hand, and gets it back the same way.
    fn is_quiet(self) -> bool {
        matches!(self, Self::Resize | Self::AddTab | Self::Tabs)
    }
}

/// What he is told about the panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    Did(LayoutStep),
    TakenBack(LayoutStep),
    DoneAgain(LayoutStep),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: Name,
    pub now: Arrangement,
    /// What "Revert to saved" goes back to.
    pub saved: Arrangement,
    #[serde(skip)]
    before: Vec<(LayoutStep, Arrangement)>,
    #[serde(skip)]
    after: Vec<(LayoutStep, Arrangement)>,
    #[serde(skip)]
    told: Option<Told>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layouts {
    all: Vec<Layout>,
    current: usize,
    #[serde(skip)]
    deleted: Option<Deleted>,
}

/// The last one he deleted, where it was, and how much had been done to the panels by then.
#[derive(Debug, Clone, PartialEq)]
struct Deleted {
    place: usize,
    layout: Layout,
    steps: usize,
}

impl Layout {
    fn new(name: Name, arrangement: Arrangement) -> Self {
        Self { name, saved: arrangement.clone(), now: arrangement, before: Vec::new(), after: Vec::new(), told: None }
    }

    pub fn is_changed(&self) -> bool {
        self.now != self.saved
    }

    /// One step. `false` = nothing changed.
    pub fn change(&mut self, step: LayoutStep, how: impl FnOnce(&mut Arrangement) -> bool) -> bool {
        let old = self.now.clone();
        let done = how(&mut self.now);
        self.remember(step, old) && done
    }

    /// Something was dragged and has changed `now` all the way: that is one step from `old`.
    pub fn remember(&mut self, step: LayoutStep, old: Arrangement) -> bool {
        if old == self.now {
            return false;
        }
        self.told = (!step.is_quiet()).then_some(Told::Did(step));
        self.before.push((step, old));
        if self.before.len() > STEPS {
            self.before.remove(0);
        }
        self.after.clear();
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.after.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some((step, old)) = self.before.pop() {
            self.after.push((step, std::mem::replace(&mut self.now, old)));
            self.told = Some(Told::TakenBack(step));
        }
    }

    pub fn redo(&mut self) {
        if let Some((step, new)) = self.after.pop() {
            self.before.push((step, std::mem::replace(&mut self.now, new)));
            self.told = Some(Told::DoneAgain(step));
        }
    }

    /// Once: what he should hear.
    pub fn take_told(&mut self) -> Option<Told> {
        self.told.take()
    }
}

/// Over the timeline, which takes the rest of the height.
fn over_the_timeline(high: f32, above: Node) -> Node {
    Node::split(false, high, above, Node::area(Panel::Timeline))
}

fn usual(word: &str, root: Node) -> Layout {
    Layout::new(Name::Word(word.into()), Arrangement::of(root))
}

/// The viewer over the timeline, and nothing else.
fn cut() -> Layout {
    usual("layout.cut", over_the_timeline(0.5, Node::area(Panel::Viewer)))
}

/// What those from the start have been called before, and are now.
const RENAMED: [(&str, &str); 3] =
    [("layout.edit", "layout.animate"), ("layout.panel_left", "layout.place"), ("layout.viewer_only", "layout.viewer")];

impl Default for Layouts {
    fn default() -> Self {
        let (viewer, properties) = (Node::area(Panel::Viewer), Node::area(Panel::Properties));
        let beside = |part, left, right| over_the_timeline(0.68, Node::split(true, part, left, right));
        let all = vec![
            cut(),
            usual("layout.animate", beside(0.76, viewer.clone(), properties.clone())),
            usual("layout.place", beside(0.24, properties, viewer.clone())),
            usual("layout.viewer", viewer),
        ];
        Self { all, current: 1, deleted: None }
    }
}

impl Layouts {
    /// From a file: those that make sense, and the usual ones when there are none.
    pub fn sound(mut self) -> Self {
        self.keep(|l| l.now.is_sound() && l.saved.is_sound());
        self.bring_up();
        if self.all.is_empty() {
            return Self::default();
        }
        self.current = self.current.min(self.all.len() - 1);
        self
    }

    /// The open one stays open, or else what stood after it.
    fn keep(&mut self, stays: impl Fn(&Layout) -> bool) {
        self.current = self.all.iter().take(self.current).filter(|l| stays(l)).count();
        self.all.retain(stays);
    }

    /// Files from before Cut came, and from when Edit had a layout of its own that was nearly like Animate. What he has
    /// done himself stays.
    fn bring_up(&mut self) {
        let mut is_old = false;
        for layout in &mut self.all {
            let Name::Word(word) = &layout.name else { continue };
            if let Some((_, now)) = RENAMED.iter().find(|(before, _)| **before == **word) {
                layout.name = Name::Word((*now).into());
                is_old = true;
            }
        }
        if is_old {
            self.all.insert(0, cut());
            self.current += 1;
        }
        let side_by_side = Node::split(true, 0.76, Node::area(Panel::Viewer), Node::area(Panel::Properties));
        let look = usual("layout.look", over_the_timeline(0.6, side_by_side));
        let was_open = self.all.get(self.current) == Some(&look);
        self.keep(|l| *l != look);
        let animate = Name::Word("layout.animate".into());
        if let Some(near) = self.all.iter().position(|l| was_open && l.name == animate) {
            self.current = near;
        }
    }

    /// For the file. The way back is only for as long as the app is open.
    pub fn without_steps(&self) -> Self {
        let bare = |l: &Layout| Layout { saved: l.saved.clone(), ..Layout::new(l.name.clone(), l.now.clone()) };
        Self { all: self.all.iter().map(bare).collect(), current: self.current, deleted: None }
    }

    pub fn all(&self) -> &[Layout] {
        &self.all
    }

    pub fn current_place(&self) -> usize {
        self.current
    }

    /// There is always one: nothing takes the last away.
    pub fn current(&mut self) -> &mut Layout {
        if self.all.is_empty() {
            *self = Self::default();
        }
        self.current = self.current.min(self.all.len() - 1);
        &mut self.all[self.current]
    }

    pub fn open(&mut self, n: usize) {
        self.current = n.min(self.all.len().saturating_sub(1));
    }

    pub fn save(&mut self) {
        let layout = self.current();
        layout.saved = layout.now.clone();
    }

    pub fn revert(&mut self) {
        let layout = self.current();
        let saved = layout.saved.clone();
        layout.change(LayoutStep::Revert, |now| {
            *now = saved;
            true
        });
    }

    /// The current one as it is now, under a new name beside it.
    pub fn save_as_new(&mut self) {
        let now = self.current().now.clone();
        let name = Name::next("layout", self.all.iter().map(|l| &l.name));
        self.current += 1;
        self.all.insert(self.current, Layout::new(name, now));
    }

    pub fn can_delete(&self) -> bool {
        self.all.len() > 1
    }

    pub fn delete(&mut self) {
        if self.can_delete() {
            let layout = self.all.remove(self.current);
            self.deleted = Some(Deleted { place: self.current, layout, steps: self.steps() });
            self.current = self.current.min(self.all.len() - 1);
        }
    }

    fn steps(&self) -> usize {
        self.all.iter().map(|l| l.before.len()).sum()
    }

    /// The last thing he did was to delete one.
    fn has_just_deleted(&self) -> bool {
        self.deleted.as_ref().is_some_and(|d| d.steps == self.steps())
    }

    pub fn can_undo(&mut self) -> bool {
        self.has_just_deleted() || self.current().can_undo()
    }

    /// The last step with the panels, or the layout he deleted after it.
    pub fn undo(&mut self) {
        if self.has_just_deleted()
            && let Some(Deleted { place, layout, .. }) = self.deleted.take()
        {
            self.current = place.min(self.all.len());
            self.all.insert(self.current, layout);
            return;
        }
        self.current().undo();
    }

    pub fn rename(&mut self, n: usize, name: &str) {
        let name = name.trim();
        if let (Some(layout), false) = (self.all.get_mut(n), name.is_empty()) {
            layout.name = Name::own(name);
        }
    }

    /// `order` = where each of them was before.
    pub fn reorder(&mut self, order: &[usize]) {
        let sorted: Vec<_> = order.iter().filter_map(|n| self.all.get(*n).cloned()).collect();
        if sorted.len() == self.all.len() {
            self.current = order.iter().position(|n| *n == self.current).unwrap_or(0);
            self.all = sorted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layout_has_its_own_way_back() {
        let mut all = Layouts::default();
        assert!(all.current().change(LayoutStep::Close, |a| a.close(Panel::Timeline)));
        assert!(!all.current().change(LayoutStep::Close, |_| true), "nothing changed, no step");
        let first = all.current_place();
        all.open(first + 1);
        assert!(!all.current().can_undo());
        all.open(first);
        all.current().undo();
        assert_eq!(all.current().now, Layouts::default().current().now);
        assert!(all.current().can_redo());
        all.current().redo();
        assert_eq!(all.current().now.count(), 2);
    }

    #[test]
    fn a_saved_layout_can_be_gone_back_to() {
        let mut all = Layouts::default();
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Timeline));
        all.save();
        assert!(!all.current().is_changed());
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Viewer));
        assert!(all.current().is_changed());
        all.revert();
        assert_eq!(all.current().now.count(), 2);
        assert!(all.current().can_undo(), "going back is a step too");
    }

    #[test]
    fn new_ones_get_the_lowest_free_number() {
        let mut all = Layouts::default();
        all.save_as_new();
        all.save_as_new();
        assert_eq!((all.all().len(), all.current_place()), (6, 3));
        all.rename(2, "  Mine ");
        all.rename(3, " ");
        assert_eq!(all.all()[2].name, Name::own("Mine"));
        all.save_as_new();
        assert_eq!(all.current().name, Name::next("layout", std::iter::empty()));
    }

    #[test]
    fn a_deleted_layout_comes_back_as_it_was() {
        let mut all = Layouts::default();
        all.open(3);
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Timeline));
        let before = all.clone();
        all.delete();
        assert!(all.can_undo() && all.all().len() == 3);
        all.undo();
        assert_eq!(all, before);
        all.undo();
        assert!(!all.current().is_changed(), "then the step before it");
        // What he did after it goes first.
        all.delete();
        all.open(2);
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Viewer));
        all.undo();
        assert_eq!((all.all().len(), all.can_undo()), (3, true));
        all.undo();
        assert_eq!(all.all().len(), 4);
    }

    #[test]
    fn the_last_layout_stays() {
        let mut all = Layouts::default();
        (0..5).for_each(|_| all.delete());
        assert_eq!((all.all().len(), all.can_delete()), (1, false));
    }

    fn word(word: &str) -> Name {
        Name::Word(word.into())
    }

    fn names(all: &Layouts) -> Vec<Name> {
        all.all().iter().map(|l| l.name.clone()).collect()
    }

    #[test]
    fn old_layouts_keep_what_he_did_to_them_and_cut_comes_first() {
        let old = |name: Name, panel| Layout::new(name, Arrangement::of(Node::area(panel)));
        let all = [
            old(word("layout.edit"), Panel::Nodes),
            old(word("layout.panel_left"), Panel::Viewer),
            old(Name::own("Mine"), Panel::Media),
        ];
        let mut all = Layouts { all: all.into(), current: 2, deleted: None }.sound();
        assert_eq!(names(&all), [word("layout.cut"), word("layout.animate"), word("layout.place"), Name::own("Mine")]);
        assert_eq!(all.current().name, Name::own("Mine"), "the one he had open");
        assert_eq!(all.all()[1].now, Arrangement::of(Node::area(Panel::Nodes)));
        assert_eq!(all.clone().sound(), all, "once is enough");
        // Without any of those from the start he has put it up himself: nothing is added.
        let own = Layouts { all: vec![old(Name::own("Mine"), Panel::Media)], current: 0, deleted: None };
        assert_eq!(own.clone().sound(), own);
    }

    #[test]
    fn look_goes_away_only_when_he_has_done_nothing_to_it() {
        let above = Node::split(true, 0.76, Node::area(Panel::Viewer), Node::area(Panel::Properties));
        let mut all = Layouts::default();
        all.all.insert(1, usual("layout.look", over_the_timeline(0.6, above)));
        all.open(4);
        let mut now = all.clone().sound();
        assert_eq!((names(&now), now.current().name.clone()), (names(&Layouts::default()), word("layout.viewer")));
        all.open(1);
        assert_eq!(all.clone().sound().current().name, word("layout.animate"), "the one that is nearly the same");
        let mut moved = all.clone();
        moved.reorder(&[1, 0, 2, 3, 4]);
        assert_eq!(moved.sound().current().name, word("layout.animate"), "wherever it stands");
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Timeline));
        let all = all.without_steps();
        assert_eq!(all.clone().sound(), all);
        let mut renamed = all;
        renamed.revert();
        renamed.rename(1, "Mine");
        assert_eq!(renamed.without_steps().sound().all().len(), 5);
    }

    #[test]
    fn the_open_one_stays_open_when_they_are_sorted() {
        let mut all = Layouts::default();
        all.open(3);
        all.reorder(&[0, 3, 1, 2]);
        assert_eq!((all.current_place(), all.current().now.count()), (1, 1));
    }

    #[test]
    fn a_file_with_nonsense_gives_the_usual_layouts() {
        let mut all = Layouts::default();
        for layout in &mut all.all {
            layout.now.root = Node::split(true, 9.0, Node::area(Panel::Viewer), Node::area(Panel::Viewer));
        }
        assert_eq!(all.sound(), Layouts::default());
    }
}
