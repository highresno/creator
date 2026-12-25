//! Lines to place things by: those over the whole comp (`guide.`) and those pulled out of the rulers (`rguide.`).

use crate::keys::Panel;
use crate::needs::{Reason, when};
use crate::view_cmds::flat_view;
use crate::{ActsOn, App, Command, Guide, Need, ViewRequest};
use app_project::{Axis, EditError, RulerGuide, RulerGuideId};

pub fn commands() -> Vec<Command> {
    let mut all: Vec<_> = Guide::ALL.into_iter().map(turn).collect();
    all.extend([
        Command::looks("guide.off", Need::Check(some_guide), |app| app.session.view.guides.clear()),
        add("rguide.add_horizontal", Axis::Y),
        add("rguide.add_vertical", Axis::X),
        Command::looks("rguide.edit", Need::Check(guide_picked), |app| {
            let picked = app.picked_guide().map(|g| ViewRequest::EditGuide(g.id));
            app.requests.extend(picked);
        }),
        Command::looks("rguide.show", Need::Check(some_ruler_guide), |app| {
            let view = &mut app.session.view;
            (view.ruler_guides, view.picked_guide) = (!view.ruler_guides, None);
        }),
        Command::looks("rguide.lock", Need::Check(some_ruler_guide), |app| {
            let view = &mut app.session.view;
            (view.ruler_guides_locked, view.picked_guide) = (!view.ruler_guides_locked, None);
        }),
        Command::new("rguide.clear", Need::Check(some_free_guide), ActsOn::NotLayers, |app| {
            let comp = app.session.comp.ok_or(EditError::Missing("the comp"))?;
            app.session.view.picked_guide = None;
            app.store.edit("rguide.clear", app.place(), |e| {
                e.comp(comp)?.ruler_guides.clear();
                Ok(())
            })
        }),
    ]);
    all
}

fn turn(guide: Guide) -> Command {
    Command::looks(format!("guide.{}", guide.code()), Need::Check(flat_view), move |app| {
        let on = &mut app.session.view.guides;
        if !on.remove(&guide) {
            on.insert(guide);
        }
    })
}

/// In the middle of the comp, and picked, so it can be typed or dragged from there.
fn add(id: &'static str, axis: Axis) -> Command {
    Command::new(id, Need::Check(flat_view), ActsOn::NotLayers, move |app| {
        let comp = app.comp().ok_or(EditError::Missing("the comp"))?;
        let (comp, middle) = (comp.id, axis.of(comp.size) / 2);
        let at = i32::try_from(middle).unwrap_or(i32::MAX);
        let new = app.store.edit(id, app.place(), |e| e.add_ruler_guide(comp, axis, at))?;
        app.pick_guide(new);
        Ok(())
    })
}

fn some_guide(app: &App) -> Result<(), Reason> {
    flat_view(app)?;
    when(!app.session.view.guides.is_empty(), "no_guides")
}

fn some_ruler_guide(app: &App) -> Result<(), Reason> {
    flat_view(app)?;
    when(app.comp().is_some_and(|c| !c.ruler_guides.is_empty()), "no_guides")
}

fn some_free_guide(app: &App) -> Result<(), Reason> {
    some_ruler_guide(app)?;
    when(!app.session.view.ruler_guides_locked, "guides_locked")
}

fn guide_picked(app: &App) -> Result<(), Reason> {
    some_ruler_guide(app)?;
    when(app.picked_guide().is_some(), "no_guide_selected")
}

impl App {
    /// The picked ruler guide, when it is there and can be changed.
    pub fn picked_guide(&self) -> Option<RulerGuide> {
        let picked = self.session.view.picked_guide?;
        self.comp()?.ruler_guides.iter().find(|g| g.id == picked).copied()
    }

    /// A picked guide is all that is picked, so X deletes it and not a layer. Guides that are hidden come forth.
    pub fn pick_guide(&mut self, guide: RulerGuideId) {
        self.pick([]);
        let view = &mut self.session.view;
        (view.ruler_guides, view.picked_guide) = (true, Some(guide));
    }

    /// X in the viewer takes a picked guide first.
    pub(crate) fn guide_to_delete(&self) -> Option<RulerGuide> {
        self.picked_guide().filter(|_| self.panel == Some(Panel::Viewer))
    }

    pub fn delete_guide(&mut self, guide: RulerGuideId) -> Result<(), EditError> {
        let place = self.place();
        let comp = place.comp;
        self.store.edit("step.delete_guide", place, |e| remove(e, comp, guide))?;
        self.session.view.picked_guide = None;
        Ok(())
    }

    pub fn set_guide(&mut self, guide: RulerGuideId, at: i32) -> Result<(), EditError> {
        let place = self.place();
        let comp = place.comp;
        self.store.edit("step.move_guide", place, |e| put(e, comp, guide, at))
    }

    /// A guide follows the pointer: a new one from a ruler (`Err` = which way it lies), or one that is there. `at` =
    /// `None`: he holds it where it goes away when it is let go. Gives its id while it is there.
    pub fn drag_guide(
        &mut self,
        guide: Result<RulerGuideId, Axis>,
        at: Option<i32>,
    ) -> Result<Option<RulerGuideId>, EditError> {
        let place = self.place();
        let comp = place.comp;
        if !self.store.is_dragging() {
            self.store.begin_drag(if guide.is_ok() { "step.move_guide" } else { "step.new_guide" }, place)?;
        }
        let comp = comp.ok_or(EditError::Missing("the comp"))?;
        self.store.drag(|e| match (guide, at) {
            (Err(axis), Some(at)) => e.add_ruler_guide(comp, axis, at).map(Some),
            (Ok(guide), Some(at)) => put(e, Some(comp), guide, at).map(|()| Some(guide)),
            (Ok(guide), None) => remove(e, Some(comp), guide).map(|()| None),
            (Err(_), None) => Ok(None),
        })
    }
}

fn put(
    e: &mut app_project::Edit<'_>,
    comp: Option<app_project::CompId>,
    guide: RulerGuideId,
    at: i32,
) -> Result<(), EditError> {
    let missing = EditError::Missing("the guide");
    let comp = e.comp(comp.ok_or(EditError::Missing("the comp"))?)?;
    comp.ruler_guides.iter_mut().find(|g| g.id == guide).ok_or(missing)?.at = at;
    Ok(())
}

fn remove(
    e: &mut app_project::Edit<'_>,
    comp: Option<app_project::CompId>,
    guide: RulerGuideId,
) -> Result<(), EditError> {
    e.comp(comp.ok_or(EditError::Missing("the comp"))?)?.ruler_guides.retain(|g| g.id != guide);
    Ok(())
}
