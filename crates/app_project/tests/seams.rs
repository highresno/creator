//! A layer that goes into a comp, into another comp, or is cut or deleted, looks the same on every frame.

#![cfg(test)]

use app_geom::Mat3;
use app_project::schema::{IN_SPACE, LOOK_AT};
use app_project::{
    Address, CompId, CopyTo, Driver, Edit, EditError, Eval, Family, ItemId, LayerId, LayerKind, MaskId, Moment, Name,
    Place, Project, Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

struct Scene {
    store: Store,
    comp: CompId,
    /// A layer that moves, turns and grows, one more, and one over both. All from 0 to 50.
    mover: LayerId,
    other: LayerId,
    third: LayerId,
}

const FRAMES: [i64; 7] = [0, 7, 13, 20, 31, 44, 49];

fn scene() -> Scene {
    let mut store = Store::default();
    let made = store.edit("setup", Place::default(), |e| {
        let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(50));
        let mut add = || {
            let track = e.add_track(comp, None)?;
            e.add_layer(comp, track, Span { start: Frame(0), end: Frame(50) }, LayerKind::Solid, Name::Source)
        };
        let (mover, other, third) = (add()?, add()?, add()?);
        for (frame, at, turn, scale) in [(0, 300.0, 0.0, 100.0), (20, 900.0, 200.0, 50.0), (45, 700.0, 400.0, 80.0)] {
            e.set_key(&Address::layer(mover, "position"), Frame(frame), &Value::Pair([at, at / 2.0]))?;
            e.set_key(&Address::layer(mover, "rotation"), Frame(frame), &Value::Number(turn))?;
            e.set_key(&Address::layer(mover, "scale"), Frame(frame), &Value::Pair([scale, scale]))?;
        }
        e.set_key(&Address::layer(other, "rotation"), Frame(10), &Value::Number(15.0))?;
        e.set_key(&Address::layer(other, "rotation"), Frame(30), &Value::Number(-40.0))?;
        Ok((comp, mover, other, third))
    });
    let (comp, mover, other, third) = made.unwrap();
    Scene { store, comp, mover, other, third }
}

impl Scene {
    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    fn project(&self) -> Arc<Project> {
        Arc::clone(self.store.project())
    }

    /// A mask with one shape, used by these layers.
    fn mask(&mut self, follows: Option<LayerId>, users: &[LayerId]) -> (MaskId, ItemId) {
        let comp = self.comp;
        self.edit(|e| {
            let mask = e.add_mask(comp, Name::own("Mask"), follows)?;
            let shape = e.add_item(Thing::Mask(mask), Family::Shape, "outline")?;
            users.iter().try_for_each(|l| use_mask(e, *l, mask))?;
            Ok((mask, shape))
        })
    }

    /// A mask on one layer that is cut out by another.
    fn matte(&mut self, user: LayerId, source: LayerId) -> (MaskId, ItemId) {
        let comp = self.comp;
        self.edit(|e| {
            let mask = e.add_mask(comp, Name::own("Matte"), Some(user))?;
            let part = e.add_item(Thing::Mask(mask), Family::Shape, "matte")?;
            let to = Value::Ref(Some(Thing::Layer(source)));
            e.change_value(&Address::new(Thing::Item(part), "layer"), Frame(0), &to, false)?;
            use_mask(e, user, mask)?;
            Ok((mask, part))
        })
    }

    fn nest(&mut self, layers: &[LayerId]) -> (CompId, LayerId) {
        self.edit(|e| e.nest_layers(layers, Name::own("Inside"), Frame(20)))
    }
}

fn use_mask(e: &mut Edit<'_>, layer: LayerId, mask: MaskId) -> Result<(), EditError> {
    let effect = e.add_item(Thing::Layer(layer), Family::Effect, "mask")?;
    let to = Value::Ref(Some(Thing::Mask(mask)));
    e.change_value(&Address::new(Thing::Item(effect), "mask"), Frame(0), &to, false)
}

/// The mask that the first Mask effect on a layer uses, its first shape, and the layer that shape is cut out by.
fn used(project: &Project, layer: LayerId) -> (MaskId, ItemId, Option<LayerId>) {
    let effect = &project.layer(layer).unwrap().items.of(Family::Effect)[0];
    let Value::Ref(Some(Thing::Mask(mask))) = effect.params.get("mask").unwrap().base else { panic!("no mask") };
    let shape = &project.mask(mask).unwrap().items.of(Family::Shape)[0];
    let source = match shape.params.get("layer").map(|p| &p.base) {
        Some(Value::Ref(Some(Thing::Layer(l)))) => Some(*l),
        _ => None,
    };
    (mask, shape.id, source)
}

fn near(a: &Mat3, b: &Mat3, what: &str) {
    for at in [[0.0, 0.0], [800.0, 0.0], [0.0, 600.0]] {
        let ([ax, ay], [bx, by]) = (a.point(at), b.point(at));
        assert!((ax - bx).hypot(ay - by) < 0.5, "{what}: {:?} {:?}", a.point(at), b.point(at));
    }
}

fn placed(project: &Project, layer: LayerId, frame: i64) -> Mat3 {
    let comp = project.comp_of(Thing::Layer(layer)).unwrap().id;
    Eval::new(project).layer_matrix(layer, Moment::new(comp, Frame(frame)))
}

/// Where the shape of a mask lies in its comp.
fn shape(project: &Project, mask: MaskId, shape: ItemId, frame: i64) -> Mat3 {
    let comp = project.comp_of(Thing::Mask(mask)).unwrap().id;
    let (eval, now, owner) = (Eval::new(project), Moment::new(comp, Frame(frame)), Thing::Item(shape));
    let above = project.mask(mask).unwrap().follows.map_or(Mat3::IDENTITY, |l| eval.layer_matrix(l, now));
    let [sx, sy] = eval.pair(owner, "scale", now).map(|n| n / 100.0);
    above
        .after(&Mat3::moved(eval.pair(owner, "position", now)))
        .after(&Mat3::rotated(eval.number(owner, "rotation", now)))
        .after(&Mat3::scaled([sx, sy]))
}

fn all(at: impl Fn(i64) -> Mat3) -> Vec<Mat3> {
    FRAMES.iter().map(|f| at(*f)).collect()
}

fn same(before: &[Mat3], after: &[Mat3], what: &str) {
    for ((a, b), frame) in before.iter().zip(after).zip(FRAMES) {
        near(a, b, &format!("{what}, frame {frame}"));
    }
}

#[test]
fn a_child_goes_on_moving_when_only_one_of_the_two_goes_into_a_comp() {
    for goes_in in [0, 1] {
        let mut s = scene();
        let (mover, other) = (s.mover, s.other);
        s.edit(|e| e.set_parent(other, Some(mover), Frame(20)));
        let before = all(|f| placed(&s.project(), other, f));
        s.nest(&[[other, mover][goes_in]]);
        let project = s.project();
        assert_eq!(project.layer(other).unwrap().parent, None);
        same(&before, &all(|f| placed(&project, other, f)), "the child");
        let keys = project.prop(&Address::layer(other, "position")).unwrap().keys.len();
        assert!((3..50).contains(&keys), "{keys} keys");
    }
}

#[test]
fn a_child_of_something_that_stands_still_keeps_its_own_keys() {
    let mut s = scene();
    let (third, other) = (s.third, s.other);
    s.edit(|e| {
        e.change_value(&Address::layer(third, "rotation"), Frame(0), &Value::Number(30.0), false)?;
        e.set_parent(other, Some(third), Frame(0))
    });
    let before = all(|f| placed(&s.project(), other, f));
    s.nest(&[other]);
    same(&before, &all(|f| placed(&s.project(), other, f)), "the child");
    assert_eq!(s.project().prop(&Address::layer(other, "rotation")).unwrap().keys.len(), 2);
}

#[test]
fn a_shared_mask_stays_where_it_is_on_both_sides() {
    for goes_in in [0, 1] {
        let mut s = scene();
        let layers = [s.mover, s.other];
        let (mask, outline) = s.mask(Some(s.mover), &layers);
        let before = all(|f| shape(&s.project(), mask, outline, f));
        s.nest(&[layers[goes_in]]);
        let project = s.project();
        for layer in layers {
            let (mask, outline, _) = used(&project, layer);
            assert_eq!(
                project.comp_of(Thing::Mask(mask)).unwrap().id,
                project.comp_of(Thing::Layer(layer)).unwrap().id
            );
            same(&before, &all(|f| shape(&project, mask, outline, f)), "the mask");
        }
    }
}

#[test]
fn a_mask_goes_on_moving_when_the_layer_it_follows_is_deleted() {
    let mut s = scene();
    let (mover, other) = (s.mover, s.other);
    let (mask, outline) = s.mask(Some(mover), &[mover, other]);
    let before = all(|f| shape(&s.project(), mask, outline, f));
    s.edit(|e| e.remove(&[Thing::Layer(mover)], Frame(20)));
    same(&before, &all(|f| shape(&s.project(), mask, outline, f)), "the mask");
}

#[test]
fn what_cuts_a_layer_out_is_there_on_both_sides() {
    // The one that is cut out goes in: a copy nobody sees goes with it.
    let mut s = scene();
    let (mover, other, comp) = (s.mover, s.other, s.comp);
    s.matte(other, mover);
    let before = all(|f| placed(&s.project(), mover, f));
    let (inner, _) = s.nest(&[other]);
    let project = s.project();
    let copy = used(&project, other).2.expect("still cut out");
    assert!(copy != mover && project.layer(copy).unwrap().muted);
    assert_eq!(project.comp_of(Thing::Layer(copy)).unwrap().id, inner);
    same(&before, &all(|f| placed(&project, copy, f)), "the copy");
    assert_eq!(project.comp(comp).unwrap().layers().count(), 3, "nothing is left of it outside");
    // The one that cuts goes in: the new comp does the same.
    let mut s = scene();
    s.matte(s.other, s.mover);
    let (_, layer) = s.nest(&[s.mover]);
    assert_eq!(used(&s.project(), s.other).2, Some(layer));
    // Not when it goes in with something else that would be seen in it.
    let mut s = scene();
    s.matte(s.other, s.mover);
    let before = all(|f| placed(&s.project(), s.mover, f));
    s.nest(&[s.mover, s.third]);
    let project = s.project();
    let copy = used(&project, s.other).2.expect("still cut out");
    assert!(project.layer(copy).unwrap().muted);
    same(&before, &all(|f| placed(&project, copy, f)), "the copy");
}

#[test]
fn a_clip_that_cuts_out_others_can_be_cut() {
    let mut s = scene();
    let (mover, other) = (s.mover, s.other);
    let (mask, _) = s.matte(other, mover);
    let after = s.edit(|e| e.split_layer(mover, Frame(20)));
    let project = s.project();
    let parts = project.mask(mask).unwrap().items.of(Family::Shape);
    let layer = |i: usize| parts[i].params.get("layer").unwrap().base.clone();
    assert_eq!((layer(0), layer(1)), (Value::Ref(Some(Thing::Layer(mover))), Value::Ref(Some(Thing::Layer(after)))));
    assert_eq!(parts[1].params.get("combine").unwrap().base, Value::choice("add"));
    assert!(!project.misses_half(mover, after));
}

#[test]
fn a_copy_in_another_comp_looks_as_it_did() {
    let mut s = scene();
    let (comp, mover, other, third) = (s.comp, s.mover, s.other, s.third);
    s.edit(|e| e.set_parent(other, Some(mover), Frame(20)));
    let (shared, outline) = s.mask(Some(mover), &[other, third]);
    s.edit(|e| {
        let driver = Driver { component: None, source: Address::layer(mover, "rotation"), source_component: None };
        e.add_driver(&Address::layer(third, "rotation"), driver)
    });
    let before = s.project();
    let there = s.edit(|e| Ok(e.add_comp(Name::own("There"), [1920, 1080], Fps::FPS_25, Frame(50))));
    let paste = |s: &mut Scene, layer| {
        s.edit(|e| {
            let track = e.add_track(there, None)?;
            Ok(e.paste_layers(&before, there, &[CopyTo { layer, track, by: Frame(0) }])?[0])
        })
    };
    let copy = paste(&mut s, other);
    let project = s.project();
    same(&all(|f| placed(&before, other, f)), &all(|f| placed(&project, copy, f)), "the child");
    let (mask, own, _) = used(&project, copy);
    assert!(mask != shared && project.comp_of(Thing::Mask(mask)).unwrap().id == there);
    same(&all(|f| shape(&before, shared, outline, f)), &all(|f| shape(&project, mask, own, f)), "the mask");
    let copy = paste(&mut s, third);
    let project = s.project();
    assert_eq!(project.prop(&Address::layer(copy, "rotation")).unwrap().drivers.len(), 1, "it still follows");
    same(&all(|f| placed(&before, third, f)), &all(|f| placed(&project, copy, f)), "what follows");
    // What it followed is gone meanwhile.
    s.edit(|e| e.remove(&[Thing::Layer(mover)], Frame(0)));
    let copy = paste(&mut s, third);
    same(&all(|f| placed(&before, third, f)), &all(|f| placed(&s.project(), copy, f)), "without what it followed");
    assert_eq!(s.project().comp(comp).unwrap().layers().count(), 2);
}

#[test]
fn a_camera_goes_on_filming_the_same() {
    let mut s = scene();
    let (comp, mover, other) = (s.comp, s.mover, s.other);
    for has_aim in [true, false] {
        let camera = s.edit(|e| {
            e.change_value(&Address::layer(other, IN_SPACE), Frame(0), &Value::Bool(true), false)?;
            let track = e.add_track(comp, None)?;
            let camera = e.add_layer(
                comp,
                track,
                Span { start: Frame(0), end: Frame(50) },
                LayerKind::Camera,
                Name::own("Camera"),
            )?;
            if has_aim {
                let to = Value::Ref(Some(Thing::Layer(mover)));
                e.change_value(&Address::layer(camera, LOOK_AT), Frame(0), &to, false)?;
            } else {
                e.set_parent(camera, Some(mover), Frame(20))?;
            }
            Ok(camera)
        });
        let before = all(|f| placed(&s.project(), other, f));
        s.nest(&[other]);
        same(&before, &all(|f| placed(&s.project(), other, f)), if has_aim { "looks at it" } else { "hangs on it" });
        s.store.undo();
        s.edit(|e| e.remove(&[Thing::Layer(camera)], Frame(0)));
    }
}

#[test]
fn a_turned_layer_keeps_its_angle_under_a_mirrored_parent() {
    let mut s = scene();
    let (third, other) = (s.third, s.other);
    s.edit(|e| e.change_value(&Address::layer(third, "scale"), Frame(0), &Value::Pair([-100.0, 100.0]), false));
    let before = all(|f| placed(&s.project(), other, f));
    s.edit(|e| e.set_parent(other, Some(third), Frame(0)));
    same(&before, &all(|f| placed(&s.project(), other, f)), "tied");
    s.edit(|e| e.set_parent(other, None, Frame(0)));
    same(&before, &all(|f| placed(&s.project(), other, f)), "free again");
}

#[test]
fn a_group_gets_the_comp_in_place_of_what_was_all_in_it() {
    let mut scene = scene();
    let [a, b, c] = [scene.mover, scene.other, scene.third];
    let comp = scene.comp;
    let whole = scene.edit(|e| e.add_group(comp, vec![c, a, b]));
    let part = scene.edit(|e| e.add_group(comp, vec![b, c]));
    let (_, layer) = scene.nest(&[a, b]);
    let in_group =
        |id| scene.store.project().comp(comp).unwrap().groups.iter().find(|g| g.id == id).unwrap().layers.clone();
    assert_eq!((in_group(whole), in_group(part)), (vec![c, layer], vec![c]));
}

#[test]
fn it_is_known_who_is_cut_out_by_a_layer() {
    let mut scene = scene();
    let [user, source, other] = [scene.mover, scene.other, scene.third];
    scene.matte(user, source);
    let project = scene.store.project();
    assert_eq!(project.need_these(&[source]), [user]);
    assert!(project.need_these(&[source, user]).is_empty() && project.need_these(&[other, user]).is_empty());
}
