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
            e.set_key(&Address::layer(clip, "opacity"), Frame(20), &Value::Number(50.0))?;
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

// ---------- pre-compose ----------

#[test]
fn layers_become_a_comp_that_takes_their_place() {
    let mut s = scene();
    let (home, clip) = (s.comp, s.clip);
    let (below, above, child) = s
        .edit(|e| {
            let track = e.comp(home)?.tracks[0].id;
            let add = |e: &mut Edit<'_>, from: i64, on| {
                let span = Span { start: Frame(from), end: Frame(from + 30) };
                e.add_layer(home, on, span, LayerKind::Solid, Name::own("Another"))
            };
            let below = add(e, 80, track)?;
            let top = e.add_track(home, None)?;
            e.track(top)?.name = Some(Name::own("Titles"));
            let above = add(e, 40, top)?;
            let child = add(e, 0, top)?;
            e.set_parent(child, Some(clip), Frame(0))?;
            e.change_value(&Address::layer(above, "blend"), Frame(0), &Value::Choice("screen".into()), false)?;
            Ok((below, above, child))
        })
        .unwrap();
    let (inner, layer) = s.edit(|e| e.nest_layers(&[above, clip], Name::own("Inside"), Frame(20))).unwrap();
    let project = s.store.project();
    let made = project.comp(inner).unwrap();
    assert_eq!(made.range, Span { start: Frame(0), end: Frame(60) });
    assert_eq!((made.tracks.len(), made.layers().count()), (2, 2));
    assert_eq!(made.tracks[1].name, Some(Name::own("Titles")));
    assert_eq!((s.clip(clip), s.clip(above)), ((0, 50, 0.0), (30, 60, 0.0)));
    assert_eq!(s.keys(clip), [10]);
    let shown = project.layer(layer).unwrap();
    assert_eq!(
        (shown.kind.clone(), shown.span),
        (LayerKind::Comp { comp: inner }, Span { start: Frame(10), end: Frame(70) })
    );
    let left = project.comp(home).unwrap();
    assert_eq!(left.layers().map(|l| l.id).collect::<Vec<_>>(), [below, child, layer]);
    // Something else lies there at that time, so it gets a track of its own, right above.
    assert_eq!((left.tracks.len(), left.tracks[2].id), (3, shown.track));
    assert_eq!(project.layer(child).unwrap().parent, None);
    assert_eq!(project.value(&Address::layer(above, "blend"), Frame(0)), Some(Value::Choice("screen".into())));
    s.store.undo();
    assert_eq!(s.store.project().comps().count(), 1);
}

#[test]
fn alone_a_layer_leaves_its_blend_mode_outside() {
    let mut s = scene();
    let clip = s.clip;
    let blend = |id| Address::layer(id, "blend");
    s.edit(|e| e.change_value(&blend(clip), Frame(0), &Value::Choice("add".into()), false)).unwrap();
    let (_, layer) = s.edit(|e| e.nest_layers(&[clip], Name::own("Inside"), Frame(0))).unwrap();
    let is = |id| s.store.project().value(&blend(id), Frame(0)).unwrap();
    assert_eq!((is(clip), is(layer)), (Value::Choice("normal".into()), Value::Choice("add".into())));
}

#[test]
fn a_mask_goes_along_and_one_that_is_still_used_is_there_twice() {
    let mut s = scene();
    let (home, clip) = (s.comp, s.clip);
    let use_mask = |e: &mut Edit<'_>, layer, mask| {
        let effect = e.add_item(Thing::Layer(layer), app_project::Family::Effect, "mask")?;
        let at = Address { owner: Thing::Item(effect), param: app_project::ParamKey::new("mask") };
        e.change_value(&at, Frame(0), &Value::Ref(Some(Thing::Mask(mask))), false)
    };
    let (own, shared) = s
        .edit(|e| {
            let track = e.add_track(home, None)?;
            let span = Span { start: Frame(0), end: Frame(9) };
            let other = e.add_layer(home, track, span, LayerKind::Solid, Name::own("Another"))?;
            let own = e.add_mask(home, Name::own("Own"), Some(clip))?;
            let shared = e.add_mask(home, Name::own("Shared"), Some(other))?;
            use_mask(e, clip, own)?;
            use_mask(e, clip, shared)?;
            use_mask(e, other, shared)?;
            Ok((own, shared))
        })
        .unwrap();
    let (inner, _) = s.edit(|e| e.nest_layers(&[clip], Name::own("Inside"), Frame(0))).unwrap();
    let project = s.store.project();
    let inside: Vec<_> = project.comp(inner).unwrap().masks().map(|m| (m.id, m.follows)).collect();
    assert_eq!((inside.len(), inside[0]), (2, (own, Some(clip))));
    assert!(inside[1].0 != shared && inside[1].1.is_none());
    assert_eq!(project.comp(home).unwrap().masks().map(|m| m.id).collect::<Vec<_>>(), [shared]);
    let used: Vec<_> = project
        .layer(clip)
        .unwrap()
        .items
        .of(app_project::Family::Effect)
        .iter()
        .map(|e| e.params.get("mask").unwrap().base.clone())
        .collect();
    assert_eq!(used, inside.iter().map(|(id, _)| Value::Ref(Some(Thing::Mask(*id)))).collect::<Vec<_>>());
}

#[test]
fn what_follows_across_the_border_keeps_its_time() {
    let mut s = scene();
    let (home, clip) = (s.comp, s.clip);
    let other = s
        .edit(|e| {
            let track = e.add_track(home, None)?;
            let span = Span { start: Frame(0), end: Frame(90) };
            let other = e.add_layer(home, track, span, LayerKind::Solid, Name::own("Another"))?;
            let from = Address::layer(clip, "opacity");
            e.add_driver(
                &Address::layer(other, "opacity"),
                app_project::Driver { component: None, source: from, source_component: None },
            )?;
            Ok(other)
        })
        .unwrap();
    s.edit(|e| e.set_key(&Address::layer(clip, "opacity"), Frame(40), &Value::Number(90.0))).unwrap();
    let at = |s: &Scene| s.store.project().value(&Address::layer(other, "opacity"), Frame(30));
    let before = at(&s);
    let (inner, _) = s.edit(|e| e.nest_layers(&[clip], Name::own("Inside"), Frame(0))).unwrap();
    assert_eq!(at(&s), before);
    assert_eq!(s.store.project().comp(inner).unwrap().range, Span { start: Frame(10), end: Frame(60) });
}

/// A layer with a mask that follows it, one that lies in the comp, and a key on frame 20 in each.
#[test]
fn a_mask_goes_in_time_with_the_layer_it_follows() {
    let mut s = scene();
    let (home, clip) = (s.comp, s.clip);
    let parts = s.edit(|e| {
        let mut add = |follows, paints| {
            let name = Name::own("M");
            let mask = if paints { e.add_painting(home, name, follows)? } else { e.add_mask(home, name, follows)? };
            let part = e.add_item(Thing::Mask(mask), app_project::Family::Shape, "strokes")?;
            e.set_key(&Address::new(Thing::Item(part), "rotation"), Frame(20), &Value::Number(5.0))?;
            Ok((mask, part))
        };
        Ok([add(Some(clip), false)?, add(Some(clip), true)?, add(None, false)?])
    });
    let parts = parts.unwrap();
    let frames = |s: &Scene, part| {
        let prop = s.store.project().prop(&Address::new(Thing::Item(part), "rotation")).unwrap();
        prop.keys.iter().map(|k| k.frame.0).collect::<Vec<_>>()
    };
    s.edit(|e| e.move_layer(clip, Frame(5))).unwrap();
    assert_eq!(parts.map(|(_, part)| frames(&s, part)), [[25], [25], [20]]);
    // A copy that lands later has its own masks, as much later, and the first ones stay.
    let track = s.store.project().layer(clip).unwrap().track;
    let new = s.edit(|e| {
        let use_it = e.add_item(Thing::Layer(clip), app_project::Family::Effect, "paint")?;
        let to = Value::Ref(Some(Thing::Mask(parts[1].0)));
        e.change_value(&Address::new(Thing::Item(use_it), "painting"), Frame(0), &to, false)?;
        e.copy_layers(home, &[CopyTo { layer: clip, track, by: Frame(100) }])
    });
    let new = new.unwrap()[0];
    assert_eq!(parts.map(|(_, part)| frames(&s, part)), [[25], [25], [20]]);
    let project = s.store.project();
    let copies: Vec<_> = project.comp(home).unwrap().masks().filter(|m| m.follows == Some(new)).collect();
    assert_eq!(copies.iter().map(|m| m.paints).collect::<Vec<_>>(), [false, true]);
    for mask in &copies {
        assert_eq!(frames(&s, mask.items.of(app_project::Family::Shape)[0].id), [125]);
    }
    let user = &project.layer(new).unwrap().items.of(app_project::Family::Effect)[0];
    assert_eq!(project.painting_of(user).unwrap().id, copies[1].id, "it shows its own");
}
