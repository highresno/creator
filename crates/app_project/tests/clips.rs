//! Cutting clips, markers and groups of layers.

#![cfg(test)]

use app_project::{
    Address, AnyId, CompId, CopyTo, Edit, EditError, LayerId, LayerKind, Name, Place, Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};

struct Scene {
    store: Store,
    comp: CompId,
    clip: LayerId,
}

/// One solid from frame 10 to 60 at 25 frames per second, with a key on frame 20.
fn scene() -> Scene {
    let mut store = Store::default();
    let (comp, clip) = store
        .edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250));
            let track = e.comp(comp)?.tracks[0].id;
            let span = Span { start: Frame(10), end: Frame(60) };
            let clip = e.add_layer(comp, track, span, LayerKind::Solid, Name::own("Solid"))?;
            e.change_value(&Address::layer(clip, "opacity"), Frame(20), &Value::Number(50.0), true)?;
            Ok((comp, clip))
        })
        .unwrap();
    Scene { store, comp, clip }
}

impl Scene {
    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        self.store.edit("test", Place::default(), change)
    }
    /// Start, end and where in the source the clip begins.
    fn clip(&self, id: LayerId) -> (i64, i64, f64) {
        let layer = self.store.project().layer(id).unwrap();
        (layer.span.start.0, layer.span.end.0, layer.source_start)
    }
    /// Frame and length of each marker on something.
    fn markers(&self, owner: Thing) -> Vec<(i64, i64)> {
        let project = self.store.project();
        let list = match owner {
            Thing::Layer(id) => &project.layer(id).unwrap().markers,
            _ => &project.comp(self.comp).unwrap().markers,
        };
        list.iter().map(|m| (m.frame.0, m.length.0)).collect()
    }
    fn mark(&mut self, owner: Thing, frame: i64, length: i64) -> app_project::MarkerId {
        self.edit(|e| {
            let id = e.add_marker(owner, Frame(frame))?;
            e.marker(id)?.length = Frame(length);
            Ok(id)
        })
        .unwrap()
    }
    fn keys(&self, id: LayerId) -> Vec<i64> {
        self.store.project().prop(&Address::layer(id, "opacity")).unwrap().keys.iter().map(|k| k.frame.0).collect()
    }
}

#[test]
fn trimming_keeps_the_picture_the_keys_and_the_markers_where_they_are() {
    let mut s = scene();
    let clip = s.clip;
    s.mark(Thing::Layer(clip), 15, 0);
    s.edit(|e| e.trim_start(clip, Frame(35))).unwrap();
    s.edit(|e| e.trim_end(clip, Frame(50))).unwrap();
    assert_eq!((s.clip(clip), s.keys(clip)), ((35, 50, 1.0), vec![20]));
    assert_eq!(s.markers(Thing::Layer(clip)), [(15, 0)]);
    assert_eq!(s.store.project().layer(clip).unwrap().shown_markers().count(), 0, "outside the clip now");
    s.edit(|e| e.trim_start(clip, Frame(10))).unwrap();
    assert_eq!((s.clip(clip).2, s.store.project().layer(clip).unwrap().shown_markers().count()), (0.0, 1));
    assert!(s.edit(|e| e.trim_end(clip, Frame(10))).is_err(), "a clip is at least one frame");
}

#[test]
fn a_cut_gives_two_clips_that_together_are_the_old_one() {
    let mut s = scene();
    let (comp, clip) = (s.comp, s.clip);
    for (frame, length) in [(12, 0), (20, 30), (35, 0), (40, 5)] {
        s.mark(Thing::Layer(clip), frame, length);
    }
    let group = s.edit(|e| e.add_group(comp, vec![clip])).unwrap();
    let after = s.edit(|e| e.split_layer(clip, Frame(35))).unwrap();
    assert_eq!((s.clip(clip), s.clip(after)), ((10, 35, 0.0), (35, 60, 1.0)));
    assert_eq!((s.keys(clip), s.keys(after)), (vec![20], vec![20]));
    assert_eq!(s.markers(Thing::Layer(clip)), [(12, 0), (20, 15)]);
    assert_eq!(s.markers(Thing::Layer(after)), [(35, 15), (35, 0), (40, 5)]);
    assert_eq!(s.store.project().group(group).unwrap().layers, [clip, after]);
    s.store.undo().unwrap();
    assert_eq!((s.clip(clip), s.markers(Thing::Layer(clip)).len()), ((10, 60, 0.0), 4));
}

#[test]
fn slipping_moves_the_picture_and_its_markers_but_not_the_clip_or_its_keys() {
    let mut s = scene();
    let clip = s.clip;
    s.mark(Thing::Layer(clip), 30, 0);
    s.edit(|e| e.slip(clip, Frame(-25))).unwrap();
    assert_eq!((s.clip(clip), s.keys(clip)), ((10, 60, 1.0), vec![20]));
    assert_eq!(s.markers(Thing::Layer(clip)), [(5, 0)]);
}

#[test]
fn markers_follow_their_clip_and_copies_get_their_own() {
    let mut s = scene();
    let (comp, clip) = (s.comp, s.clip);
    let mine = s.mark(Thing::Layer(clip), 30, 4);
    let track = s.store.project().layer(clip).unwrap().track;
    let to = CopyTo { layer: clip, track, by: Frame(100) };
    let copy = s.edit(|e| e.copy_layers(comp, &[to])).unwrap()[0];
    s.edit(|e| e.move_layer(clip, Frame(5))).unwrap();
    assert_eq!(s.markers(Thing::Layer(clip)), [(35, 4)]);
    assert_eq!(s.markers(Thing::Layer(copy)), [(130, 4)]);
    let other = s.store.project().layer(copy).unwrap().markers[0].id;
    assert_ne!(mine.number(), other.number());
    assert_eq!(s.store.project().marker(other).unwrap().1.unwrap().id, copy);
}

#[test]
fn markers_are_named_removed_and_found_like_everything_else() {
    let mut s = scene();
    let (comp, clip) = (s.comp, s.clip);
    let (on_comp, on_clip) = (s.mark(Thing::Comp(comp), 40, 0), s.mark(Thing::Layer(clip), 30, 0));
    s.edit(|e| e.rename(Thing::Marker(on_comp), " Drop ")).unwrap();
    let name = |s: &Scene, id| s.store.project().marker(id).unwrap().0.name.clone();
    assert_eq!((name(&s, on_comp), name(&s, on_clip)), (Some(Name::own("Drop")), None));
    s.edit(|e| e.rename(Thing::Marker(on_comp), "")).unwrap();
    assert_eq!(name(&s, on_comp), None);
    assert_eq!(s.store.project().comp_of(Thing::Marker(on_clip)).unwrap().id, comp);
    s.edit(|e| e.remove(&[Thing::Marker(on_comp), Thing::Marker(on_clip)], Frame(0))).unwrap();
    assert_eq!((s.markers(Thing::Comp(comp)), s.markers(Thing::Layer(clip))), (vec![], vec![]));
    assert!(s.store.project().marker(on_clip).is_none());
    let backwards = s.edit(|e| {
        let marker = e.add_marker(Thing::Comp(comp), Frame(9))?;
        e.marker(marker)?.length = Frame(-1);
        Ok(())
    });
    assert!(backwards.is_err());
}

#[test]
fn a_layer_that_goes_leaves_its_groups_and_its_markers_go_with_it() {
    let mut s = scene();
    let (comp, clip) = (s.comp, s.clip);
    let marker = s.mark(Thing::Layer(clip), 30, 0);
    let groups: Vec<_> = (0..2).map(|_| s.edit(|e| e.add_group(comp, vec![clip])).unwrap()).collect();
    let numbered = |n| Name::Numbered { kind: "group".into(), number: n };
    let names: Vec<_> = groups.iter().map(|g| s.store.project().group(*g).unwrap().name.clone()).collect();
    assert_eq!(names, [numbered(1), numbered(2)]);
    s.edit(|e| e.remove(&[Thing::Group(groups[0])], Frame(0))).unwrap();
    s.edit(|e| e.remove(&[Thing::Layer(clip)], Frame(0))).unwrap();
    assert!(s.store.project().group(groups[1]).unwrap().layers.is_empty());
    assert!(s.store.project().marker(marker).is_none());
    s.store.undo().unwrap();
    assert_eq!(s.store.project().group(groups[1]).unwrap().layers, [clip]);
    s.edit(|e| e.remove(&[Thing::Comp(comp)], Frame(0))).unwrap();
}

#[test]
fn a_locked_clip_keeps_its_markers() {
    let mut s = scene();
    let clip = s.clip;
    let marker = s.mark(Thing::Layer(clip), 30, 0);
    let track = s.store.project().layer(clip).unwrap().track;
    s.edit(|e| e.track(track).map(|t| t.locked = true)).unwrap();
    assert!(s.edit(|e| e.remove(&[Thing::Marker(marker)], Frame(0))).is_err());
    assert!(s.edit(|e| e.split_layer(clip, Frame(35))).is_err());
}
