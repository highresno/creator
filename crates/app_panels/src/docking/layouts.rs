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

impl Default for Layouts {
    /// Those of the prototype.
    fn default() -> Self {
        let own = |label: &str, root| Layout::new(Name::Word(label.into()), Arrangement::of(root));
        let over_the_timeline = |part, left, right| {
            Node::split(false, 0.68, Node::split(true, part, left, right), Node::area(Panel::Timeline))
        };
        let (viewer, properties) = (Node::area(Panel::Viewer), Node::area(Panel::Properties));
        let all = vec![
            own("layout.edit", over_the_timeline(0.76, viewer.clone(), properties.clone())),
            own("layout.panel_left", over_the_timeline(0.24, properties, viewer.clone())),
            own("layout.viewer_only", viewer),
        ];
        Self { all, current: 0, deleted: None }
    }
}

impl Layouts {
    /// From a file: those that make sense, and the usual ones when there are none.
    pub fn sound(mut self) -> Self {
        self.all.retain(|l| l.now.is_sound() && l.saved.is_sound());
        if self.all.is_empty() {
            return Self::default();
        }
        self.current = self.current.min(self.all.len() - 1);
        self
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

    /// Not the last one.
    pub fn delete(&mut self) {
        if self.all.len() > 1 {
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
        all.open(1);
        assert!(!all.current().can_undo());
        all.open(0);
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
        assert_eq!((all.all().len(), all.current_place()), (5, 2));
        all.rename(1, "  Mine ");
        all.rename(2, " ");
        assert_eq!(all.all()[1].name, Name::own("Mine"));
        all.save_as_new();
        assert_eq!(all.current().name, Name::next("layout", std::iter::empty()));
    }

    #[test]
    fn a_deleted_layout_comes_back_as_it_was() {
        let mut all = Layouts::default();
        all.open(1);
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Timeline));
        let before = all.clone();
        all.delete();
        assert!(all.can_undo() && all.all().len() == 2);
        all.undo();
        assert_eq!(all, before);
        all.undo();
        assert!(!all.current().is_changed(), "then the step before it");
        // What he did after it goes first.
        all.delete();
        all.open(0);
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Viewer));
        all.undo();
        assert_eq!((all.all().len(), all.can_undo()), (2, true));
        all.undo();
        assert_eq!(all.all().len(), 3);
    }

    #[test]
    fn the_last_layout_stays() {
        let mut all = Layouts::default();
        (0..5).for_each(|_| all.delete());
        assert_eq!(all.all().len(), 1);
    }

    #[test]
    fn the_open_one_stays_open_when_they_are_sorted() {
        let mut all = Layouts::default();
        all.open(2);
        all.reorder(&[2, 0, 1]);
        assert_eq!((all.current_place(), all.current().now.count()), (0, 1));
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
