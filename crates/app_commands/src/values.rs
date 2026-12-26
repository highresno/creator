//! Changing values from a field, a handle in the viewer, a row in the timeline: the same rules everywhere.
//!
//! Dragging changes every picked layer by the same amount. Typing, a list or a colour gives all the same value.
//! Resetting gives each its own default. One action = one step.

use crate::App;
use crate::drawing::DrawnKind;
use crate::space_cmds::make_with_depth;
use crate::text_place::Stays;
use crate::value_rows::owners_on;
use crate::view::Operation;
use app_project::schema::Tie;
use app_project::{
    Address, Comp, CompId, Driver, Edit, EditError, Layer, LayerKind, Prop, Thing, ThingKind, Value, ValueKind,
};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;

/// The number of a value that a field shows. Rotation is one number shown as whole turns and the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Whole,
    X,
    Y,
    Turns,
    Degrees,
}

const TURN: f64 = 360.0;

impl Part {
    pub fn read(self, value: &Value) -> Option<f64> {
        let numbers = value.numbers();
        let first = numbers.first().copied();
        match self {
            Self::Whole | Self::X => first,
            Self::Y => numbers.get(1).copied(),
            Self::Turns => first.map(|n| (n / TURN).trunc() + 0.0),
            Self::Degrees => first.map(|n| n % TURN + 0.0),
        }
    }

    /// The value with this number in it.
    pub fn write(self, value: &Value, number: f64, link: Option<Tie>) -> Value {
        match self {
            Self::Whole => value.map(|_, _| number),
            Self::Turns => value.map(|_, n| {
                // The rest goes the way the turns do, or the field would show another number than he wrote.
                let (whole, rest) = (number.trunc(), n % TURN);
                let is_against = whole * rest < 0.0;
                number * TURN + if is_against { rest + TURN.copysign(whole) } else { rest }
            }),
            Self::Degrees => value.map(|_, n| (n / TURN).trunc() * TURN + number),
            Self::X | Self::Y => {
                let mine = usize::from(self == Self::Y);
                let was = self.read(value).unwrap_or(0.0);
                value.map(|i, other| match link {
                    _ if i == mine => number,
                    None => other,
                    Some(Tie::SameStep) => other + number - was,
                    // Nothing can grow from zero: two of them become the same, else the other one keeps what he gave it.
                    Some(Tie::SameFactor) if was == 0.0 => {
                        if other == 0.0 {
                            number
                        } else {
                            other
                        }
                    }
                    Some(Tie::SameFactor) => other * (number / was),
                })
            }
        }
    }
}

/// What a comp can be played at. The three with a fraction are what films and American television use.
pub fn frame_rates() -> impl Iterator<Item = Fps> {
    let all = [(24000, 1001), (24, 1), (25, 1), (30000, 1001), (30, 1), (50, 1), (60000, 1001), (60, 1)];
    all.into_iter().filter_map(|(num, den)| Fps::new(num, den).ok())
}

/// The size of a comp with one side changed. Both stay within what the graphics card can draw.
fn along(comp: &Comp, axis: usize, new: impl Fn(f64) -> f64) -> [u32; 2] {
    let part = if axis == 0 { Part::X } else { Part::Y };
    let old = Value::Pair(comp.size.map(f64::from));
    let link = comp.size_linked.then_some(Tie::SameFactor);
    let size = part.write(&old, new(part.read(&old).unwrap_or(0.0)).round(), link).pair();
    size.map_or(comp.size, |size| size.map(|s| s.round().clamp(16.0, 16384.0) as u32))
}

impl App {
    pub fn set_comp_size(&mut self, comp: CompId, axis: usize, to: f64) -> Result<(), EditError> {
        self.store.edit("step.comp_size", self.place(), |e| {
            let size = along(e.comp(comp)?, axis, |_| to);
            e.resize_comp(comp, size)
        })
    }

    /// `by` is counted from the size it had when the drag began.
    pub fn drag_comp_size(&mut self, comp: CompId, axis: usize, by: f64) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag("step.comp_size", self.place())?;
        }
        self.store.drag(|e| {
            let size = along(e.comp(comp)?, axis, |s| s + by);
            e.resize_comp(comp, size)
        })
    }

    /// Whether the height of a comp grows with its width.
    pub fn link_comp_size(&mut self, comp: CompId, is_on: bool) -> Result<(), EditError> {
        self.store.edit("step.value", self.place(), |e| {
            e.comp(comp)?.size_linked = is_on;
            Ok(())
        })
    }

    /// Clips, keyframes and the playhead keep their second.
    pub fn set_frame_rate(&mut self, comp: CompId, fps: Fps) -> Result<(), EditError> {
        let old = self.store.project().comp(comp).map(|c| c.fps);
        self.store.edit("step.frame_rate", self.place(), |e| e.retime_comp(comp, fps))?;
        if let Some(old) = old.filter(|_| self.session.comp == Some(comp)) {
            self.go_to(old.convert(self.session.frame, fps));
            self.store.moved_to(self.place());
        }
        Ok(())
    }

    /// He is changing this value by hand in the viewer: moving, scaling, turning or placing the anchor.
    pub fn is_changed_by_hand(&self, at: &Address) -> bool {
        let steps = Operation::ALL.map(Operation::step);
        self.store.drag_that_changes(at).is_some_and(|name| name == "step.anchor" || steps.contains(&name))
    }

    /// He is pulling at the stroke of what is picked, and must see it without lines over it.
    pub fn is_stroke_dragged(&self) -> bool {
        const STROKE: [&str; 3] = ["stroke", "text_stroke", "dash"];
        if !self.store.is_dragging() {
            return false;
        }
        let layers = self.session.picked.iter().map(|l| Thing::Layer(*l));
        let mut owners = layers.chain(self.session.parts.iter().map(|i| Thing::Item(*i)));
        let project = self.store.project();
        owners.any(|owner| {
            let specs = project.specs(owner);
            let mut of_stroke = specs.iter().filter(|s| STROKE.iter().any(|word| s.key.starts_with(word)));
            of_stroke.any(|s| self.store.drag_that_changes(&Address::new(owner, &s.key)).is_some())
        })
    }

    /// How the two numbers of this value hang together now. `None` = each goes alone.
    pub fn link_of(&self, at: &Address) -> Option<Tie> {
        let project = self.store.project();
        let (key, tie) = project.spec(at)?.linked_by?;
        let switch = Address::new(at.owner, key);
        project.prop(&switch).is_some_and(|p| p.base == Value::Bool(true)).then_some(tie)
    }

    /// Does another value or its code decide this number? `None` = any of its numbers.
    pub fn follows(&self, at: &Address, component: Option<u8>) -> bool {
        let is_mine = |d: &Driver| component.is_none() || d.component.is_none() || d.component == component;
        self.store.project().prop(at).is_some_and(|p| p.drivers.iter().any(is_mine))
    }

    /// The same as `link_of` for who changes it: a number that follows another value or a wire stays as it is.
    pub fn link_to_change(&self, at: &Address) -> Option<Tie> {
        let is_led = self.follows(at, None) || self.wired(at).is_some();
        if is_led { None } else { self.link_of(at) }
    }

    /// `change` is given what each value was when the drag began, also halfway through it.
    pub fn drag_value(&mut self, at: &Address, change: impl Fn(&Value) -> Value) -> Result<(), EditError> {
        let (how, linked) = (self.change(), self.link_of(at) == Some(Tie::SameFactor));
        self.drag_same(at, |e, at| make_with_depth(&how, e, at, linked, &change))
    }

    pub(crate) fn drag_same(
        &mut self,
        at: &Address,
        change: impl Fn(&mut Edit<'_>, &Address) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag("step.value", self.place())?;
        }
        let all = self.same_value(at);
        let (stays, keys) = (self.stays(&all), (self.session.frame, self.session.auto_key));
        self.store.drag(|e| in_place(e, &all, &stays, keys, change))
    }

    /// The same value for all.
    pub fn set_value(&mut self, at: &Address, change: impl Fn(&Value) -> Value) -> Result<(), EditError> {
        let (how, linked) = (self.change(), self.link_of(at) == Some(Tie::SameFactor));
        self.on_same("step.value", at, |e, at| make_with_depth(&how, e, at, linked, &change))
    }

    pub fn reset_value(&mut self, at: &Address) -> Result<(), EditError> {
        let how = self.change();
        self.on_same("step.reset_value", at, |e, at| how.reset(e, at))
    }

    /// The picked layers do not agree about this value. `component` = one number of a pair.
    pub fn is_mixed(&self, at: &Address, component: Option<u8>) -> bool {
        if self.targets().len() < 2 && self.session.parts.len() < 2 {
            return false;
        }
        let (Some(now), eval) = (self.now(), self.eval()) else { return false };
        let shown = |at: &Address| {
            let value = eval.value(at, now)?;
            let one = component.and_then(|c| value.numbers().get(usize::from(c)).copied());
            Some(one.map_or(value, Value::Number))
        };
        let mine = shown(at);
        self.same_value(at).iter().any(|other| other != at && shown(other) != mine)
    }

    /// Whether resetting it would change nothing, on any of the picked layers. What it follows decides, not he.
    /// `component` = one number of a pair.
    pub fn is_as_new(&self, at: &Address, component: Option<u8>) -> bool {
        let project = self.store.project();
        let as_new = |at: &Address| {
            let part = |v: Option<Value>| match (v, component) {
                (Some(Value::Pair(pair)), Some(c)) => pair.get(usize::from(c)).map(|n| Value::Number(*n)),
                (v, _) => v,
            };
            let is_new = || part(project.default_of(at)) == part(project.value(at, self.session.frame));
            self.follows(at, component) || is_new()
        };
        self.session.letters.as_ref().is_none_or(|l| l.range.is_empty()) && self.same_value(at).iter().all(as_new)
    }

    /// What a value that points at something can point at, on all the picked layers.
    pub fn may_point_at(&self, at: &Address) -> Vec<Thing> {
        let project = self.store.project();
        let kind = project.spec(at).map(|s| s.kind());
        let Some(ValueKind::Ref(Some(kind))) = kind else { return Vec::new() };
        let holder = if let Thing::Item(id) = at.owner { project.holder(id) } else { Some(at.owner) };
        let comp = holder.and_then(|h| project.comp_of(h));
        match kind {
            ThingKind::Layer => {
                let fits = |l: &Layer| crate::space_cmds::may_be_faced(project, &self.same_value(at), l);
                let all = comp.into_iter().flat_map(|c| c.draw_order().into_iter().rev());
                all.filter(|l| fits(l)).map(|l| Thing::Layer(l.id)).filter(|l| Some(*l) != holder).collect()
            }
            ThingKind::Trace => {
                let all = comp.into_iter().flat_map(|c| c.draw_order().into_iter().rev());
                all.filter(|l| l.kind == LayerKind::Trace).map(|l| Thing::Layer(l.id)).collect()
            }
            ThingKind::Mask | ThingKind::Painting => {
                let wanted = if kind == ThingKind::Mask { DrawnKind::Mask } else { DrawnKind::Painting };
                comp.into_iter().flat_map(|c| wanted.all_in(project, c.id)).map(|m| Thing::Mask(m.id)).collect()
            }
            ThingKind::Media => project.media().map(|m| Thing::Media(m.id)).collect(),
            ThingKind::Comp => project.comps().map(|c| Thing::Comp(c.id)).collect(),
            ThingKind::Graph => project.graphs().filter(|g| !g.makes_files).map(|g| Thing::Graph(g.id)).collect(),
            _ => Vec::new(),
        }
    }

    /// Backspace over one line of the curves or one number of a pair puts only that one back.
    pub fn reset_part(&mut self, at: &Address, component: Option<u8>) -> Result<(), EditError> {
        match (self.store.project().prop(at).map(|p| p.base.kind()), component) {
            (Some(ValueKind::Curves), Some(channel)) => self.set_value(at, |was| match was {
                Value::Curves(curves) => Value::Curves(curves.with_straight(channel.into()).into()),
                other => other.clone(),
            }),
            (Some(ValueKind::Pair), Some(axis)) => {
                let new = self.store.project().default_of(at).ok_or(EditError::Missing("the value"))?;
                let (part, link) = (if axis == 0 { Part::X } else { Part::Y }, self.link_to_change(at));
                self.set_value(at, |was| part.write(was, part.read(&new).unwrap_or(0.0), link))
            }
            _ => self.reset_value(at),
        }
    }

    /// Whether this value has a key on this frame. `None` = it can not have any.
    pub fn has_key_here(&self, at: &Address) -> Option<bool> {
        let project = self.store.project();
        project.spec(at).filter(|s| s.keyable)?;
        Some(project.prop_or_new(at)?.key_at(self.session.frame).is_some())
    }

    /// A key here for all, or away with it when `at` has one.
    pub fn toggle_key(&mut self, at: &Address) -> Result<(), EditError> {
        let frame = self.session.frame;
        let has = |prop: Option<&Prop>| prop.is_some_and(|p| p.key_at(frame).is_some());
        let on = !has(self.store.project().prop(at));
        self.on_same("step.keyframe", at, |e, at| match (on, has(e.project().prop(at))) {
            (true, false) => e.add_key(at, frame),
            (false, true) => e.remove_keys(at, |k| k.frame == frame),
            _ => Ok(()),
        })
    }

    /// With auto key off nothing he changes gets a key by itself. This gives one to all he has changed on the picked
    /// layers since the playhead came here, in one step. `false` = there was nothing.
    pub fn key_what_changed(&mut self) -> Result<bool, EditError> {
        if self.session.auto_key {
            return Ok(false);
        }
        let (project, frame) = (self.store.project(), self.session.frame);
        let targets = self.targets();
        let layers = targets.iter().filter_map(|l| project.layer(*l));
        let owners: BTreeSet<Thing> = layers.flat_map(|l| owners_on(project, l)).collect();
        let all = owners.iter().flat_map(|o| {
            let params = project.params(*o).into_iter().flat_map(|p| p.iter());
            params.map(|(key, prop)| (Address { owner: *o, param: key.clone() }, prop))
        });
        let changed: Vec<Address> = all
            .filter(|(at, prop)| {
                let now = prop.keyed_value(frame.0 as f64);
                // A drawing has its own rule for when a new one begins (`app_paint::paint`).
                !matches!(now.kind(), ValueKind::Drawing | ValueKind::Hints | ValueKind::Trace | ValueKind::Survey)
                    && self.has_key_here(at) == Some(false)
                    && self.store.value_before(at, frame).is_some_and(|before| before != now)
            })
            .map(|(at, _)| at)
            .collect();
        if changed.is_empty() {
            return Ok(false);
        }
        let key_all = |e: &mut Edit<'_>| changed.iter().try_for_each(|at| e.add_key(at, frame));
        self.store.edit("step.keyframe", self.place(), key_all)?;
        Ok(true)
    }

    /// Takes all keys of the value away. It keeps what it shows now.
    pub fn clear_keys(&mut self, at: &Address) -> Result<(), EditError> {
        let frame = self.session.frame;
        self.on_same("step.clear_keys", at, |e, at| e.clear_keys(at, frame))
    }

    fn on_same(
        &mut self,
        step: &'static str,
        at: &Address,
        change: impl Fn(&mut Edit<'_>, &Address) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let all = self.same_value(at);
        let (stays, keys) = (self.stays(&all), (self.session.frame, self.session.auto_key));
        self.store.edit(step, self.place(), |e| in_place(e, &all, &stays, keys, change))
    }

    /// What is to be seen of the layers when these change.
    fn stays(&self, all: &[Address]) -> Vec<Stays> {
        all.iter().map(|at| Stays::of(self, at)).collect()
    }
}

/// Changes all of them, with what `stays` says of each.
fn in_place(
    e: &mut Edit<'_>,
    all: &[Address],
    stays: &[Stays],
    keys: (Frame, bool),
    change: impl Fn(&mut Edit<'_>, &Address) -> Result<(), EditError>,
) -> Result<(), EditError> {
    all.iter().zip(stays).try_for_each(|(at, stays)| match stays {
        Stays::InPlace(start) => start.in_its_place(e, keys, |e| change(e, at)),
        Stays::Text(place) => place.keep(e, at, |e| change(e, at)),
        Stays::Around(middle) => {
            change(e, at)?;
            middle.keep(e)
        }
        Stays::Free => change(e, at),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use app_project::Thing;

    fn two_solids() -> (App, [Address; 2]) {
        let (mut app, commands) = (App::default(), Registry::default());
        for _ in 0..2 {
            commands.run("layer.new_solid", &mut app).unwrap();
        }
        commands.run("layer.select_all", &mut app).unwrap();
        let all: Vec<_> = app.targets().into_iter().map(|l| Address::new(Thing::Layer(l), "position")).collect();
        (app, all.try_into().unwrap())
    }

    fn pair(app: &App, at: &Address) -> [f64; 2] {
        app.eval().value(at, app.now().unwrap()).unwrap().pair().unwrap()
    }

    #[test]
    fn dragging_moves_all_as_far_and_typing_gives_all_the_same() {
        let (mut app, [a, b]) = two_solids();
        app.pick([]);
        app.set_value(&b, |v| Part::X.write(v, 100.0, None)).unwrap();
        Registry::default().run("layer.select_all", &mut app).unwrap();
        for far in [5.0, 10.0] {
            app.drag_value(&a, |v| Part::X.write(v, Part::X.read(v).unwrap() + far, None)).unwrap();
        }
        app.store.end_drag().unwrap();
        assert_eq!((pair(&app, &a), pair(&app, &b)), ([1930.0, 1080.0], [110.0, 1080.0]));
        app.set_value(&a, |v| Part::X.write(v, 7.0, None)).unwrap();
        assert_eq!((pair(&app, &a), pair(&app, &b)), ([7.0, 1080.0], [7.0, 1080.0]));
        app.store.undo();
        app.store.undo();
        assert_eq!((pair(&app, &a), pair(&app, &b)), ([1920.0, 1080.0], [100.0, 1080.0]));
    }

    #[test]
    fn a_key_goes_on_and_off_on_all_together() {
        let (mut app, [a, b]) = two_solids();
        app.toggle_key(&a).unwrap();
        let keys = |app: &App| [&a, &b].map(|at| app.store.project().prop(at).unwrap().keys.len());
        assert_eq!(keys(&app), [1, 1]);
        app.toggle_key(&b).unwrap();
        assert_eq!(keys(&app), [0, 0]);
    }

    #[test]
    fn linked_numbers_follow_each_other() {
        let scale = Value::Pair([50.0, 100.0]);
        assert_eq!(Part::X.write(&scale, 25.0, Some(Tie::SameFactor)), Value::Pair([25.0, 50.0]));
        assert_eq!(Part::Y.write(&scale, 90.0, Some(Tie::SameStep)), Value::Pair([40.0, 90.0]));
        assert_eq!(Part::Y.write(&Value::Pair([3.0, 0.0]), 9.0, Some(Tie::SameFactor)), Value::Pair([3.0, 9.0]));
        assert_eq!(Part::Y.write(&Value::Pair([0.0; 2]), 9.0, Some(Tie::SameFactor)), Value::Pair([9.0; 2]));
    }

    #[test]
    fn rotation_is_whole_turns_and_the_rest() {
        let rotation = Value::Number(-400.0);
        assert_eq!((Part::Turns.read(&rotation), Part::Degrees.read(&rotation)), (Some(-1.0), Some(-40.0)));
        assert_eq!(Part::Turns.write(&rotation, 2.0, None), Value::Number(1040.0));
        let typed = |was, turns| Part::Turns.write(&Value::Number(was), turns, None);
        assert_eq!((typed(-90.0, 1.0), typed(-90.0, 0.0)), (Value::Number(630.0), Value::Number(-90.0)));
        assert_eq!((typed(0.0, 2.5), typed(90.0, -1.0)), (Value::Number(900.0), Value::Number(-630.0)));
        assert_eq!(Part::Degrees.write(&Value::Number(370.0), 90.0, None), Value::Number(450.0));
    }
}
