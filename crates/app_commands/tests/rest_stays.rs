//! One rich project, compared whole before and after: what a command is not about must be exactly as it was.

#![cfg(test)]

use app_commands::timeline::{Aim, Over};
use app_commands::{ActsOn, App, Registry};
use app_project::{
    Address, AnyId, CompId, Handle, LayerId, LayerKind, Moment, Name, Project, Span, Thing, TrackId, Value,
};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;

struct Rich {
    app: App,
    registry: Registry,
    /// A parent, one that hangs on nothing, one after it on the same track, one on a locked track after a gap.
    layers: [LayerId; 4],
    tracks: Vec<TrackId>,
    /// Shown as a clip in the first, at another rate and with a range that does not begin at 0.
    inside: CompId,
}

const AT: Frame = Frame(37);

fn rich() -> Rich {
    let (mut app, registry) = (App::default(), Registry::default());
    registry.run("comp.new", &mut app).unwrap();
    let comp = app.session.comp.unwrap();
    let place = app.place();
    let (layers, inside) = app
        .store
        .edit("setup", place, |e| {
            e.comp(comp)?.range = Span { start: Frame(10), end: Frame(210) };
            let inside = e.add_comp(Name::own("Inside"), [640, 360], Fps::new(50, 1).unwrap(), Frame(120));
            e.comp(inside)?.range.start = Frame(20);
            e.add_track(comp, None)?;
            e.add_track(comp, None)?;
            let tracks: Vec<_> = e.comp(comp)?.tracks.iter().map(|t| t.id).collect();
            let mut add = |track: usize, from, to, kind| {
                let span = Span { start: Frame(from), end: Frame(to) };
                e.add_layer(comp, tracks[track], span, kind, Name::own("Clip"))
            };
            let layers = [
                add(0, 10, 200, LayerKind::Solid)?,
                add(1, 20, 60, LayerKind::Solid)?,
                add(1, 90, 150, LayerKind::Comp { comp: inside })?,
                add(2, 70, 160, LayerKind::Solid)?,
            ];
            for (n, layer) in layers.into_iter().enumerate() {
                let own = Thing::Layer(layer);
                let blur = e.add_item(own, app_project::Family::Effect, "gaussian_blur")?;
                let radius = Address::new(Thing::Item(blur), "radius");
                for (frame, value) in [(25, 3.0), (45, 30.0), (95, 12.0)] {
                    e.set_key(&radius, Frame(frame), &Value::Number(value + n as f64))?;
                    e.set_key(&Address::layer(layer, "opacity"), Frame(frame), &Value::Number(value * 2.0))?;
                }
                let bend = Handle { time: 0.4, value: 2.0 };
                e.prop(&radius)?.keys[0].after = vec![bend];
                e.prop(&radius)?.keys[1].before = vec![bend];
                e.prop(&radius)?.keys[1].hold = true;
                let scale = Value::Pair([50.0, 200.0]);
                e.change_value(&Address::layer(layer, "scale"), Frame(0), &scale, false)?;
                e.add_marker(own, Frame(30 + n as i64))?;
            }
            e.layer(layers[3])?.muted = true;
            e.track(tracks[2])?.locked = true;
            Ok((layers, inside))
        })
        .unwrap();
    app.go_to(AT);
    let tracks = app.comp().unwrap().tracks.iter().map(|t| t.id).collect();
    Rich { app, registry, layers, tracks, inside }
}

impl Rich {
    fn run(&mut self, command: &str) -> bool {
        self.registry.run(command, &mut self.app).is_ok()
    }

    fn at(&self, layer: usize, param: &str) -> Address {
        Address::layer(self.layers[layer], param)
    }
}

/// The places in the file where two projects differ, without the numbers that are given out.
fn changed(before: &Project, after: &Project) -> BTreeSet<String> {
    fn walk(at: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut BTreeSet<String>) {
        use serde_json::Value::{Array, Object};
        match (a, b) {
            _ if a == b => {}
            (Object(a), Object(b)) => {
                for key in a.keys().chain(b.keys()) {
                    let none = serde_json::Value::Null;
                    walk(&format!("{at}/{key}"), a.get(key).unwrap_or(&none), b.get(key).unwrap_or(&none), out);
                }
            }
            (Array(a), Array(b)) if a.len() == b.len() => {
                a.iter().zip(b).enumerate().for_each(|(i, (a, b))| walk(&format!("{at}/{i}"), a, b, out));
            }
            _ => _ = out.insert(at.to_owned()),
        }
    }
    let mut out = BTreeSet::new();
    let [a, b] = [before, after].map(|p| serde_json::to_value(p).unwrap());
    walk("", &a, &b, &mut out);
    out.retain(|path| path != "/next_id");
    out
}

#[test]
fn a_command_for_picked_layers_leaves_all_others_as_they_were() {
    let commands: Vec<String> = Registry::default()
        .iter()
        .filter(|c| c.acts_on == ActsOn::AllSelected)
        .map(|c| c.id.clone())
        // These are about what lies after them too.
        .filter(|id| !id.starts_with("layer.ripple"))
        .collect();
    let mut ran = 0;
    for command in &commands {
        let mut r = rich();
        r.app.pick([r.layers[1]]);
        let before = r.app.store.project().clone();
        if !r.run(command) {
            continue;
        }
        r.app.store.end_drag().ok();
        ran += 1;
        let after = r.app.store.project().clone();
        for n in [0, 2, 3] {
            assert!(before.layer(r.layers[n]) == after.layer(r.layers[n]), "{command} changed layer {n}");
        }
        assert!(before.comp(r.inside) == after.comp(r.inside), "{command} changed another comp");
        let range = |p: &Project| p.comps().next().unwrap().range;
        assert_eq!(range(&before), range(&after), "{command}");
        r.app.store.undo();
        assert!(r.app.store.project().same_content(&before), "{command} is not undone whole");
    }
    assert!(ran > 50, "only {ran} of {} could run", commands.len());
}

#[test]
fn moving_a_clip_moves_all_that_is_on_it_and_nothing_else() {
    let mut r = rich();
    let before = r.app.store.project().clone();
    let shift = app_commands::room::Shift { by: Frame(7), up: 0 };
    r.app.move_clips(&[r.layers[1]], shift, app_commands::room::Shift::default()).unwrap();
    r.app.store.end_drag().unwrap();
    let after = r.app.store.project().clone();
    let keys = |p: &Project, l: LayerId| -> Vec<(i64, Value, bool)> {
        let sets = p.layer(l).unwrap().param_sets().flat_map(|s| s.iter()).map(|(_, prop)| prop.keys.clone());
        sets.flatten().map(|k| (k.frame.0, k.value, k.hold)).collect()
    };
    let moved: Vec<_> = keys(&before, r.layers[1]).into_iter().map(|(f, v, h)| (f + 7, v, h)).collect();
    assert_eq!(keys(&after, r.layers[1]), moved);
    assert_eq!(moved.len(), 6);
    assert_eq!(after.layer(r.layers[1]).unwrap().markers[0].frame, Frame(38));
    for path in changed(&before, &after) {
        assert!(path.contains(&format!("/{}/", r.layers[1].number())), "{path}");
    }
}

#[test]
fn tied_to_a_parent_it_looks_the_same() {
    let mut r = rich();
    let (parent, child) = (r.layers[0], r.layers[1]);
    let (comp, place) = (r.app.session.comp.unwrap(), r.app.place());
    let look = |r: &Rich| r.app.eval().layer_matrix(child, Moment::new(comp, AT));
    let before = (look(&r), r.app.store.project().clone());
    r.app.store.edit("tie", place, |e| e.set_parent(child, Some(parent), AT)).unwrap();
    for at in [[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]] {
        let ([x, y], [x0, y0]) = (look(&r).point(at), before.0.point(at));
        assert!((x - x0).hypot(y - y0) < 1e-6, "{x} {y} was {x0} {y0}");
    }
    let own = format!("/{}/", child.number());
    let after = r.app.store.project().clone();
    assert!(changed(&before.1, &after).iter().all(|p| p.contains(&own)));
}

#[test]
fn a_key_that_gets_another_value_keeps_its_curve() {
    let mut r = rich();
    let blur = r.app.store.project().layer(r.layers[1]).unwrap().items.of(app_project::Family::Effect)[0].id;
    let radius = Address::new(Thing::Item(blur), "radius");
    let place = r.app.place();
    let before = r.app.store.project().prop(&radius).unwrap().keys[1].clone();
    r.app.store.edit("x", place, |e| e.change_value(&radius, Frame(45), &Value::Number(77.0), false)).unwrap();
    let after = r.app.store.project().prop(&radius).unwrap().keys[1].clone();
    assert_eq!(after.value, Value::Number(77.0));
    assert!(before.hold && !before.before.is_empty());
    assert_eq!((before.id, before.hold, before.before), (after.id, after.hold, after.before));
}

#[test]
fn without_its_keys_a_value_stays_as_he_sees_it() {
    let mut r = rich();
    let at = r.at(1, "opacity");
    let (seen, place) = (r.app.value_now(&at).unwrap(), r.app.place());
    r.app.store.edit("x", place, |e| e.clear_keys(&at, AT)).unwrap();
    assert_eq!(r.app.value_now(&at), Some(seen.clone()));
    r.app.go_to(Frame(100));
    assert_eq!(r.app.value_now(&at), Some(seen));
}

#[test]
fn a_gap_is_closed_on_its_own_track_and_never_on_a_locked_one() {
    let mut r = rich();
    let starts = |r: &Rich| r.layers.map(|l| r.app.store.project().layer(l).unwrap().span.start.0);
    let aim = |r: &mut Rich, track: usize, frame| {
        r.app.pick([]);
        let track = Some(r.tracks[track]);
        r.app.session.timeline.aim = Some(Aim { over: Over::Rows, track, frame: Frame(frame) });
    };
    aim(&mut r, 2, 30);
    assert!(!r.run("layer.ripple_delete"), "locked");
    aim(&mut r, 1, 70);
    assert!(r.run("layer.ripple_delete"));
    assert_eq!(starts(&r), [10, 20, 60, 70]);
    r.app.store.undo();
    r.app.pick([r.layers[1]]);
    assert!(r.run("layer.ripple_delete"));
    let left = [0, 2, 3].map(|n| r.app.store.project().layer(r.layers[n]).unwrap().span.start.0);
    assert_eq!(left, [10, 50, 70], "only its own track");
}

#[test]
fn hiding_hides_all_when_one_is_hidden_already() {
    let mut r = rich();
    let place = r.app.place();
    r.app.store.edit("x", place, |e| e.layer(r.layers[0]).map(|l| l.muted = true)).unwrap();
    r.app.pick(r.layers[..3].iter().copied());
    let muted = |r: &Rich| [0, 1, 2].map(|n| r.app.store.project().layer(r.layers[n]).unwrap().muted);
    r.run("km.mute");
    assert_eq!(muted(&r), [true; 3]);
    r.run("km.mute");
    assert_eq!(muted(&r), [false; 3]);
}

#[test]
fn a_comp_in_a_comp_is_as_long_as_its_range_at_its_own_rate() {
    let r = rich();
    let project = r.app.store.project();
    let clip = project.layer(r.layers[2]).unwrap();
    assert_eq!(project.source_seconds(clip), Some(2.0), "100 frames at 50 for each second");
}

#[test]
fn undo_opens_where_it_was_done_and_something_new_ends_redo() {
    let mut r = rich();
    let first = r.app.session.comp.unwrap();
    r.app.pick([r.layers[1]]);
    assert!(r.run("layer.duplicate"));
    r.app.open_comp(r.inside);
    assert!(r.run("layer.new_solid"));
    assert!(r.run("edit.undo"));
    assert_eq!(r.app.session.comp, Some(r.inside));
    assert!(r.run("edit.undo"));
    assert_eq!(r.app.session.comp, Some(first), "there the copy went away again");
    assert!(r.run("edit.redo"));
    assert_eq!(r.app.session.comp, Some(first));
    assert!(r.app.store.next_redo().is_some());
    assert!(r.run("layer.new_empty"));
    assert!(r.app.store.next_redo().is_none(), "what is done now can not be mixed with what was undone");
    assert!(!r.run("edit.redo"));
}
