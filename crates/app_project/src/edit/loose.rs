//! What was tied to something, without the tie. Where that one moves, the movement becomes keyframes, so the picture is the
//! same on every frame and not only on the one he looks at.

use super::Edit;
use crate::refs::Refs;
use crate::schema::{FOCUS_ON, LOOK_AT};
use crate::{Address, EditError, Eval, Key, LayerId, Mask, MaskId, Moment, ParamSet, Project, Prop, Thing, Value};
use app_geom::Mat3;
use app_geom::space::{Space, Spot};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

/// So far may a value be from the true one between two keyframes: pixels, degrees or percent.
const NEAR: f64 = 0.01;

/// What a value is on each frame from the first one on.
type Track = (&'static str, Vec<Value>);

/// Where a layer or a shape stands, by the values he knows.
struct Placed {
    position: [f64; 2],
    turn: f64,
    scale: [f64; 2],
}

/// `change` in front of a place. A mirrored one turns the other way round.
fn in_front(change: &Mat3, was: &Placed) -> Placed {
    let (turn, [sx, sy]) = change.turn_and_scale();
    let own = if sx * sy < 0.0 { -was.turn } else { was.turn };
    let [x, y] = was.scale;
    Placed { position: change.point(was.position), turn: own + turn, scale: [x * sx, y * sy] }
}

/// Puts `change` in front of the place of a layer or a shape, in the value and in every key.
pub(super) fn put_in_front(params: &mut ParamSet, change: &Mat3) {
    let mut each = |key: &str, new: &dyn Fn(&Value) -> Value| {
        if let Some(prop) = params.get_mut(key) {
            prop.values_mut().for_each(|value| *value = new(value));
        }
    };
    let none = || Placed { position: [0.0; 2], turn: 0.0, scale: [100.0; 2] };
    let pair =
        |v: &Value, new: &dyn Fn([f64; 2]) -> [f64; 2]| v.pair().map_or_else(|| v.clone(), |p| Value::Pair(new(p)));
    each("position", &|v| pair(v, &|position| in_front(change, &Placed { position, ..none() }).position));
    each("rotation", &|v| v.map(|_, turn| in_front(change, &Placed { turn, ..none() }).turn));
    each("scale", &|v| pair(v, &|scale| in_front(change, &Placed { scale, ..none() }).scale));
}

fn whole_turns(turn: f64, last: f64) -> f64 {
    turn + ((last - turn) / 360.0).round() * 360.0
}

/// `None` = it stands still on all of these frames.
fn moving<T>(frames: &[Frame], at: impl Fn(Frame) -> T, seen: impl Fn(&T) -> [[f64; 3]; 4]) -> Option<Vec<T>> {
    let all: Vec<T> = frames.iter().map(|f| at(*f)).collect();
    let first = seen(all.first()?);
    let far = |a: &[[f64; 3]; 4]| a.iter().flatten().zip(first.iter().flatten()).any(|(a, b)| (a - b).abs() > 1e-6);
    all.iter().any(|m| far(&seen(m))).then_some(all)
}

fn corners(m: &Mat3) -> [[f64; 3]; 4] {
    [[0.0, 0.0], [1000.0, 0.0], [0.0, 1000.0], [1000.0, 1000.0]].map(|p| {
        let [x, y] = m.point(p);
        [x, y, 0.0]
    })
}

fn axes(s: &Space) -> [[f64; 3]; 4] {
    let long = |a: Spot| a.map(|n| n * 1000.0);
    [long(s.x), long(s.y), long(s.z), s.at]
}

/// The values of a flat layer or a shape on each frame, with `changes` in front.
fn flat_tracks(eval: &Eval<'_>, owner: Thing, moments: &[Moment], changes: &[Mat3]) -> Vec<Track> {
    let (mut positions, mut turns, mut scales) = (Vec::new(), Vec::new(), Vec::new());
    let mut last: Option<f64> = None;
    for (now, change) in moments.iter().zip(changes) {
        let was = Placed {
            position: eval.pair(owner, "position", *now),
            turn: eval.number(owner, "rotation", *now),
            scale: eval.pair(owner, "scale", *now),
        };
        let new = in_front(change, &was);
        let turn = last.map_or(new.turn, |last| whole_turns(new.turn, last));
        last = Some(turn);
        positions.push(Value::Pair(new.position));
        turns.push(Value::Number(turn));
        scales.push(Value::Pair(new.scale));
    }
    vec![("position", positions), ("rotation", turns), ("scale", scales)]
}

/// The same for a layer in space.
fn space_tracks(eval: &Eval<'_>, id: LayerId, moments: &[Moment], changes: &[Space]) -> Vec<Track> {
    let mut last: Option<Spot> = None;
    let mut parts = Vec::new();
    for (now, change) in moments.iter().zip(changes) {
        let own = eval.space_parts(id, *now);
        let turned = change.after(&Space::turned(own.turn)).parts([0.0; 3], last.unwrap_or(own.turn));
        last = Some(turned.turn);
        let [sx, sy, sz] = own.scale.map(|s| s * 100.0);
        let [gx, gy, gz] = turned.scale;
        parts.push((change.point(own.position), turned.turn, [sx * gx, sy * gy, sz * gz]));
    }
    let each = |new: &dyn Fn(&(Spot, Spot, Spot)) -> Value| parts.iter().map(new).collect::<Vec<_>>();
    vec![
        ("position", each(&|([x, y, _], ..)| Value::Pair([*x, *y]))),
        ("position_z", each(&|([_, _, z], ..)| Value::Number(*z))),
        ("rotation_x", each(&|(_, [x, _, _], _)| Value::Number(*x))),
        ("rotation_y", each(&|(_, [_, y, _], _)| Value::Number(*y))),
        ("rotation", each(&|(_, [_, _, z], _)| Value::Number(*z))),
        ("scale", each(&|(.., [x, y, _])| Value::Pair([*x, *y]))),
        ("scale_z", each(&|(.., [_, _, z])| Value::Number(*z))),
    ]
}

/// Which of the frames need a key for the straight way between them to be near enough.
fn needed(values: &[Value]) -> BTreeSet<usize> {
    let last = values.len().saturating_sub(1);
    let mut out = BTreeSet::from([0, last]);
    let mut open = vec![(0, last)];
    while let Some((from, to)) = open.pop() {
        let (Some(a), Some(b)) = (values.get(from), values.get(to)) else { continue };
        let far = |i: usize| {
            let part = (i - from) as f64 / (to - from) as f64;
            let ends = a.numbers().iter().zip(b.numbers()).map(|(a, b)| a + (b - a) * part);
            let own = values.get(i).map_or(&[][..], |v| v.numbers());
            ends.zip(own).map(|(way, own)| (way - own).abs()).fold(0.0, f64::max)
        };
        let most = (from + 1..to)
            .map(|i| (far(i), i))
            .fold((NEAR, None), |most, (far, i)| if far > most.0 { (far, Some(i)) } else { most });
        if let (_, Some(i)) = most {
            out.insert(i);
            open.extend([(from, i), (i, to)]);
        }
    }
    out
}

impl Edit<'_> {
    /// What it is on each frame is written as keyframes. What is as it was before is left alone, with its curves.
    fn write_track(&mut self, prop: &mut Prop, first: Frame, old: &[Value], new: &[Value]) {
        let same = |a: &Value, b: &Value| a.numbers().iter().zip(b.numbers()).all(|(a, b)| (a - b).abs() < 1e-6);
        let Some(base) = new.first().filter(|_| !old.iter().zip(new).all(|(a, b)| same(a, b))) else { return };
        let is_still = new.iter().all(|v| same(v, base));
        let frames = if is_still { BTreeSet::new() } else { needed(new) };
        let keys = frames
            .into_iter()
            .filter_map(|i| Some(Key::new(self.new_id(), first + Frame(i64::try_from(i).ok()?), new.get(i)?.clone())));
        let keys = keys.collect();
        *prop = Prop { keys, drivers: Vec::new(), held: None, ..Prop { base: base.clone(), ..prop.clone() } };
    }

    /// The tracks written on a layer or a shape, whose values are counted as in `before`.
    fn write_tracks(
        &mut self,
        before: &Project,
        owner: Thing,
        params: &mut ParamSet,
        all: &[Moment],
        tracks: Vec<Track>,
    ) {
        let eval = Eval::new(before);
        let Some(first) = all.first().map(|m| Frame(m.frame as i64)) else { return };
        for (param, new) in tracks {
            let at = Address::new(owner, param);
            let old: Vec<Value> = all.iter().filter_map(|now| eval.value(&at, *now)).collect();
            if let Some(prop) = params.get_mut(param).filter(|_| old.len() == new.len()) {
                self.write_track(prop, first, &old, &new);
            }
        }
    }

    /// As `set_parent` with none, but it goes on moving as it did.
    pub(super) fn loosen_layer(&mut self, id: LayerId, frame: Frame) -> Result<(), EditError> {
        let before = self.project.clone();
        let comp = before.comp_of(Thing::Layer(id)).ok_or(EditError::Missing("the comp"))?;
        let layer = before.layer(id).ok_or(EditError::Missing("the layer"))?;
        let Some(parent) = layer.parent else { return Ok(()) };
        // As long as something that hangs on it is there.
        let hanging = comp.layers().filter(|l| comp.hangs_on(l.id, &[id])).map(|l| l.span);
        let frames = frames_of(hanging.collect());
        let moments: Vec<_> = frames.iter().map(|f| Moment::new(comp.id, *f)).collect();
        let eval = Eval::new(&before);
        // Its own code runs after this too, so only the other one is seen with its code.
        let runner = self.runner.clone();
        let there = runner.eval(&before);
        let tracks = if layer.is_in_space() {
            let above = moving(&frames, |f| there.space(parent, Moment::new(comp.id, f)), axes);
            above.map(|above| space_tracks(&eval, id, &moments, &above))
        } else {
            let above = moving(&frames, |f| there.flat_under(parent, layer.tied_at, Moment::new(comp.id, f)), corners);
            above.map(|above| flat_tracks(&eval, Thing::Layer(id), &moments, &above))
        };
        let Some(tracks) = tracks else { return self.set_parent(id, None, frame) };
        let mut params = layer.params.clone();
        self.write_tracks(&before, Thing::Layer(id), &mut params, &moments, tracks);
        let layer = self.layer(id)?;
        (layer.parent, layer.params) = (None, params);
        Ok(())
    }

    /// The mask as it is when it follows nothing. It goes on moving as it did for all who use it.
    pub(super) fn loose_mask(&mut self, id: MaskId, frame: Frame) -> Result<Mask, EditError> {
        let missing = EditError::Missing("the mask");
        let before = self.project.clone();
        let comp = before.comp_of(Thing::Mask(id)).ok_or(EditError::Missing("the comp"))?;
        let mut mask = Mask::clone(before.mask(id).ok_or(missing)?);
        let tied = mask.clone();
        let Some(followed) = mask.follows.take() else { return Ok(mask) };
        let users = comp.layers().filter(|l| l.id == followed || l.points_at(|t| t == Thing::Mask(id)));
        let frames = frames_of(users.map(|l| l.span).collect());
        let moments: Vec<_> = frames.iter().map(|f| Moment::new(comp.id, *f)).collect();
        let eval = Eval::new(&before);
        let runner = self.runner.clone();
        let there = runner.eval(&before);
        let Some(above) = moving(&frames, |f| there.mask_matrix(&tied, Moment::new(comp.id, f)), corners) else {
            let change = there.mask_matrix(&tied, Moment::new(comp.id, frame));
            mask.items.all_mut().for_each(|(_, shape)| put_in_front(&mut shape.params, &change));
            return Ok(mask);
        };
        for (_, shape) in mask.items.all_mut().filter(|(_, s)| s.params.get("position").is_some()) {
            let owner = Thing::Item(shape.id);
            let tracks = flat_tracks(&eval, owner, &moments, &above);
            self.write_tracks(&before, owner, &mut shape.params, &moments, tracks);
        }
        Ok(mask)
    }

    /// The camera hangs on nothing any more and films the same, by keyframes of its own.
    pub fn free_camera(&mut self, id: LayerId, frame: Frame) -> Result<(), EditError> {
        self.loosen_camera(id, &|_| false, frame)
    }

    /// A camera that no longer has what it hangs on, looks at or keeps sharp, when `goes_along` says so: it goes on
    /// filming the same.
    pub(super) fn loosen_camera(
        &mut self,
        id: LayerId,
        goes_along: &dyn Fn(LayerId) -> bool,
        frame: Frame,
    ) -> Result<(), EditError> {
        let before = self.project.clone();
        let home = Arc::clone(before.comp_of(Thing::Layer(id)).ok_or(EditError::Missing("the comp"))?);
        let layer = before.layer(id).ok_or(EditError::Missing("the layer"))?;
        let stays = |param| match before.prop(&Address::layer(id, param))?.base {
            Value::Ref(Some(Thing::Layer(to))) if !goes_along(to) => Some(to),
            _ => None,
        };
        let (aim, focus) = (stays(LOOK_AT), stays(FOCUS_ON));
        let eval = Eval::new(&before);
        let moments: Vec<_> = frames_of(vec![layer.span]).iter().map(|f| Moment::new(home.id, *f)).collect();
        let views: Vec<_> = moments.iter().map(|now| eval.view_of(&home, id, *now)).collect();
        if layer.parent.is_some_and(|p| !goes_along(p)) {
            self.loosen_layer(id, frame)?;
        }
        let mut tracks: Vec<Track> = Vec::new();
        if let Some(to) = focus {
            let far = views.iter().zip(&moments).map(|(view, now)| view.depth(eval.anchor_spot(to, *now)).max(1.0));
            tracks.push(("focus", far.map(Value::Number).collect()));
            self.prop(&Address::layer(id, FOCUS_ON))?.base = Value::Ref(None);
        }
        // Under a parent that comes along the direction is counted from that one.
        let rest = self.project.layer(id).and_then(|l| l.parent);
        if aim.is_some() {
            let mut last = eval.space_parts(id, moments.first().copied().unwrap_or(Moment::new(home.id, frame))).turn;
            let mut turns = Vec::new();
            for (view, now) in views.iter().zip(&moments) {
                let above = rest.and_then(|p| eval.space(p, *now).inverse()).unwrap_or(Space::IDENTITY);
                last = above.after(&view.place()).parts([0.0; 3], last).turn;
                turns.push(last);
            }
            for (i, param) in ["rotation_x", "rotation_y", "rotation"].into_iter().enumerate() {
                let one = |turn: &Spot| Value::Number(turn.get(i).copied().unwrap_or(0.0));
                tracks.push((param, turns.iter().map(one).collect()));
            }
            self.prop(&Address::layer(id, LOOK_AT))?.base = Value::Ref(None);
        }
        let owner = Thing::Layer(id);
        let now = self.project.clone();
        let mut params = self.layer(id)?.params.clone();
        self.write_tracks(&now, owner, &mut params, &moments, tracks);
        self.layer(id)?.params = params;
        Ok(())
    }
}

/// From the first frame of these to the last.
fn frames_of(spans: Vec<crate::Span>) -> Vec<Frame> {
    let start = spans.iter().map(|s| s.start.0).min().unwrap_or(0);
    let end = spans.iter().map(|s| s.end.0).max().unwrap_or(0);
    (start..end.max(start + 1)).map(Frame).collect()
}
