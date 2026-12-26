//! What the commands of the timeline do, one by one, to the same clips.

#![cfg(test)]

use app_commands::keys::Panel;
use app_commands::timeline::{Aim, Over};
use app_commands::value_rows::{RowGroup, ValueRow};
use app_commands::{App, Mode, Registry, TimelineTool, ViewRequest};
use app_project::{LayerId, LayerKind, Name, Place, Span, Thing, TrackId};
use app_time::Frame;

struct Bench {
    app: App,
    registry: Registry,
    /// Two after each other on the lowest track, at 0 to 50 and 60 to 100, and one over both at 0 to 100.
    clips: [LayerId; 3],
}

type Spans = Vec<(i64, i64)>;

impl Bench {
    fn new() -> Self {
        let (mut app, registry) = (App::default(), Registry::default());
        // Tracks are closed there.
        app.set_mode(Mode::Edit);
        registry.run("comp.new", &mut app).unwrap();
        let (comp, low) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
        let clips = app.store.edit("setup", Place::default(), |e| {
            let high = e.add_track(comp, None)?;
            let mut add = |track, start, end| {
                let span = Span { start: Frame(start), end: Frame(end) };
                e.add_layer(comp, track, span, LayerKind::Solid, Name::Source)
            };
            Ok([add(low, 0, 50)?, add(low, 60, 100)?, add(high, 0, 100)?])
        });
        Self { app, registry, clips: clips.unwrap() }
    }

    fn pick(&mut self, numbers: &[usize]) -> &mut Self {
        let picked: Vec<_> = numbers.iter().map(|n| self.clips[*n]).collect();
        self.app.pick(picked);
        self
    }

    fn at(&mut self, frame: i64) -> &mut Self {
        self.app.go_to(Frame(frame));
        self
    }

    fn run(&mut self, command: &str) -> &mut Self {
        self.registry.run(command, &mut self.app).unwrap_or_else(|e| panic!("{command}: {e:?}"));
        self
    }

    fn undo(&mut self) -> &mut Self {
        self.run("edit.undo")
    }

    fn grey(&self, command: &str) -> bool {
        self.registry.why_not(command, &self.app).is_some()
    }

    fn track(&self, number: usize) -> TrackId {
        self.app.comp().unwrap().tracks[number].id
    }

    fn point(&mut self, track: usize, frame: i64) -> &mut Self {
        let track = Some(self.track(track));
        self.app.session.timeline.aim = Some(Aim { over: Over::Rows, track, frame: Frame(frame) });
        self
    }

    /// From and to of the clips on a track.
    fn spans(&self, track: usize) -> Spans {
        let comp = self.app.comp().unwrap();
        let Some(track) = comp.tracks.get(track) else { return Vec::new() };
        let on = comp.layers().filter(|l| l.track == track.id);
        let mut spans: Vec<_> = on.map(|l| (l.span.start.0, l.span.end.0)).collect();
        spans.sort_unstable();
        spans
    }

    fn picked(&self) -> Vec<usize> {
        (0..3).filter(|n| self.app.session.picked.contains(&self.clips[*n])).collect()
    }

    fn keys(&self, clip: usize, param: &str) -> Vec<i64> {
        let layer = self.app.store.project().layer(self.clips[clip]).unwrap();
        layer.params.get(param).unwrap().keys.iter().map(|k| k.frame.0).collect()
    }

    fn asked(&mut self) -> Vec<ViewRequest> {
        std::mem::take(&mut self.app.requests)
    }

    fn frame(&self) -> i64 {
        self.app.session.frame.0
    }

    /// After these commands one by one, the frame he is at.
    fn goes(&mut self, steps: &[(&str, i64)]) {
        for (command, frame) in steps {
            self.run(command);
            assert_eq!(self.frame(), *frame, "{command}");
        }
    }
}

#[test]
fn a_cut_goes_through_all_picked_clips_or_through_everything() {
    let mut b = Bench::new();
    b.pick(&[0, 2]).at(20).run("layer.split");
    assert_eq!((b.spans(0), b.spans(1)), (vec![(0, 20), (20, 50), (60, 100)], vec![(0, 20), (20, 100)]));
    assert_eq!(b.app.session.picked.len(), 2, "the new halves are picked");
    b.undo();
    assert_eq!(b.app.comp().unwrap().layers().count(), 3, "in one step");
    b.pick(&[0]).at(80);
    assert!(b.grey("layer.split"));
    b.run("layer.split_all");
    assert_eq!((b.spans(0).len(), b.spans(1).len()), (3, 2));
}

#[test]
fn trims_bring_the_ends_to_the_playhead_and_ripple_closes_the_gap() {
    let mut b = Bench::new();
    let after = |b: &mut Bench, command: &str| {
        b.pick(&[0, 2]).at(20).run(command);
        let seen = (b.spans(0), b.spans(1), b.frame());
        b.undo();
        seen
    };
    assert_eq!(after(&mut b, "layer.trim_start"), (vec![(20, 50), (60, 100)], vec![(20, 100)], 20));
    assert_eq!(after(&mut b, "layer.trim_end"), (vec![(0, 20), (60, 100)], vec![(0, 20)], 20));
    assert_eq!(after(&mut b, "layer.ripple_start"), (vec![(0, 30), (40, 80)], vec![(0, 80)], 0));
    assert_eq!(after(&mut b, "layer.ripple_end"), (vec![(0, 20), (30, 70)], vec![(0, 20)], 20));
}

#[test]
fn deleting_leaves_a_gap_and_ripple_does_not() {
    let mut b = Bench::new();
    b.pick(&[0, 2]).run("layer.delete");
    assert_eq!((b.spans(0), b.spans(1)), (vec![(60, 100)], vec![]));
    b.undo().pick(&[0]).run("layer.ripple_delete");
    assert_eq!(b.spans(0), [(10, 50)]);
    b.undo().pick(&[]).point(0, 55).run("layer.ripple_delete");
    assert_eq!(b.spans(0), [(0, 50), (50, 90)], "the gap under the pointer");
}

#[test]
fn copies_go_where_there_is_room_and_are_picked() {
    let mut b = Bench::new();
    b.pick(&[0, 1]).run("layer.copy").at(100).run("layer.paste");
    assert_eq!(b.spans(0), [(0, 50), (60, 100), (100, 150), (160, 200)], "the first lands at the playhead");
    assert_eq!((b.app.session.picked.len(), b.picked()), (2, vec![]));
    b.undo().pick(&[0, 1]).run("layer.duplicate");
    assert_eq!((b.spans(1), b.spans(2)), (vec![(0, 100)], vec![(0, 50), (60, 100)]), "over what is in the way");
    b.undo().pick(&[0, 1]).run("layer.cut");
    assert_eq!(b.spans(0), []);
    b.at(0).run("layer.paste");
    assert_eq!(b.spans(0), [(0, 50), (60, 100)]);
}

#[test]
fn clips_step_together_as_far_as_there_is_room() {
    let mut b = Bench::new();
    b.pick(&[1, 2]);
    for (command, by) in [("nudge_right", 1), ("nudge_left", -1), ("nudge_right_10", 10), ("nudge_left_10", -10)] {
        b.run(&format!("layer.{command}"));
        assert_eq!((b.spans(0)[1], b.spans(1)[0]), ((60 + by, 100 + by), (by, 100 + by)), "{command}");
        b.undo();
    }
    b.pick(&[0]).run("layer.track_up");
    assert_eq!((b.spans(0).len(), b.spans(2)), (1, vec![(0, 50)]), "past the clip in the way");
    b.run("layer.track_down");
    assert_eq!(b.spans(0).len(), 2);
}

#[test]
fn the_clip_at_the_playhead_is_picked_on_the_track_under_the_pointer_else_the_topmost() {
    let mut b = Bench::new();
    b.at(70).run("layer.select_at_playhead");
    assert_eq!(b.picked(), [2]);
    b.point(0, 0).run("layer.select_at_playhead");
    assert_eq!(b.picked(), [1]);
}

#[test]
fn the_playhead_steps_and_jumps() {
    let mut b = Bench::new();
    b.goes(&[
        ("time.next_frame", 1),
        ("time.prev_frame", 0),
        ("time.forward_10", 10),
        ("time.back_10", 0),
        ("time.next_edge", 50),
        ("time.next_edge", 60),
        ("time.prev_edge", 50),
        ("time.end", 249),
        ("time.start", 0),
    ]);
    b.at(20).run("time.set_start").at(80).run("time.set_end");
    assert_eq!(b.app.comp().unwrap().range, Span { start: Frame(20), end: Frame(81) });
    b.goes(&[("time.start", 20), ("time.end", 80)]);
    b.run("time.play").run("time.auto_key");
    assert!(b.app.session.playing && b.app.session.auto_key);
    b.run("time.play").run("time.auto_key");
    assert!(!b.app.session.playing && !b.app.session.auto_key);
}

#[test]
fn it_plays_again_from_where_he_began() {
    let mut b = Bench::new();
    assert!(b.registry.why_not("time.replay", &b.app).is_some(), "it has not played");
    b.at(30).run("time.play").at(90).run("time.play");
    assert_eq!(b.app.session.frame, Frame(90), "the first press only stops");
    b.run("time.replay");
    assert!(b.app.session.playing && b.app.session.frame == Frame(30));
    // Round the end of the comp and stopped by something else: still where he began.
    b.at(5);
    b.app.session.playing = false;
    b.run("time.replay");
    assert!(b.app.session.playing && b.app.session.frame == Frame(30));
    // Another start is another place.
    b.run("time.play").at(60).run("time.play").run("time.play").at(70).run("time.replay");
    assert_eq!(b.app.session.frame, Frame(60));
    b.run("comp.new");
    assert!(b.registry.why_not("time.replay", &b.app).is_some(), "another comp");
}

#[test]
fn keys_are_set_and_taken_away_on_all_picked_layers() {
    let mut b = Bench::new();
    b.pick(&[0, 2]).at(10);
    for param in ["position", "scale", "rotation", "opacity"] {
        b.run(&format!("key.{param}"));
        assert_eq!([0, 1, 2].map(|n| b.keys(n, param)), [vec![10], vec![], vec![10]], "{param}");
        b.run(&format!("key.clear_{param}"));
        assert!([0, 2].iter().all(|n| b.keys(*n, param).is_empty()), "{param}");
    }
    let anchors = b.app.target_values("anchor");
    b.app.store.edit("setup", Place::default(), |e| anchors.iter().try_for_each(|a| e.add_key(a, Frame(5)))).unwrap();
    b.run("key.clear_anchor");
    assert!([0, 2].iter().all(|n| b.keys(*n, "anchor").is_empty()));
    b.run("key.position").run("key.scale").run("key.clear");
    assert!([0, 2].iter().all(|n| b.keys(*n, "position").is_empty() && b.keys(*n, "scale").is_empty()));
}

#[test]
fn picked_keys_are_deleted_and_the_others_stay() {
    let mut b = Bench::new();
    b.pick(&[0, 2]).at(10).run("key.position").at(20).run("key.position");
    let layers = b.app.targets();
    let project = b.app.store.project();
    let last = layers.iter().map(|l| project.layer(*l).unwrap().params.get("position").unwrap().keys[1].id);
    b.app.session.keys = last.collect();
    b.asked();
    b.run("key.scale_selected").run("timeline.move");
    assert_eq!(b.asked(), [ViewRequest::ScaleKeys, ViewRequest::MoveWithPointer]);
    b.run("key.delete_selected");
    assert_eq!([0, 2].map(|n| b.keys(n, "position")), [vec![10], vec![10]]);
}

#[test]
fn what_needs_the_pointer_or_a_list_is_asked_of_the_panel() {
    let mut b = Bench::new();
    b.app.set_mode(Mode::Composite);
    b.pick(&[0]).at(10).run("km.marker").asked();
    let marker = b.app.picked_markers()[0].id;
    for (command, wanted) in [
        ("timeline.frame_all", ViewRequest::FrameAll(Panel::Timeline)),
        ("timeline.frame_selected", ViewRequest::FrameSelected(Panel::Timeline)),
        ("timeline.search_values", ViewRequest::SearchValues),
        ("marker.colour", ViewRequest::MarkerColors),
        ("marker.goto", ViewRequest::GoToMarker),
        ("marker.rename", ViewRequest::Rename(Thing::Marker(marker))),
        ("track.colour", ViewRequest::TrackColors),
        ("track.rename", ViewRequest::Rename(Thing::Track(b.track(0)))),
    ] {
        b.run(command);
        assert_eq!(b.asked(), [wanted], "{command}");
    }
    b.pick(&[0]).run("km.duplicate_move");
    assert_eq!(b.asked(), [ViewRequest::CopyWithPointer]);
}

#[test]
fn each_tool_is_chosen_by_its_command_and_v_goes_back_over_the_timeline() {
    let mut b = Bench::new();
    b.app.panel = Some(Panel::Timeline);
    for tool in TimelineTool::ALL.into_iter().rev() {
        b.run(tool.command());
        assert_eq!(b.app.session.timeline.tool, tool);
    }
    b.run("tool.menu");
    assert_eq!(b.asked(), [ViewRequest::OpenTools(Panel::Timeline)]);
}

#[test]
fn keyed_values_open_and_what_is_open_is_kept_as_a_search() {
    let mut b = Bench::new();
    b.app.set_mode(Mode::Composite);
    b.pick(&[0]).run("key.position").run("km.show_keyed");
    let layer = b.app.store.project().layer(b.clips[0]).unwrap().clone();
    assert!(!b.app.rows_of(&layer).is_empty());
    b.run("timeline.save_search");
    assert_eq!(b.app.searches.len(), 1);
    assert!(b.grey("timeline.save_search"), "it is there already");
    b.run("km.show_keyed");
    assert!(b.app.rows_of(&layer).is_empty());
}

/// The open rows of a layer by code name.
fn rows(b: &Bench, layer: LayerId) -> Vec<String> {
    let rows = b.app.rows_of(b.app.store.project().layer(layer).unwrap());
    let name = |row: &ValueRow| match row {
        ValueRow::Value { at, .. } => at.param.as_str().to_owned(),
        ValueRow::Time => "time".to_owned(),
        ValueRow::Group { group, .. } => format!("{group:?}"),
    };
    rows.iter().map(name).collect()
}

#[test]
fn one_value_opens_alone_or_beside_the_others_on_every_picked_layer() {
    let mut b = Bench::new();
    b.app.set_mode(Mode::Composite);
    let all = b.clips;
    b.pick(&[0, 1, 2]).run("timeline.show_position");
    let has = |b: &Bench, wanted: &[&str]| all.iter().for_each(|l| assert_eq!(rows(b, *l), wanted));
    has(&b, &["position"]);
    b.run("timeline.show_scale");
    has(&b, &["scale"]);
    b.run("timeline.add_opacity").run("timeline.add_position");
    has(&b, &["opacity", "position", "scale"]);
    b.run("timeline.add_position");
    has(&b, &["opacity", "scale"]);
    b.run("timeline.show_opacity");
    has(&b, &["opacity"]);
    b.run("timeline.show_opacity");
    has(&b, &[]);

    // One has it and the others do not: it opens on all.
    b.pick(&[0]).run("timeline.show_rotation");
    b.pick(&[0, 1, 2]).run("timeline.show_rotation");
    has(&b, &["rotation"]);
    b.run("km.show_keyed");
    has(&b, &[]);
    b.pick(&[0]).run("timeline.add_scale");
    b.pick(&[0, 1, 2]).run("timeline.add_scale");
    has(&b, &["scale"]);

    b.pick(&[]);
    assert!(b.grey("timeline.show_position"), "nothing is picked");
}

#[test]
fn a_whole_open_group_gives_way_to_one_value() {
    let mut b = Bench::new();
    b.app.set_mode(Mode::Composite);
    b.app.open_group(b.clips[0], RowGroup::Transform, true);
    b.pick(&[0]).run("timeline.show_position");
    assert_eq!(rows(&b, b.clips[0]), ["position"]);
}

#[test]
fn a_closed_track_opens_for_one_value_and_in_edit_there_are_none() {
    let mut b = Bench::new();
    assert!(b.grey("timeline.show_position") && b.grey("timeline.add_position"));
    b.app.set_mode(Mode::Composite);
    let low = b.app.store.project().layer(b.clips[0]).unwrap().track;
    b.app.open_tracks(&[low], false);
    b.pick(&[0]).run("timeline.show_position");
    assert!(b.app.is_open(low));
    b.app.open_tracks(&[low], false);
    b.run("timeline.show_position");
    assert!(rows(&b, b.clips[0]).is_empty() && !b.app.is_open(low), "closing a row opens no track");
}

#[test]
fn a_layer_in_space_shows_its_depth_and_one_without_the_value_is_left_alone() {
    let mut b = Bench::new();
    b.app.set_mode(Mode::Composite);
    b.pick(&[0]).run("layer.three_d").run("timeline.show_position");
    assert_eq!(rows(&b, b.clips[0]), ["position", "position_z"]);
    b.run("timeline.show_rotation");
    assert_eq!(rows(&b, b.clips[0]), ["rotation", "rotation_x", "rotation_y"]);
    b.run("layer.new_camera");
    let camera = b.app.session.active.unwrap();
    assert!(b.grey("timeline.show_opacity"), "a camera has none");
    b.run("timeline.show_position");
    let before = rows(&b, camera);
    b.app.pick([camera, b.clips[0]]);
    b.run("timeline.show_opacity");
    assert_eq!(rows(&b, b.clips[0]), ["opacity"]);
    assert_eq!(rows(&b, camera), before);
}

#[test]
fn switches_of_a_track_go_on_all_picked_ones() {
    let mut b = Bench::new();
    b.pick(&[0, 2]).run("track.hidden");
    let count =
        |b: &Bench, on: fn(&app_project::Track) -> bool| b.app.comp().unwrap().tracks.iter().filter(|t| on(t)).count();
    assert_eq!(count(&b, |t| t.muted), 2);
    b.run("track.hidden");
    assert_eq!(count(&b, |t| t.muted), 0);
    let hidden = |b: &Bench| b.clips.map(|l| b.app.store.project().layer(l).unwrap().muted);
    b.run("km.mute");
    assert_eq!(hidden(&b), [true, false, true]);
    b.run("track.locked");
    assert!(count(&b, |t| t.locked) == 2 && b.app.targets().is_empty());
}

#[test]
fn markers_are_set_walked_picked_and_deleted() {
    let mut b = Bench::new();
    // Two clips at 10, the comp at 30.
    b.pick(&[0, 2]).at(10).run("km.marker").pick(&[]).at(30).run("km.marker");
    let count = |b: &Bench| {
        let comp = b.app.comp().unwrap();
        (comp.markers.len(), comp.layers().map(|l| l.markers.len()).sum::<usize>())
    };
    assert_eq!(count(&b), (1, 2));
    b.at(0).goes(&[("marker.next", 10), ("marker.next", 30), ("marker.prev", 10)]);
    b.run("marker.select_all");
    assert_eq!(b.app.picked_markers().len(), 3);
    b.run("marker.delete");
    assert_eq!(count(&b), (0, 0));
    b.undo().run("marker.delete_comp");
    assert_eq!(count(&b), (0, 2));
    b.undo().pick(&[0, 1, 2]).run("marker.delete_clips");
    assert_eq!(count(&b), (1, 0));
    b.at(30).pick(&[]).run("km.marker");
    let marker = b.app.picked_markers()[0].id;
    b.app.stretch_markers(&[marker], Frame(20)).unwrap();
    b.app.store.end_drag().unwrap();
    b.run("marker.range");
    let range = b.app.comp().unwrap().range;
    assert_eq!((range.start.0, range.end.0), (30, 50));
}

#[test]
fn layers_alone_and_groups_of_them() {
    let mut b = Bench::new();
    let alone = |b: &Bench| b.clips.map(|l| b.app.is_listed(l));
    b.pick(&[0, 1]).run("layer.solo");
    assert_eq!(alone(&b), [true, true, false]);
    assert!(b.app.solo_in_viewer().is_some());
    b.run("layer.solo_viewer");
    assert!(b.app.solo_in_viewer().is_none());
    b.run("km.solo_end");
    assert_eq!(alone(&b), [true; 3]);

    b.run("timeline.groups");
    assert!(b.app.session.timeline.show_groups);
    b.pick(&[0]).run("layer.group_new").pick(&[1, 2]).run("layer.group_add").pick(&[2]).run("layer.group_remove");
    b.run("layer.group_select");
    assert_eq!(b.picked(), [0, 1]);
    b.run("layer.group_solo");
    assert_eq!(alone(&b), [true, true, false]);
    b.asked();
    let group = b.app.session.timeline.group.unwrap();
    b.run("layer.group_rename");
    assert_eq!(b.asked(), [ViewRequest::Rename(Thing::Group(group))]);
    b.run("layer.group_delete");
    assert!(b.app.comp().unwrap().groups.is_empty());
    assert_eq!((alone(&b), b.app.comp().unwrap().layers().count()), ([true; 3], 3));
}

/// Files and comps are let go over clips and over the picture.
#[test]
fn media_land_after_each_other_on_the_first_track_with_room() {
    let mut b = Bench::new();
    let inner = b.app.store.edit("setup", Place::default(), |e| {
        Ok(e.add_comp(Name::Source, [100, 100], app_time::Fps::FPS_25, Frame(30)))
    });
    let (inner, open) = (Thing::Comp(inner.unwrap()), Thing::Comp(b.app.session.comp.unwrap()));
    let land = |b: &Bench, row, from| {
        let all = b.app.media_landings(&[inner, open, inner], row, Frame(from));
        all.iter().map(|l| (l.row, l.span.start.0, l.span.end.0)).collect::<Vec<_>>()
    };
    assert_eq!(land(&b, 0, 100), [(0, 100, 130), (0, 130, 160)], "never the comp in itself");
    assert_eq!(land(&b, 0, 40), [(2, 40, 70), (2, 70, 100)], "above what is in the way");
    let end = b.spans(0).iter().map(|s| s.1).max().unwrap();
    for from in [end - 3, end + 3] {
        let near = b.app.media_landings_snapped(&[inner], 0, Frame(from), 5.0);
        assert_eq!((near[0].row, near[0].span.start), (0, Frame(end)), "right after the clip, on its track");
    }
    b.app.session.frame = Frame(end + 32);
    let both = b.app.media_landings_snapped(&[inner], 0, Frame(end + 3), 5.0);
    assert_eq!(both[0].span.start, Frame(end), "where he points comes before an end that is nearer");
    let low = b.track(0);
    b.app.toggle_track(low, app_commands::Switch::Locked).unwrap();
    assert_eq!(land(&b, 0, 100)[0].0, 1, "never on a locked track");
    b.at(10);
    let on_top = b.app.media_on_top(&[inner]);
    assert_eq!((on_top[0].row, on_top[0].span.start), (2, Frame(10)));
    b.app.land_media(&on_top).unwrap();
    assert_eq!((b.spans(2), b.app.session.picked.len()), (vec![(10, 40)], 1));
    b.undo();
    assert_eq!(b.app.comp().unwrap().tracks.len(), 2, "the new track goes with it");
}

#[test]
fn with_keyframes_or_markers_picked_the_clips_are_left_alone() {
    let mut b = Bench::new();
    b.app.set_mode(Mode::Composite);
    b.at(10).pick(&[0]).run("key.position");
    let layer = b.clips[0];
    let key = b.app.store.project().layer(layer).unwrap().params.get("position").unwrap().keys[0].id;
    b.app.pick_key(layer, key, false);
    assert!(b.grey("layer.cut") && b.grey("layer.ripple_delete"));
    b.run("key.delete_selected");
    assert!(b.app.picked_keys().is_empty());
    b.undo();
    assert_eq!(b.app.picked_keys().iter().map(|k| k.key).collect::<Vec<_>>(), [key], "what came back is picked");
    assert!(b.grey("layer.cut"));
    b.pick(&[0]);
    assert!(!b.grey("layer.cut") && !b.grey("layer.ripple_delete"));
    b.run("km.marker");
    let marker = b.app.picked_markers()[0].id;
    assert!(b.grey("layer.cut"));
    b.run("marker.delete").undo();
    assert_eq!(b.app.picked_markers().iter().map(|m| m.id).collect::<Vec<_>>(), [marker]);
}

#[test]
fn empty_tracks_at_the_top_go_when_the_clip_that_was_there_does() {
    let mut b = Bench::new();
    let count = |b: &Bench| b.app.comp().unwrap().tracks.len();
    b.pick(&[2]);
    (0..3).for_each(|_| {
        b.run("layer.track_up");
    });
    assert_eq!(count(&b), 5);
    b.run("layer.track_down");
    assert_eq!(count(&b), 4, "the one it left");
    b.undo();
    assert_eq!(count(&b), 5, "in the same step");
    let named = b.app.comp().unwrap().tracks[2].id;
    b.app.color_tracks(&[named], Some("red")).unwrap();
    b.run("layer.delete");
    assert_eq!(count(&b), 3, "one he has given a colour stays, and what is under it");
    b.run("layer.select_all").run("layer.delete");
    assert_eq!(count(&b), 3);
    b.app.color_tracks(&[named], None).unwrap();
    assert_eq!(count(&b), 3, "only a clip that goes takes tracks with it");
}

#[test]
fn a_track_with_several_layers_opens_and_closes() {
    let mut b = Bench::new();
    let steps = b.app.store.steps();
    b.pick(&[2]);
    assert!(b.grey("track.open"), "the high one has one layer");
    let low = b.track(0);
    b.pick(&[0]).run("track.open");
    assert!(b.app.is_open(low));
    b.run("track.open");
    assert!(!b.app.is_open(low));
    assert_eq!(b.app.store.steps(), steps, "how he looks at it is not a step");
}

#[test]
fn a_cut_where_he_points_takes_one_of_those_that_lie_over_each_other() {
    let mut b = Bench::new();
    let (low, [back, _, front]) = (b.track(0), b.clips);
    b.app
        .store
        .edit("setup", Place::default(), |e| {
            e.to_track(front, low)?;
            e.layer(front)?.place = 1;
            Ok(())
        })
        .unwrap();
    b.app.pick([]);
    let comp = b.app.comp().unwrap();
    assert_eq!(comp.stack(low).last().map(|l| l.id), Some(front));
    b.point(0, 20).at(20).run("layer.split");
    assert_eq!(b.app.comp().unwrap().layer(back).unwrap().span.end, Frame(50), "it is not seen there");
    assert_eq!(b.app.comp().unwrap().layer(front).unwrap().span.end, Frame(20));
    b.undo();
    b.app.pick([]);
    b.app.open_tracks(&[low], true);
    b.app.session.pointed.layer = Some(back);
    b.point(0, 20).at(20).run("layer.split");
    assert_eq!(b.app.comp().unwrap().layer(back).unwrap().span.end, Frame(20));
    assert_eq!(b.app.comp().unwrap().layer(front).unwrap().span.end, Frame(100));
}
