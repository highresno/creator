//! Which comps are open, as tabs. A tab is only a way to look: closing one never removes the comp, and none of this is an
//! undo step.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_project::{CompId, LayerId};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};

/// The open comps in the order of their tabs, and how each was left.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tabs {
    open: Vec<CompId>,
    left: BTreeMap<CompId, Left>,
}

/// Where he was in a comp when he went to another.
#[derive(Debug, Clone, PartialEq)]
struct Left {
    frame: Frame,
    picked: BTreeSet<LayerId>,
    active: Option<LayerId>,
}

type Check = fn(&App) -> Result<(), Reason>;
type Go = fn(&mut App);

pub fn commands() -> Vec<Command> {
    let mut out = vec![
        view("comp.close", Need::Comp, |app| {
            let current = app.session.comp;
            app.close_comps(|c| Some(c) == current);
        }),
        view("comp.close_others", Need::Check(others_open), |app| {
            let current = app.session.comp;
            app.close_comps(|c| Some(c) != current);
        }),
        view("comp.close_all", Need::Comp, |app| app.close_comps(|_| true)),
    ];
    let tabs: [(Check, Go); 9] = [
        (is_there::<0>, go::<0>),
        (is_there::<1>, go::<1>),
        (is_there::<2>, go::<2>),
        (is_there::<3>, go::<3>),
        (is_there::<4>, go::<4>),
        (is_there::<5>, go::<5>),
        (is_there::<6>, go::<6>),
        (is_there::<7>, go::<7>),
        (is_there::<8>, go::<8>),
    ];
    for (i, (need, go)) in tabs.into_iter().enumerate() {
        out.push(view(&format!("comp.tab_{}", i + 1), Need::Check(need), go).only_a_key());
    }
    out
}

fn view(id: &str, need: Need, run: impl Fn(&mut App) + Send + Sync + 'static) -> Command {
    Command::new(id, need, ActsOn::NotLayers, move |app| {
        run(app);
        Ok(())
    })
}

fn others_open(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(app.open_comps().len() > 1, "only_tab")
}

fn is_there<const TAB: usize>(app: &App) -> Result<(), Reason> {
    let tab = app.open_comps().get(TAB).copied();
    when(tab.is_some(), "no_such_tab")?;
    when(tab != app.session.comp, "already_there")
}

fn go<const TAB: usize>(app: &mut App) {
    if let Some(comp) = app.open_comps().get(TAB) {
        app.open_comp(*comp);
    }
}

impl App {
    /// The tabs, from the left. The comp he is in always has one.
    pub fn open_comps(&self) -> Vec<CompId> {
        let there = |id: &CompId| self.store.project().comp(*id).is_some();
        let mut open: Vec<_> = self.session.tabs.open.iter().copied().filter(there).collect();
        open.extend(self.session.comp.filter(there).filter(|c| !open.contains(c)));
        open
    }

    /// Shows a comp as he left it, or from its start.
    pub fn open_comp(&mut self, comp: CompId) {
        if self.session.comp == Some(comp) {
            return;
        }
        self.session.tabs.open = self.open_comps();
        if let Some(from) = self.session.comp {
            let left =
                Left { frame: self.session.frame, picked: self.session.picked.clone(), active: self.session.active };
            self.session.tabs.left.insert(from, left);
        }
        let start = self.store.project().comp(comp).map(|c| c.range.start);
        let left = self.session.tabs.left.remove(&comp);
        self.solo(BTreeSet::new());
        self.pick([]);
        (self.session.comp, self.session.playing) = (Some(comp), false);
        self.go_to(left.as_ref().map(|l| l.frame).or(start).unwrap_or_default());
        if let Some(left) = left {
            self.pick(left.picked);
            self.session.active = left.active;
        }
        self.session.tabs.open = self.open_comps();
        self.keep_route();
    }

    /// The frame he was on in a comp that is not in front.
    pub(crate) fn left_at(&self, comp: CompId) -> Frame {
        let start = || self.store.project().comp(comp).map(|c| c.range.start);
        self.session.tabs.left.get(&comp).map(|l| l.frame).or_else(start).unwrap_or_default()
    }

    /// The comp he is in is followed by the one to its right, else to its left.
    pub fn close_comps(&mut self, closes: impl Fn(CompId) -> bool) {
        let open = self.open_comps();
        let at = open.iter().position(|c| Some(*c) == self.session.comp).unwrap_or(0);
        let (before, after) = open.split_at(at);
        let next = after.iter().chain(before.iter().rev()).copied().find(|c| !closes(*c));
        match next {
            Some(next) => self.open_comp(next),
            None => {
                self.pick([]);
                (self.session.comp, self.session.playing) = (None, false);
            }
        }
        self.session.tabs.open = open.into_iter().filter(|c| !closes(*c)).collect();
    }

    /// The tabs in another order, after a drag, or from last time.
    pub fn set_open_comps(&mut self, open: Vec<CompId>) {
        self.session.tabs.open = open;
        self.session.tabs.open = self.open_comps();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    fn three() -> (App, Registry, Vec<CompId>) {
        let (mut app, commands) = (App::default(), Registry::default());
        (0..3).for_each(|_| commands.run("comp.new", &mut app).unwrap());
        let open = app.open_comps();
        (app, commands, open)
    }

    #[test]
    fn closing_a_tab_goes_to_the_next_and_keeps_the_comp() {
        let (mut app, commands, all) = three();
        app.open_comp(all[1]);
        commands.run("comp.close", &mut app).unwrap();
        assert_eq!((app.open_comps(), app.session.comp), (vec![all[0], all[2]], Some(all[2])));
        commands.run("comp.close", &mut app).unwrap();
        assert_eq!(app.session.comp, Some(all[0]));
        commands.run("comp.close_all", &mut app).unwrap();
        assert_eq!((app.open_comps(), app.session.comp), (vec![], None));
        assert_eq!(app.store.project().comps().count(), 3);
    }

    #[test]
    fn a_comp_is_as_he_left_it() {
        let (mut app, commands, all) = three();
        commands.run("layer.new_solid", &mut app).unwrap();
        app.go_to(Frame(40));
        commands.run("comp.tab_1", &mut app).unwrap();
        assert_eq!((app.session.comp, app.session.frame, app.selected().len()), (Some(all[0]), Frame(0), 0));
        commands.run("comp.tab_3", &mut app).unwrap();
        assert_eq!((app.session.frame, app.selected().len()), (Frame(40), 1));
    }

    #[test]
    fn undo_of_a_new_comp_takes_its_tab_away() {
        let (mut app, commands, all) = three();
        commands.run("edit.undo", &mut app).unwrap();
        assert_eq!(app.open_comps(), all[..2]);
        assert!(app.session.comp.is_some_and(|c| all[..2].contains(&c)));
    }
}
