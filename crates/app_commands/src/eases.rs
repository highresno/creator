//! What easing does to the picked keyframes. Two that stand beside each other: the whole way between them. One alone: its
//! way in and its way out.

use crate::ease_shelf::SOFT;
use crate::{App, Reason};
use app_project::{Address, Ease, Edit, EditError, KeyId, LayerId, Prop, Swing, Value};
use app_time::Frame;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EasePart {
    Whole,
    /// Only the end at the picked key, which is the first one.
    Leaving,
    /// The picked key is the second one.
    Arriving,
}

/// The way from one key to the next that an action works on.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    pub at: Address,
    pub from: KeyId,
    pub to: KeyId,
    pub frames: [Frame; 2],
    pub part: EasePart,
}

/// What the easing panel is set to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Eased {
    /// The value it shows, when several are picked. Ask [`App::eased_value`].
    pub lead: Option<Address>,
    /// Only this number of a pair. `None` = both go the same way.
    pub only: Option<u8>,
    /// The two sides of a single key have the same speed.
    pub joined: bool,
    /// The next click in the timeline takes the easing that is there.
    pub picking: bool,
}

/// One of the two handles of a curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaseSide {
    Leaving,
    Arriving,
}

/// How far a handle may go past the values, in changes of the value.
const FAR: f64 = 12.0;

impl Stretch {
    pub fn has(&self, side: EaseSide) -> bool {
        match self.part {
            EasePart::Whole => true,
            EasePart::Leaving => side == EaseSide::Leaving,
            EasePart::Arriving => side == EaseSide::Arriving,
        }
    }

    /// One for each number of the value.
    pub fn eases(&self, prop: &Prop) -> Vec<Ease> {
        (0..curves(&prop.base)).filter_map(|i| prop.ease(self.from, i)).collect()
    }
}

/// How many curves it has: one for each number, one for a path.
fn curves(value: &Value) -> usize {
    value.numbers().len().max(1)
}

/// Can it be somewhere between two of them?
pub fn has_a_way(value: &Value) -> bool {
    matches!(
        value,
        Value::Number(_) | Value::Pair(_) | Value::Color(_) | Value::Path(_) | Value::Gradient(_) | Value::Curves(_)
    )
}

fn as_curve(ease: Ease) -> [f64; 4] {
    match (ease, SOFT) {
        (Ease::Curve(p), _) | (_, Ease::Curve(p)) => p,
        _ => [0.0, 0.0, 1.0, 1.0],
    }
}

/// To what he sees in the fields.
fn neat(ease: Ease) -> Ease {
    match ease {
        // It is a third, and no number with three figures is.
        Ease::Curve(_) if ease.is_linear() => ease,
        Ease::Curve([x1, y1, x2, y2]) => {
            let round = |n: f64| (n * 1000.0).round() / 1000.0;
            let time = |n: f64| round(n.clamp(0.0, 1.0));
            let value = |n: f64| round(n.clamp(-FAR, 1.0 + FAR));
            Ease::Curve([time(x1), value(y1), time(x2), value(y2)])
        }
        other => other,
    }
}

/// `new` on the part he has picked of what is there now.
fn on_part(new: Ease, part: EasePart, now: Ease) -> Ease {
    let (Ease::Curve([x1, y1, x2, y2]), [a, b, c, d]) = (new, as_curve(now)) else { return new };
    match part {
        EasePart::Whole => new,
        EasePart::Leaving => Ease::Curve([x1, y1, c, d]),
        EasePart::Arriving => Ease::Curve([a, b, x2, y2]),
    }
}

impl App {
    /// What easing works on now, by value and in time.
    pub fn eased(&self) -> Vec<Stretch> {
        let picked = self.picked_keys();
        let project = self.store.project();
        let ids: BTreeSet<KeyId> = picked.iter().map(|k| k.key).collect();
        let (mut whole, mut parts) = (Vec::new(), Vec::new());
        // A value in a shared mask is under several layers.
        let mut seen = BTreeSet::new();
        for at in picked.iter().map(|k| &k.at) {
            if !seen.insert(at) {
                continue;
            }
            let Some(prop) = project.prop(at).filter(|p| has_a_way(&p.base)) else { continue };
            for (a, b) in prop.keys.iter().zip(prop.keys.iter().skip(1)) {
                let part = match (ids.contains(&a.id), ids.contains(&b.id)) {
                    (true, true) => EasePart::Whole,
                    (true, false) => EasePart::Leaving,
                    (false, true) => EasePart::Arriving,
                    _ => continue,
                };
                let found = Stretch { at: at.clone(), from: a.id, to: b.id, frames: [a.frame, b.frame], part };
                if part == EasePart::Whole { whole.push(found) } else { parts.push(found) }
            }
        }
        if whole.is_empty() { parts } else { whole }
    }

    /// The way between two keys: both of them. `more` = with what is picked already, or out of it when both are.
    pub fn pick_way(&mut self, layer: LayerId, at: &Address, keys: [KeyId; 2], more: bool) {
        let mut all = if more { self.session.keys.clone() } else { BTreeSet::new() };
        if keys.iter().all(|k| all.contains(k)) {
            all.retain(|k| !keys.contains(k));
        } else {
            all.extend(keys);
        }
        let stay = more || self.session.picked.contains(&layer);
        let mut layers = if stay { self.session.picked.clone() } else { BTreeSet::new() };
        layers.insert(layer);
        self.pick(layers);
        self.session.active = Some(layer);
        self.session.keys = all;
        self.session.eased.lead = Some(at.clone());
    }

    /// The value the easing panel shows: the one he took hold of last, else the first of the active layer.
    pub fn eased_value(&self, all: &[Stretch]) -> Option<Address> {
        let project = self.store.project();
        let is_active = |s: &&Stretch| {
            let layer = self.eval().layer_of(s.at.owner);
            layer.is_some() && layer == self.session.active
        };
        let led = self.session.eased.lead.as_ref().filter(|at| all.iter().any(|s| s.at == **at));
        let found = led.or_else(|| all.iter().find(is_active).or(all.first()).map(|s| &s.at));
        found.filter(|at| project.prop(at).is_some()).cloned()
    }

    /// The easing he looks at, one for each number of the value: of the way he has picked, or put together from the two
    /// sides of a key.
    pub fn eases_now(&self) -> Option<Vec<Ease>> {
        let all = self.eased();
        let at = self.eased_value(&all)?;
        let prop = self.store.project().prop(&at)?;
        let mine = |part| all.iter().find(|s| s.at == at && s.part == part).map(|s| s.eases(prop));
        if let Some(whole) = mine(EasePart::Whole) {
            return Some(whole);
        }
        let (arriving, leaving) = (mine(EasePart::Arriving), mine(EasePart::Leaving));
        let (Some(arriving), Some(leaving)) = (&arriving, &leaving) else { return arriving.or(leaving) };
        let both = |(i, o): (&Ease, &Ease)| match (*i, *o) {
            (Ease::Curve([.., x2, y2]), Ease::Curve([x1, y1, ..])) => Ease::Curve([x1, y1, x2, y2]),
            (Ease::Curve(_), other) | (other, _) => other,
        };
        Some(arriving.iter().zip(leaving).map(both).collect())
    }

    /// The number of the value the panel shows: the one he chose, else the one that goes furthest.
    pub fn eased_number(&self, stretch: &Stretch) -> usize {
        let Some(prop) = self.store.project().prop(&stretch.at) else { return 0 };
        let one = self.eased_only(curves(&prop.base));
        one.unwrap_or_else(|| furthest(prop, stretch.from, stretch.to))
    }

    /// `None` = all of them. Only the two of a pair can go each its own way.
    fn eased_only(&self, count: usize) -> Option<usize> {
        self.session.eased.only.map(usize::from).filter(|only| count == 2 && *only < 2)
    }

    /// Changes the easing of these. `goes_on` = he has not let go yet, and what is there now is what was there when he
    /// took hold.
    fn change_eases(
        &mut self,
        step: &'static str,
        goes_on: bool,
        all: &[Stretch],
        change: impl Fn(&Stretch, usize, Ease) -> Option<Ease>,
    ) -> Result<(), EditError> {
        let only = self.session.eased.only;
        let work = |e: &mut Edit<'_>| {
            for stretch in all {
                let prop = e.prop(&stretch.at)?;
                for (i, _, new) in changed(prop, stretch, only, &change) {
                    prop.set_ease(stretch.from, Some(i), new);
                }
            }
            Ok(())
        };
        if !goes_on {
            return self.store.edit(step, self.place(), work);
        }
        if !self.store.is_dragging() {
            self.store.begin_drag(step, self.place())?;
        }
        self.store.drag(work)
    }

    /// Would he see any difference?
    fn would_change(&self, all: &[Stretch], change: impl Fn(&Stretch, usize, Ease) -> Option<Ease>) -> bool {
        let (project, only) = (self.store.project(), self.session.eased.only);
        all.iter().any(|stretch| {
            let new = project.prop(&stretch.at).map(|prop| changed(prop, stretch, only, &change));
            new.into_iter().flatten().any(|(_, now, new)| !new.is_like(&now))
        })
    }

    /// Gives this to all that is picked. `eases` = one for each number of a value, or one for all of them.
    pub fn give_ease(&mut self, eases: &[Ease], goes_on: bool) -> Result<(), EditError> {
        let all = self.eased();
        let change = given(&all, vec![eases.to_vec()]);
        self.change_eases("step.ease", goes_on, &all, change)
    }

    /// Puts one handle of a curve on all that is picked, and turns the other side of a single key with it when they are
    /// to have the same speed.
    pub fn pull_ease(&mut self, side: EaseSide, to: [f64; 2]) -> Result<(), EditError> {
        let all = self.eased();
        let mut speeds = Vec::new();
        if self.session.eased.joined {
            let project = self.store.project();
            for one in all.iter().filter(|s| s.part != EasePart::Whole && s.has(side)) {
                let Some(prop) = project.prop(&one.at) else { continue };
                let mate = |s: &&Stretch| s.at == one.at && !s.has(side) && (s.to == one.from || s.from == one.to);
                let Some(mate) = all.iter().find(mate) else { continue };
                for i in 0..curves(&prop.base) {
                    let long = |s: &Stretch| (s.frames[1] - s.frames[0]).0 as f64;
                    let (Some(here), Some(there)) = (change_in(prop, one, i), change_in(prop, mate, i)) else {
                        continue;
                    };
                    let share = steepness(side, to) * here / long(one);
                    if there != 0.0 {
                        speeds.push((mate.clone(), i, share * long(mate) / there));
                    }
                }
            }
        }
        self.change_eases("step.ease", true, &all, |stretch, i, now| {
            let mut p = as_curve(now);
            if stretch.has(side) {
                let from = if side == EaseSide::Leaving { 0 } else { 2 };
                p.get_mut(from..from + 2)?.copy_from_slice(&to);
                return Some(Ease::Curve(p));
            }
            let (.., speed) = speeds.iter().find(|(s, n, _)| s == stretch && *n == i)?;
            // It keeps its length in time.
            match side {
                EaseSide::Leaving => p[3] = 1.0 - speed * (1.0 - p[2]),
                EaseSide::Arriving => p[1] = speed * p[0],
            }
            Some(Ease::Curve(p))
        })
    }

    /// One of the four numbers of the curve.
    pub fn set_ease_number(&mut self, which: usize, to: f64, goes_on: bool) -> Result<(), EditError> {
        let side = if which < 2 { EaseSide::Leaving } else { EaseSide::Arriving };
        let all: Vec<_> = self.eased().into_iter().filter(|s| s.has(side)).collect();
        self.change_eases("step.ease", goes_on, &all, |_, _, now| {
            let mut p = as_curve(now);
            *p.get_mut(which)? = to;
            Some(Ease::Curve(p))
        })
    }

    /// The spring or bounce of all that is picked.
    pub fn set_swing(&mut self, swing: Swing, goes_on: bool) -> Result<(), EditError> {
        self.give_ease(&[Ease::Swing(swing)], goes_on)
    }

    /// Each way turned around. With a single key its two sides change places.
    fn reversed(&self, all: &[Stretch]) -> impl Fn(&Stretch, usize, Ease) -> Option<Ease> + use<> {
        let is_whole = all.iter().all(|s| s.part == EasePart::Whole);
        let turned = if is_whole { Vec::new() } else { self.eases_now().unwrap_or_default() };
        let turned: Vec<_> = turned.iter().map(Ease::reversed).collect();
        let sides = given(all, vec![turned]);
        move |stretch, i, now| if is_whole { Some(now.reversed()) } else { sides(stretch, i, now) }
    }

    pub(crate) fn reverse_eases(&mut self) -> Result<(), EditError> {
        let all = self.eased();
        let change = self.reversed(&all);
        self.change_eases("ease.reverse", false, &all, change)
    }

    pub(crate) fn can_reverse_eases(&self) -> bool {
        let all = self.eased();
        self.would_change(&all, self.reversed(&all))
    }

    /// One for each picked way of the value he looks at, in the order of time.
    pub(crate) fn copy_eases(&mut self) {
        let all = self.eased();
        let Some(at) = self.eased_value(&all) else { return };
        let Some(prop) = self.store.project().prop(&at) else { return };
        let whole = all.iter().filter(|s| s.at == at && s.part == EasePart::Whole);
        let several: Vec<_> = whole.map(|s| s.eases(prop)).collect();
        self.copied_eases = if several.is_empty() { self.eases_now().into_iter().collect() } else { several };
    }

    /// Several go on several in the same order, and begin again when there are more.
    pub(crate) fn paste_eases(&mut self) -> Result<(), EditError> {
        let all = self.eased();
        let change = given(&all, self.copied_eases.clone());
        self.change_eases("ease.paste", false, &all, change)
    }

    pub(crate) fn can_paste_eases(&self) -> bool {
        let all = self.eased();
        self.would_change(&all, given(&all, self.copied_eases.clone()))
    }

    /// The easing of another place, on all that is picked.
    pub fn take_ease_from(&mut self, at: &Address, from: KeyId) -> Result<(), EditError> {
        self.session.eased.picking = false;
        let prop = self.store.project().prop(at).ok_or(EditError::Missing("the value"))?;
        let eases: Vec<_> = (0..curves(&prop.base)).filter_map(|i| prop.ease(from, i)).collect();
        self.give_ease(&eases, false)
    }

    /// The keys that would stay on their value until the next one.
    pub(crate) fn holding(&self) -> Vec<Stretch> {
        self.eased().into_iter().filter(|s| s.part != EasePart::Arriving).collect()
    }

    /// Holds all of them, or lets go of all when each of them does already.
    pub(crate) fn turn_hold(&mut self) -> Result<(), EditError> {
        let all = self.holding();
        let on = !all.iter().all(|s| self.is_holding(s));
        self.store.edit("key.hold", self.place(), |e| {
            all.iter().try_for_each(|s| {
                e.prop(&s.at)?.keys.iter_mut().filter(|k| k.id == s.from).for_each(|k| k.hold = on);
                Ok(())
            })
        })
    }

    fn is_holding(&self, stretch: &Stretch) -> bool {
        let prop = self.store.project().prop(&stretch.at);
        prop.and_then(|p| p.key(stretch.from)).is_some_and(|k| k.hold)
    }

    /// A key is picked alone, with one before it and one after.
    pub fn has_two_sides(&self) -> bool {
        let all = self.eased();
        let is_out_of = |s: &Stretch, key| s.part == EasePart::Leaving && s.from == key;
        all.iter().any(|s| s.part == EasePart::Arriving && all.iter().any(|o| o.at == s.at && is_out_of(o, s.to)))
    }

    pub(crate) fn can_ease(&self) -> Result<(), Reason> {
        if !self.eased().is_empty() {
            return Ok(());
        }
        Err(Reason(if self.picked_keys().is_empty() { "no_keyframe_selected" } else { "nothing_to_ease" }))
    }
}

/// Which numbers of a stretch get another easing: what it was, and what it becomes.
fn changed(
    prop: &Prop,
    stretch: &Stretch,
    only: Option<u8>,
    change: impl Fn(&Stretch, usize, Ease) -> Option<Ease>,
) -> Vec<(usize, Ease, Ease)> {
    let now = stretch.eases(prop);
    let is_mine = |i: usize| now.len() != 2 || only.is_none_or(|o| usize::from(o) == i);
    let one = |(i, now): (usize, &Ease)| Some((i, *now, neat(change(stretch, i, *now)?)));
    now.iter().enumerate().filter(|(i, _)| is_mine(*i)).filter_map(one).collect()
}

/// What each of `all` gets of these: one for each way between two keys, over again when there are more of them, and in
/// each of them one for each number.
fn given(all: &[Stretch], eases: Vec<Vec<Ease>>) -> impl Fn(&Stretch, usize, Ease) -> Option<Ease> + use<> {
    let all = all.to_vec();
    move |stretch, i, now| {
        let before = all.iter().filter(|s| s.at == stretch.at).position(|s| s == stretch)?;
        let which = if stretch.part == EasePart::Whole { before % eases.len().max(1) } else { 0 };
        let eases = eases.get(which)?;
        let new = *eases.get(i % eases.len().max(1))?;
        is_for(&all, stretch, new).then(|| on_part(new, stretch.part, now))
    }
}

/// The number that goes furthest between these keys.
pub fn furthest(prop: &Prop, from: KeyId, to: KeyId) -> usize {
    let (Some(a), Some(b)) = (prop.key(from), prop.key(to)) else { return 0 };
    let far = a.value.numbers().iter().zip(b.value.numbers()).map(|(a, b)| (b - a).abs());
    // The first of those that are as far.
    far.enumerate().fold((0, 0.0), |best, (i, far)| if far > best.1 { (i, far) } else { best }).0
}

fn change_in(prop: &Prop, stretch: &Stretch, number: usize) -> Option<f64> {
    let of = |key| Some(prop.key(key)?.value.numbers().get(number).copied());
    Some(match (of(stretch.from)?, of(stretch.to)?) {
        (Some(a), Some(b)) => b - a,
        _ => 1.0,
    })
}

/// How fast the curve is at its key, where 1 = even.
fn steepness(side: EaseSide, [x, y]: [f64; 2]) -> f64 {
    match side {
        EaseSide::Leaving => y / x.max(0.01),
        EaseSide::Arriving => (1.0 - y) / (1.0 - x).max(0.01),
    }
}

/// With one key picked, a curve is for both its sides. A hold is what it does after it, a spring or a bounce how the
/// value comes to it, when there is something on that side.
fn is_for(all: &[Stretch], stretch: &Stretch, ease: Ease) -> bool {
    let wanted = match ease {
        Ease::Curve(_) => return true,
        Ease::Hold => EasePart::Leaving,
        Ease::Swing(_) => EasePart::Arriving,
    };
    if stretch.part == EasePart::Whole || stretch.part == wanted {
        return true;
    }
    let mate = |s: &Stretch| s.at == stretch.at && s.part == wanted && (s.to == stretch.from || s.from == stretch.to);
    !all.iter().any(mate)
}
