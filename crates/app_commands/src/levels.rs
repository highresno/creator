//! A value that he sets on a line over time: the volume, on the waveform. Its points are the keyframes of the value, so
//! everything that works on keyframes works on them. A pull changes every picked clip by as much.

use crate::timeline::PickedKey;
use crate::value_rows::{ValueRow, has_speaker};
use crate::{App, OnLine};
use app_project::{Address, Edit, EditError, KeyId, LayerId, Prop, Thing, Value};
use app_time::Frame;
use std::collections::BTreeSet;

/// The points a pull of the line at `frame` moves: those on both sides, or the only one there is on a side. A line that
/// stays on its value goes with the point before it. None = the whole value.
fn beside(prop: &Prop, frame: Frame) -> BTreeSet<KeyId> {
    let after = prop.keys.partition_point(|k| k.frame <= frame);
    let before = after.checked_sub(1).and_then(|i| prop.keys.get(i));
    let next = prop.keys.get(after).filter(|_| before.is_none_or(|k| !k.hold));
    before.into_iter().chain(next).map(|k| k.id).collect()
}

/// Gives the values of these keys another height, each within what it can have.
fn lift(e: &mut Edit<'_>, at: &Address, by: f64, which: impl Fn(KeyId) -> bool) -> Result<(), EditError> {
    let spec = e.project().spec(at).ok_or(EditError::Missing("the value"))?.into_owned();
    let prop = e.prop(at)?;
    prop.let_go();
    for key in prop.keys.iter_mut().filter(|k| which(k.id)) {
        if let Some(new) = spec.accept(&lifted(&key.value, by)) {
            key.value = new;
        }
    }
    Ok(())
}

/// Without the last digits that adding leaves behind.
fn lifted(value: &Value, by: f64) -> Value {
    value.map(|_, n| ((n + by) * 1e6).round() / 1e6)
}

impl App {
    /// His hand decides it: no other value and no code does.
    pub fn is_free_to_draw(&self, at: &Address) -> bool {
        let prop = self.store.project().prop(at);
        prop.is_some_and(|p| p.drivers.is_empty() && p.expression.as_ref().is_none_or(|e| !e.enabled))
    }

    /// How high a row is. That with the volume or with the time is so on all picked clips when this is one of them. All
    /// other values share one height, under every layer. `None` = as it was before he made it higher.
    pub fn set_row_height(&mut self, layer: LayerId, row: &ValueRow, height: Option<f32>) {
        let project = self.store.project();
        let has_own = match row {
            ValueRow::Group { .. } => return,
            ValueRow::Time => true,
            ValueRow::Value { at, .. } => project.layer(layer).is_some_and(|l| has_speaker(project, l, at)),
        };
        let timeline = &mut self.session.timeline;
        if !has_own {
            timeline.values_height = height;
            return;
        }
        let picked = &self.session.picked;
        let all = if picked.contains(&layer) { picked.clone() } else { [layer].into() };
        let own = if *row == ValueRow::Time { &mut timeline.time_heights } else { &mut timeline.heights };
        for layer in all {
            match height {
                Some(height) => own.insert(layer, height),
                None => own.remove(&layer),
            };
        }
    }

    /// Backspace on what the pointer is on.
    pub fn reset_pointed(&mut self) -> Result<(), EditError> {
        let pointed = self.session.pointed.clone();
        if let Some((layer, row)) = pointed.edge {
            self.set_row_height(layer, &row, None);
            return Ok(());
        }
        if let Some((layer, on)) = pointed.time {
            return self.reset_pointed_time(layer, on);
        }
        if let Some(on) = pointed.fade {
            return self.clear_fade(on);
        }
        if let Some((effect, section)) = pointed.section {
            return self.reset_section(effect, &section);
        }
        let Some(at) = pointed.value else { return Ok(()) };
        match pointed.line {
            Some(OnLine::Point(key)) => self.reset_points(&at, key),
            Some(OnLine::Beside) => self.reset_line(&at),
            None => self.reset_part(&at, pointed.component),
        }
    }

    /// The value of this line and of those on the other picked clips.
    fn lines_with(&self, at: &Address) -> Vec<Address> {
        self.same_value(at).into_iter().filter(|at| self.is_free_to_draw(at)).collect()
    }

    /// A point where he clicked, on every picked clip that is there at that time. They are what is picked then.
    pub fn add_points(&mut self, at: &Address, frame: Frame) -> Result<(), EditError> {
        let is_there = |a: &Address| match a.owner {
            Thing::Layer(l) => self.store.project().layer(l).is_some_and(|l| l.span.contains(frame)),
            _ => true,
        };
        let all: Vec<_> = self.lines_with(at).into_iter().filter(|a| a == at || is_there(a)).collect();
        self.store.edit("step.keyframe", self.place(), |e| all.iter().try_for_each(|at| e.add_key(at, frame)))?;
        let project = self.store.project();
        let new = all.iter().filter_map(|at| project.prop(at)?.key_at(frame)).map(|k| k.id).collect();
        if let Thing::Layer(layer) = at.owner {
            self.pick_row(layer);
        }
        self.session.keys = new;
        Ok(())
    }

    /// He pulls the line between two points: both go along. `by` is counted from where it began.
    pub fn pull_line(&mut self, at: &Address, frame: Frame, by: f64) -> Result<(), EditError> {
        let all = self.lines_with(at);
        self.drag_as("step.value", |e| {
            all.iter().try_for_each(|at| {
                let prop = e.project().prop(at).ok_or(EditError::Missing("the value"))?;
                if prop.is_animated() {
                    let own = beside(prop, frame);
                    return lift(e, at, by, |k| own.contains(&k));
                }
                let new = lifted(&prop.base, by);
                let new = e.project().spec(at).and_then(|s| s.accept(&new)).ok_or(EditError::Missing("the value"))?;
                e.prop(at)?.base = new;
                Ok(())
            })
        })
    }

    /// Picked keyframes in time, and those on lines also up and down.
    pub fn move_points(&mut self, keys: &[PickedKey], on_line: &Address, by: Frame, up: f64) -> Result<(), EditError> {
        // Where another value or code decides, only the time of a key is his.
        let is_line = |k: &&PickedKey| k.at.param == on_line.param && self.is_free_to_draw(&k.at);
        let on_lines: Vec<_> = keys.iter().filter(is_line).cloned().collect();
        self.drag_as("step.move_keys", |e| {
            for key in &on_lines {
                lift(e, &key.at, up, |k| k == key.key)?;
            }
            crate::key_cmds::shift(e, keys, |frame| frame + by)
        })
    }

    /// Backspace on a point: only that one gets the value a new clip has, or all picked ones when it is one of them. The
    /// points stay.
    pub fn reset_points(&mut self, at: &Address, key: KeyId) -> Result<(), EditError> {
        let mut all = self.picked_keys();
        all.retain(|k| k.at.param == at.param && self.is_free_to_draw(&k.at));
        if !all.iter().any(|k| k.key == key) {
            all = vec![PickedKey { at: at.clone(), key, frame: Frame(0) }];
        }
        self.store.edit("step.reset_value", self.place(), |e| {
            all.iter().try_for_each(|k| {
                let new = e.project().default_of(&k.at).ok_or(EditError::Missing("the value"))?;
                let prop = e.prop(&k.at)?;
                prop.let_go();
                prop.keys.iter_mut().filter(|own| own.id == k.key).for_each(|own| own.value = new.clone());
                Ok(())
            })
        })
    }

    /// Backspace beside the points: the whole line is as on a new clip, on all picked ones.
    pub fn reset_line(&mut self, at: &Address) -> Result<(), EditError> {
        let all = self.lines_with(at);
        self.store.edit("step.reset_value", self.place(), |e| all.iter().try_for_each(|at| e.reset_value(at)))
    }

    /// Whether resetting the whole line would change nothing.
    pub fn is_line_as_new(&self, at: &Address) -> bool {
        let project = self.store.project();
        let as_new = |at: &Address| {
            project.prop(at).is_none_or(|p| !p.is_animated() && Some(&p.base) == project.default_of(at).as_ref())
        };
        self.lines_with(at).iter().all(as_new)
    }

    /// One step in undo from the first change to the last, each counted from where it began.
    pub(crate) fn drag_as(
        &mut self,
        step: &'static str,
        change: impl Fn(&mut Edit<'_>) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag(step, self.place())?;
        }
        self.store.drag(change)
    }
}
