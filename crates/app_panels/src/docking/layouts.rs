//! His layouts: named arrangements in the top bar, each with the one he saved and its own way back.

use super::tree::{Arrangement, Node};
use app_commands::Mode;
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
    /// `None` = in both, as all those he makes himself.
    #[serde(default)]
    only_in: Option<Mode>,
    /// The modes where this was the open one when he left them.
    #[serde(default)]
    left_in: Vec<Mode>,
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
    /// `None` = from a file of before there were modes.
    #[serde(default)]
    mode: Option<Mode>,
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
        Self {
            name,
            saved: arrangement.clone(),
            now: arrangement,
            only_in: None,
            left_in: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
            told: None,
        }
    }

    fn is_in(&self, mode: Mode) -> bool {
        self.only_in.is_none_or(|only| only == mode)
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

/// Those there are from the start, as in the prototype.
fn usual(mode: Mode) -> Vec<Layout> {
    let own = |label: &str, root| {
        let layout = Layout::new(Name::Word(label.into()), Arrangement::of(root));
        Layout { only_in: Some(mode), ..layout }
    };
    let (viewer, properties) = (Node::area(Panel::Viewer), Node::area(Panel::Properties));
    let beside = |part, left, right| Node::split(true, part, left, right);
    match mode {
        Mode::Edit => vec![
            own("layout.cut", over_the_timeline(0.5, viewer.clone())),
            own("layout.look", over_the_timeline(0.6, beside(0.76, viewer, properties))),
        ],
        Mode::Composite => vec![
            own("layout.animate", over_the_timeline(0.68, beside(0.76, viewer.clone(), properties.clone()))),
            own("layout.place", over_the_timeline(0.68, beside(0.24, properties, viewer.clone()))),
            own("layout.viewer", viewer),
        ],
    }
}

/// What the layouts were called before there were modes, and are now.
const BEFORE_MODES: [(&str, &str); 3] =
    [("layout.edit", "layout.animate"), ("layout.panel_left", "layout.place"), ("layout.viewer_only", "layout.viewer")];

impl Default for Layouts {
    fn default() -> Self {
        let mode = Mode::default();
        let all: Vec<_> = Mode::ALL.into_iter().flat_map(usual).collect();
        let current = all.iter().position(|l| l.is_in(mode)).unwrap_or(0);
        Self { all, current, mode: Some(mode), deleted: None }
    }
}

impl Layouts {
    /// From a file: those that make sense, and the usual ones when there are none.
    pub fn sound(mut self) -> Self {
        let is_sound = |l: &Layout| l.now.is_sound() && l.saved.is_sound();
        self.current = self.all.iter().take(self.current).filter(|l| is_sound(l)).count();
        self.all.retain(is_sound);
        if self.all.is_empty() {
            return Self::default();
        }
        if self.mode.is_none() {
            self.all.iter_mut().for_each(Self::with_mode);
            self.put_first(usual(Mode::Edit));
            self.mode = Some(Mode::Composite);
        }
        for mode in Mode::ALL {
            if !self.all.iter().any(|l| l.is_in(mode)) {
                self.put_first(usual(mode));
            }
        }
        self.stay_in_mode();
        self
    }

    fn put_first(&mut self, layouts: Vec<Layout>) {
        self.current += layouts.len();
        self.all.splice(0..0, layouts);
    }

    /// One from before there were modes: his own are in both.
    fn with_mode(layout: &mut Layout) {
        let Name::Word(word) = &layout.name else { return };
        if let Some((_, now)) = BEFORE_MODES.iter().find(|(before, _)| **before == **word) {
            layout.name = Name::Word((*now).into());
            layout.only_in = Some(Mode::Composite);
        }
    }

    /// For the file. The way back is only for as long as the app is open.
    pub fn without_steps(&self) -> Self {
        let bare = |l: &Layout| Layout { before: Vec::new(), after: Vec::new(), told: None, ..l.clone() };
        Self { all: self.all.iter().map(bare).collect(), deleted: None, ..*self }
    }

    pub fn mode(&self) -> Mode {
        self.mode.unwrap_or_default()
    }

    /// Those of the mode he is in, by their places among all.
    pub fn in_mode(&self) -> Vec<usize> {
        let mode = self.mode();
        self.all.iter().enumerate().filter(|(_, l)| l.is_in(mode)).map(|(n, _)| n).collect()
    }

    /// The layouts of this mode, with the one he had open there. Gives whether that is new.
    pub fn enter(&mut self, mode: Mode) -> bool {
        let old = self.mode();
        if old == mode {
            return false;
        }
        self.all.iter_mut().for_each(|l| l.left_in.retain(|m| *m != old));
        self.current().left_in.push(old);
        self.mode = Some(mode);
        // The first one, when he has not been there before.
        self.current = self.all.iter().position(|l| l.is_in(mode) && l.left_in.contains(&mode)).unwrap_or(0);
        self.stay_in_mode();
        true
    }

    /// The nearest that is in this mode is the open one.
    fn stay_in_mode(&mut self) {
        let shown = self.in_mode();
        let near = shown.iter().copied().find(|n| *n >= self.current).or(shown.last().copied());
        self.current = near.unwrap_or(0);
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

    /// Not the last one in any mode it is in.
    pub fn can_delete(&self) -> bool {
        let Some(open) = self.all.get(self.current) else { return false };
        let others = |mode: Mode| self.all.iter().enumerate().any(|(n, l)| n != self.current && l.is_in(mode));
        Mode::ALL.into_iter().all(|mode| !open.is_in(mode) || others(mode))
    }

    pub fn delete(&mut self) {
        if self.can_delete() {
            let layout = self.all.remove(self.current);
            self.deleted = Some(Deleted { place: self.current, layout, steps: self.steps() });
            self.stay_in_mode();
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
            let place = place.min(self.all.len());
            let is_here = layout.is_in(self.mode());
            self.all.insert(place, layout);
            self.current = if is_here { place } else { self.current + usize::from(place <= self.current) };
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
        assert_eq!((all.all().len(), all.current_place()), (7, 4));
        all.rename(3, "  Mine ");
        all.rename(4, " ");
        assert_eq!(all.all()[3].name, Name::own("Mine"));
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
        assert!(all.can_undo() && all.all().len() == 4);
        all.undo();
        assert_eq!(all, before);
        all.undo();
        assert!(!all.current().is_changed(), "then the step before it");
        // What he did after it goes first.
        all.delete();
        all.open(2);
        all.current().change(LayoutStep::Close, |a| a.close(Panel::Viewer));
        all.undo();
        assert_eq!((all.all().len(), all.can_undo()), (4, true));
        all.undo();
        assert_eq!(all.all().len(), 5);
    }

    fn names(all: &Layouts) -> Vec<String> {
        all.in_mode().iter().map(|n| app_labels::name(&all.all()[*n].name, None)).collect()
    }

    const EDIT: [&str; 2] = ["layout.cut", "layout.look"];
    const COMPOSITE: [&str; 3] = ["layout.animate", "layout.place", "layout.viewer"];

    /// The words these have now: any of them may change.
    fn words(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| app_labels::text(k).to_owned()).collect()
    }

    #[test]
    fn the_last_layout_stays() {
        let mut all = Layouts::default();
        (0..5).for_each(|_| all.delete());
        assert_eq!(names(&all).len(), 1);
        assert!(!all.can_delete());
        all.enter(Mode::Edit);
        assert_eq!(names(&all), words(&EDIT), "those of the other mode are not his to lose here");
        // One in both modes is not taken away when it is the only one in the other.
        all.save_as_new();
        assert_eq!((names(&all).len(), all.can_delete()), (3, true));
        all.enter(Mode::Composite);
        all.delete();
        assert_eq!((names(&all).len(), all.can_delete()), (1, false));
        all.enter(Mode::Edit);
        assert!(!all.can_delete(), "Composite has only this one");
    }

    #[test]
    fn each_mode_opens_the_layout_he_left() {
        let mut all = Layouts::default();
        assert_eq!(names(&all), words(&COMPOSITE));
        all.open(3);
        assert!(all.enter(Mode::Edit) && !all.enter(Mode::Edit));
        assert_eq!((names(&all), all.current_place()), (words(&EDIT), 0));
        all.open(1);
        all.enter(Mode::Composite);
        assert_eq!(all.current_place(), 3);
        let mut back = all.without_steps().sound();
        assert_eq!((back.mode(), back.current_place()), (Mode::Composite, 3));
        back.enter(Mode::Edit);
        assert_eq!(back.current_place(), 1);
    }

    #[test]
    fn layouts_from_before_the_modes_keep_what_he_did_to_them() {
        let area = |panel| Node::area(panel);
        let old = |name: Name, panel| Layout::new(name, Arrangement::of(area(panel)));
        let word = |word: &str| Name::Word(word.into());
        let all = [
            old(word("layout.edit"), Panel::Nodes),
            old(word("layout.panel_left"), Panel::Viewer),
            old(Name::own("Mine"), Panel::Media),
            old(word("layout.viewer_only"), Panel::Viewer),
        ];
        let mut all = Layouts { all: all.into(), current: 2, mode: None, deleted: None }.sound();
        let with_mine = |mut all: Vec<String>, at| {
            all.insert(at, "Mine".into());
            all
        };
        assert_eq!(names(&all), with_mine(words(&COMPOSITE), 2));
        assert_eq!(all.current().now, Arrangement::of(area(Panel::Media)), "the one he had open");
        assert_eq!(all.all()[2].now, Arrangement::of(area(Panel::Nodes)));
        all.enter(Mode::Edit);
        assert_eq!(names(&all), with_mine(words(&EDIT), 2));
    }

    #[test]
    fn the_open_one_stays_open_when_they_are_sorted() {
        let mut all = Layouts::default();
        all.open(4);
        all.reorder(&[0, 1, 4, 2, 3]);
        assert_eq!((all.current_place(), all.current().now.count()), (2, 1));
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
