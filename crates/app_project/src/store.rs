//! Holds the project and its one history. Ctrl+Z follows the order things were done in, across every panel and comp.

use crate::check::check;
use crate::{CompId, Edit, EditError, Project};
use std::sync::Arc;

/// Where a step was made, so undo can show it before it takes it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub comp: Option<CompId>,
}

/// One thing that was done. `name` is a code name; the words are in `app_labels`.
#[derive(Debug, Clone)]
pub struct Step {
    pub name: &'static str,
    pub place: Place,
    other: Arc<Project>,
}

#[derive(Debug)]
struct Drag {
    name: &'static str,
    place: Place,
    before: Arc<Project>,
}

#[derive(Debug, Default)]
pub struct Store {
    now: Arc<Project>,
    done: Vec<Step>,
    undone: Vec<Step>,
    drag: Option<Drag>,
    revision: u64,
}

impl Store {
    /// Starts with a project from a file, with an empty history. Refused when it does not hang together.
    /// Values the file does not have yet, because they came to the app later, get their default.
    pub fn open(mut project: Project) -> Result<Self, EditError> {
        Edit { project: &mut project }.add_missing_values();
        check(&project)?;
        Ok(Self { now: Arc::new(project), ..Self::default() })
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
        if self.drag.is_some() {
            return Err(EditError::Busy);
        }
        let before = Arc::clone(&self.now);
        let (after, result) = changed(&before, change)?;
        self.show(after);
        self.remember(name, place, before);
        Ok(result)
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
        let (after, result) = changed(&before, change)?;
        self.show(after);
        Ok(result)
    }

    /// Let go: the drag becomes one step.
    pub fn end_drag(&mut self) -> Result<(), EditError> {
        let drag = self.drag.take().ok_or(EditError::NoDrag)?;
        self.remember(drag.name, drag.place, drag.before);
        Ok(())
    }

    /// Right-click or Esc: as if it never began.
    pub fn cancel_drag(&mut self) -> Result<(), EditError> {
        let drag = self.drag.take().ok_or(EditError::NoDrag)?;
        self.go_to(&drag.before);
        Ok(())
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The step undo would take back.
    pub fn next_undo(&self) -> Option<&Step> {
        self.done.last()
    }

    pub fn next_redo(&self) -> Option<&Step> {
        self.undone.last()
    }

    /// Takes back the last thing done and says where it was. Never in the middle of a drag.
    pub fn undo(&mut self) -> Option<Place> {
        if self.drag.is_some() {
            return None;
        }
        let step = self.done.pop()?;
        let back = self.swap(step);
        let place = back.place;
        self.undone.push(back);
        Some(place)
    }

    pub fn redo(&mut self) -> Option<Place> {
        if self.drag.is_some() {
            return None;
        }
        let step = self.undone.pop()?;
        let back = self.swap(step);
        let place = back.place;
        self.done.push(back);
        Some(place)
    }

    fn swap(&mut self, step: Step) -> Step {
        let now = Arc::clone(&self.now);
        self.go_to(&step.other);
        Step { other: now, ..step }
    }

    fn remember(&mut self, name: &'static str, place: Place, before: Arc<Project>) {
        if !before.same_content(&self.now) {
            self.done.push(Step { name, place, other: before });
            self.undone.clear();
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

fn changed<T>(
    before: &Project,
    change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>,
) -> Result<(Project, T), EditError> {
    let mut project = before.clone();
    let result = change(&mut Edit { project: &mut project })?;
    check(&project)?;
    Ok((project, result))
}
