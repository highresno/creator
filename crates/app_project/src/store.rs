//! Holds the project and its one history. Ctrl+Z follows the order things were done in, across every panel and comp.

use crate::check::check;
use crate::check_change::check_change;
use crate::project::MovedMedia;
use crate::{Address, CompId, Edit, EditError, GraphId, LayerId, Project, Runner, Value};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// So many steps back are kept. Each of them may hold much that is nowhere else.
const MOST_STEPS: usize = 5_000;

/// What was open, where the playhead stood and what was picked, so undo and redo can show where something happened.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Place {
    pub comp: Option<CompId>,
    pub graph: Option<GraphId>,
    pub frame: Frame,
    pub picked: BTreeSet<LayerId>,
    /// Those that were alone.
    pub solo: BTreeSet<LayerId>,
}

/// Something he has asked another to do in the app: an AI. All it changes is one step, however many changes it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub number: u64,
    /// In words, for him.
    pub name: Arc<str>,
}

/// One thing that was done. `name` is a code name; the words are in `app_labels`.
#[derive(Debug, Clone)]
pub struct Step {
    pub name: &'static str,
    /// Whose it is, when he did not do it himself.
    pub request: Option<Request>,
    before: Place,
    after: Place,
    /// No other step has this number.
    number: u64,
    /// Joined with the next one that has the same number.
    join: Option<u64>,
    other: Arc<Project>,
}

impl Step {
    /// Where he was before it, and after it.
    pub fn places(&self) -> [&Place; 2] {
        [&self.before, &self.after]
    }
}

#[derive(Debug)]
struct Drag {
    name: &'static str,
    place: Place,
    before: Arc<Project>,
}

/// A new number for each project that is opened or begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreId(u64);

impl Default for StoreId {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Debug, Default)]
pub struct Store {
    id: StoreId,
    now: Arc<Project>,
    done: Vec<Step>,
    /// So many were there before them, and are forgotten.
    forgotten: usize,
    undone: Vec<Step>,
    drag: Option<Drag>,
    revision: u64,
    /// Goes up each time something is remembered, also when it joins the step before.
    made: u64,
    /// How many steps there were when the playhead came to where it stands.
    here_since: usize,
    /// Nothing was held in this revision.
    let_go_at: Option<u64>,
    /// What had to be changed in the file that was opened: code names of values.
    repaired: Vec<String>,
    /// What is done now is done for this one.
    request: Option<Request>,
    runner: Runner,
}

impl Store {
    /// Starts with a project from a file, with an empty history. Refused when it does not hang together. Values the
    /// file does not have, or that are outside what this version allows, are put right first (`repaired`).
    pub fn open(mut project: Project) -> Result<Self, EditError> {
        let repaired = Edit::new(&mut project).modernise()?;
        project.homes = Arc::new(check(&project)?);
        Ok(Self { now: Arc::new(project), repaired, ..Self::default() })
    }

    /// What runs the code in values, so that a change can keep something where he sees it.
    pub fn run_expressions(&mut self, runner: Runner) {
        self.runner = runner;
    }

    /// Ids of things only mean something in the store they come from.
    pub fn id(&self) -> StoreId {
        self.id
    }

    pub fn repaired(&self) -> &[String] {
        &self.repaired
    }

    /// The project as it is now, a running drag included. Keep the `Arc` as long as you like; it never changes.
    pub fn project(&self) -> &Arc<Project> {
        &self.now
    }

    /// Goes up with every change, so others can see that something is new.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// One action, one undo step. When `change` fails or the result does not hang together, nothing has happened.
    /// A change that changed nothing leaves no step.
    pub fn edit<T>(
        &mut self,
        name: &'static str,
        place: Place,
        change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        self.edit_joined(name, place, None, change)
    }

    /// Like `edit`, but steps with the same `join` right after each other become one: a held arrow key, a wheel being
    /// turned. Use a new number each time the key goes down.
    pub fn edit_joined<T>(
        &mut self,
        name: &'static str,
        place: Place,
        join: Option<u64>,
        change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        if self.drag.is_some() {
            return Err(EditError::Busy);
        }
        let before = Arc::clone(&self.now);
        let (after, result) = changed(&before, &self.runner, change)?;
        self.show(after);
        self.remember(name, place, join, before);
        Ok(result)
    }

    /// The playhead stands on another frame. What he changed between keys there without giving it one is gone; that is
    /// no step. Not while he drags: then it waits for the next time.
    pub fn playhead_moved(&mut self) {
        if self.request.is_some() {
            return;
        }
        self.here_since = self.steps();
        if self.drag.is_some() || self.let_go_at == Some(self.revision) {
            return;
        }
        let kept = self.without_held();
        if !Arc::ptr_eq(&kept, &self.now) {
            // To take back a step that only made what is gone now would change nothing he can see.
            while self.done.last().is_some_and(|step| let_go(&step.other).same_content(&kept)) {
                self.done.pop();
            }
            self.here_since = self.steps();
            self.show(Arc::unwrap_or_clone(kept));
        }
        self.let_go_at = Some(self.revision);
    }

    /// Until it is given `None`, all that is changed is part of this request, and the playhead that moves is not his. He
    /// may do something in between: then the request has a step on both sides of it.
    pub fn work_for(&mut self, request: Option<Request>) {
        self.request = request;
    }

    /// Whose the last step is.
    pub fn last_request(&self) -> Option<&Request> {
        self.done.last()?.request.as_ref()
    }

    /// Is there something of this request that undo can take back?
    pub fn has_done(&self, request: u64) -> bool {
        self.done.iter().any(|s| s.request.as_ref().is_some_and(|r| r.number == request))
    }

    /// The project as a film shows it: what is only held between keys is not in it.
    pub fn without_held(&self) -> Arc<Project> {
        let_go(&self.now)
    }

    /// What a value showed when the playhead came to this frame. Of a thing made since then: when it was just made.
    pub fn value_before(&self, at: &Address, frame: Frame) -> Option<Value> {
        let since = self.since(self.here_since)?;
        since.iter().find_map(|step| Some(step.other.prop_or_new(at)?.keyed_value(frame.0 as f64)))
    }

    /// What would come of a change, without making it: to know if a button is grey.
    pub fn would<T>(&self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        changed(&self.now, &self.runner, change).map(|(_, result)| result)
    }

    /// The project as it would be after a change, to look at. Nothing is made and nothing is remembered.
    pub fn tried<T>(
        &self,
        change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>,
    ) -> Result<Arc<Project>, EditError> {
        changed(&self.now, &self.runner, change).map(|(project, _)| Arc::new(project))
    }

    /// A change that goes on for a while (dragging, scrubbing, a colour picker): live, but one step in the end.
    pub fn begin_drag(&mut self, name: &'static str, place: Place) -> Result<(), EditError> {
        if self.drag.is_some() {
            return Err(EditError::Busy);
        }
        self.drag = Some(Drag { name, place, before: Arc::clone(&self.now) });
        Ok(())
    }

    /// The drag as it is now. `change` always starts from how things were when the drag began, so turning back is
    /// lossless and nothing adds up on the way.
    pub fn drag<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        let before = Arc::clone(&self.drag.as_ref().ok_or(EditError::NoDrag)?.before);
        let (after, result) = changed(&before, &self.runner, change)?;
        // It is asked in every frame, also while he holds still. Then there is nothing new to draw.
        if after.next_id > self.now.next_id || !after.same_content(&self.now) {
            self.show(after);
        }
        Ok(result)
    }

    /// Let go: the drag becomes one step.
    pub fn end_drag(&mut self) -> Result<(), EditError> {
        let drag = self.drag.take().ok_or(EditError::NoDrag)?;
        self.remember(drag.name, drag.place, None, drag.before);
        Ok(())
    }

    /// Right-click or Esc: as if it never began.
    pub fn cancel_drag(&mut self) -> Result<(), EditError> {
        let drag = self.drag.take().ok_or(EditError::NoDrag)?;
        self.go_to(&drag.before);
        Ok(())
    }

    /// Files were moved on the disk. That is so whatever he takes back or does again, so it is no step: every project undo
    /// and redo can go to knows the new places. `find` gives the new path of a file that was moved.
    pub fn files_moved(&mut self, find: impl Fn(&str) -> Option<String>) {
        let mut known = MovedMedia::default();
        let mut follow = |project: &mut Arc<Project>| {
            let mut new = Project::clone(project);
            let moved = new.follow_files(&find, &mut known);
            if moved {
                *project = Arc::new(new);
            }
            moved
        };
        let steps = self.done.iter_mut().chain(&mut self.undone);
        steps.for_each(|step| _ = follow(&mut step.other));
        if let Some(drag) = &mut self.drag {
            follow(&mut drag.before);
        }
        if follow(&mut self.now) {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// The step undo would take back, to say later that something belongs to it: see `fill_in`.
    pub fn last_step(&self) -> Option<u64> {
        self.done.last().map(|step| step.number)
    }

    /// Something that step set going has found out more. It belongs to what he did then and is no step of its own, so
    /// everything since has it too. `false` = the step was taken back: nobody waits for it any more. Not while he drags.
    pub fn fill_in(&mut self, step: u64, at: &Address, change: impl Fn(&mut Value)) -> bool {
        let Some(since) = self.done.iter().position(|s| s.number == step) else { return false };
        let fill = |project: &mut Arc<Project>| {
            let mut new = Project::clone(project);
            let done = Edit::new(&mut new).prop(at).map(|prop| change(&mut prop.base));
            if done.is_ok() && check_change(project, &new).is_ok() {
                *project = Arc::new(new);
            }
        };
        self.done.iter_mut().skip(since + 1).for_each(|step| fill(&mut step.other));
        if let Some(drag) = &mut self.drag {
            fill(&mut drag.before);
        }
        fill(&mut self.now);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The name of the drag that goes on, when it has changed the value at `at`.
    pub fn drag_that_changes(&self, at: &Address) -> Option<&'static str> {
        let drag = self.drag.as_ref()?;
        (drag.before.prop(at) != self.now.prop(at)).then_some(drag.name)
    }

    /// The step undo would take back.
    pub fn next_undo(&self) -> Option<&Step> {
        self.done.last()
    }

    pub fn next_redo(&self) -> Option<&Step> {
        self.undone.last()
    }

    /// Another number: something was done, whether undo has a new step for it or it joined the last one. What is only held
    /// between keys, undo and redo change the revision and not this.
    pub fn made(&self) -> u64 {
        self.made
    }

    /// Says what is open after the last step, when that step changed it (a new comp is opened). Redo goes there.
    pub fn moved_to(&mut self, place: Place) {
        if let Some(step) = self.done.last_mut().filter(|_| self.undone.is_empty()) {
            step.after = place;
        }
    }

    /// Takes back the last thing done and says where it was. Never in the middle of a drag.
    pub fn undo(&mut self) -> Option<Place> {
        if self.drag.is_some() {
            return None;
        }
        let step = self.done.pop()?;
        self.here_since = self.here_since.min(self.steps());
        let step = self.swap(step);
        let place = step.before.clone();
        self.undone.push(step);
        Some(place)
    }

    pub fn redo(&mut self) -> Option<Place> {
        if self.drag.is_some() {
            return None;
        }
        let step = self.undone.pop()?;
        let step = self.swap(step);
        let place = step.after.clone();
        self.done.push(step);
        Some(place)
    }

    /// How many things were done, those that undo no longer has among them.
    pub fn steps(&self) -> usize {
        self.forgotten + self.done.len()
    }

    /// What was done after the first `before` steps. `None` when some of it is forgotten.
    fn since(&self, before: usize) -> Option<&[Step]> {
        self.done.get(before.checked_sub(self.forgotten)?..)
    }

    /// Is all that was done after the first `before` steps one of `names`?
    pub fn can_forget(&self, before: usize, names: &[&str]) -> bool {
        let new = self.since(before).filter(|_| self.drag.is_none());
        new.is_some_and(|new| new.iter().all(|step| names.contains(&step.name)))
    }

    /// Takes back all that was done after the first `before` steps, and redo does not have it either: something he began
    /// on came to nothing. Says where it was.
    pub fn forget_since(&mut self, before: usize) -> Option<Place> {
        let mut place = None;
        while self.steps() > before {
            place = Some(self.undo()?);
        }
        if place.is_some() {
            self.undone.clear();
        }
        place
    }

    fn swap(&mut self, step: Step) -> Step {
        let now = Arc::clone(&self.now);
        self.go_to(&step.other);
        Step { other: now, join: None, ..step }
    }

    fn remember(&mut self, name: &'static str, place: Place, join: Option<u64>, before: Arc<Project>) {
        if before.same_content(&self.now) {
            return;
        }
        self.tidy_tracks(&before);
        let request = self.request.clone();
        let joins = join.is_some()
            && self.undone.is_empty()
            && self.done.last().is_some_and(|s| s.join == join && s.request.is_none());
        let goes_on = request.is_some() && self.last_request() == request.as_ref();
        if !(joins && request.is_none()) && !goes_on {
            let number = self.made + 1;
            self.done.push(Step { name, request, number, before: place.clone(), after: place, join, other: before });
            if self.done.len() > MOST_STEPS {
                self.done.remove(0);
                self.forgotten += 1;
            }
        }
        self.undone.clear();
        self.made += 1;
    }

    /// Part of the step that left them empty. Not while someone builds something in several steps.
    fn tidy_tracks(&mut self, before: &Project) {
        if self.request.is_some() {
            return;
        }
        let mut tidy = Project::clone(&self.now);
        if Edit::new(&mut tidy).drop_empty_tracks(before) == Ok(true) {
            self.show(tidy);
        }
    }

    /// Back to an earlier project, but ids that were used stay used.
    fn go_to(&mut self, project: &Arc<Project>) {
        let mut target = Project::clone(project);
        target.next_id = target.next_id.max(self.now.next_id);
        self.show(target);
    }

    fn show(&mut self, mut project: Project) {
        project.next_id = project.next_id.max(self.now.next_id);
        self.now = Arc::new(project);
        self.revision = self.revision.wrapping_add(1);
    }
}

fn let_go(project: &Arc<Project>) -> Arc<Project> {
    let mut own = Project::clone(project);
    match Edit::new(&mut own).let_go_of_held() {
        Ok(true) => Arc::new(own),
        _ => Arc::clone(project),
    }
}

fn changed<T>(
    before: &Project,
    runner: &Runner,
    change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>,
) -> Result<(Project, T), EditError> {
    let mut project = before.clone();
    let mut edit = Edit { runner: runner.clone(), ..Edit::new(&mut project) };
    let result = change(&mut edit)?;
    edit.settle_graphs(Some(before));
    edit.settle_comps(Some(before));
    edit.settle_firsts(Some(before));
    let (freed, updated) = (std::mem::take(&mut edit.freed), std::mem::take(&mut edit.updated));
    // One table for as many steps as it is right for.
    let homes = check_change(before, &project)?;
    project.homes = if homes == before.homes { Arc::clone(&before.homes) } else { homes };
    locked_are_left_alone(before, &project, (&freed, &updated))?;
    crate::edit::linked_are_left_alone(before, &project, &updated)?;
    Ok((project, result))
}

/// A layer on a locked track is never changed, whoever asks. Only setting it free from something that goes is allowed.
/// Another version of a linked comp is another comp.
fn locked_are_left_alone(
    before: &Project,
    after: &Project,
    (freed, updated): (&BTreeSet<LayerId>, &BTreeSet<crate::Thing>),
) -> Result<(), EditError> {
    let comps = before
        .comps()
        .filter(|c| !updated.contains(&crate::Thing::Comp(c.id)))
        .filter_map(|c| Some((c, after.comp(c.id)?)));
    for (old, new) in comps.filter(|(old, new)| !Arc::ptr_eq(old, new)) {
        for track in old.tracks.iter().filter(|t| t.locked) {
            if new.track(track.id).is_some_and(|t| !t.locked) {
                continue;
            }
            for layer in old.layers().filter(|l| l.track == track.id && !freed.contains(&l.id)) {
                let same = new.layer(layer.id).is_some_and(|l| Arc::ptr_eq(l, layer) || l == layer);
                if !same {
                    return Err(EditError::Locked);
                }
            }
        }
    }
    Ok(())
}
