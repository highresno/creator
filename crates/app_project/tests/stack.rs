//! Layers over each other on one track: who lies in front, what is cut away, and a track that becomes two.

#![cfg(test)]

use app_project::{
    Address, Between, Comp, CompId, CopyTo, Edit, EditError, Laid, Lands, Layer, LayerId, LayerKind, Name, Place, Span,
    Store, TrackId, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

struct Scene {
    store: Store,
    comp: CompId,
    all: Vec<LayerId>,
}

/// Solids called a, b, c ... each on the track with this number, from and to these frames.
fn scene(clips: &[(usize, i64, i64)]) -> Scene {
    let mut store = Store::default();
    let made = store.edit("setup", Place::default(), |e| {
        let comp = e.add_comp(Name::own("Main"), [100, 100], Fps::FPS_25, Frame(200));
        let mut all = Vec::new();
        for ((row, start, end), name) in clips.iter().zip('a'..) {
            while e.project().comp(comp).unwrap().tracks.len() <= *row {
                e.add_track(comp, None)?;
            }
            let track = e.project().comp(comp).unwrap().tracks[*row].id;
            all.push(e.add_layer(comp, track, span(*start, *end), LayerKind::Solid, Name::own(&name.to_string()))?);
        }
        Ok((comp, all))
    });
    let (comp, all) = made.unwrap();
    Scene { store, comp, all }
}

fn span(start: i64, end: i64) -> Span {
    Span { start: Frame(start), end: Frame(end) }
}

fn called(layer: &Layer) -> &str {
    let Name::Own(name) = &layer.name else { return "n" };
    name
}

fn over(_: TrackId) -> Lands {
    Lands::Over
}

fn cuts(_: TrackId) -> Lands {
    Lands::Cuts
}

impl Scene {
    fn comp(&self) -> Arc<Comp> {
        Arc::clone(self.store.project().comp(self.comp).unwrap())
    }

    fn try_edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        self.store.edit("test", Place::default(), change)
    }

    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.try_edit(change).unwrap()
    }

    /// Each track from the lowest, its clips from the back: `a0-50 b20-30 | c0-10`.
    fn read(&self) -> String {
        let comp = self.comp();
        let on = |t: TrackId| {
            let stack = comp.stack(t);
            let one = stack.iter().map(|l| format!("{}{}-{}", called(l), l.span.start.0, l.span.end.0));
            one.collect::<Vec<_>>().join(" ")
        };
        comp.tracks.iter().map(|t| on(t.id)).collect::<Vec<_>>().join(" | ")
    }

    /// What lies over what on a frame, from the back.
    fn seen(&self, frame: i64) -> String {
        let comp = self.comp();
        let on = comp.draw_order().into_iter().filter(|l| l.span.contains(Frame(frame)));
        on.map(|l| called(l)).collect()
    }

    fn picture(&self) -> Vec<String> {
        (0..200).map(|f| self.seen(f)).collect()
    }

    /// Moves the clips with these numbers together.
    fn go(&mut self, which: &[usize], by: i64, up: isize, lands: &dyn Fn(TrackId) -> Lands) {
        let before = self.comp();
        let layers: Vec<_> = which.iter().map(|i| self.all[*i]).collect();
        self.edit(|e| {
            let moved: Vec<_> = before.draw_order().into_iter().filter(|l| layers.contains(&l.id)).collect();
            for layer in &moved {
                let row = before.tracks.iter().position(|t| t.id == layer.track).unwrap();
                e.move_layer(layer.id, Frame(by))?;
                e.layer(layer.id)?.track = before.tracks[row.checked_add_signed(up).unwrap()].id;
            }
            let laid: Vec<Laid> = moved.iter().map(|l| (l.id, None)).collect();
            e.lay(&before, &laid, lands, Frame(0))
        });
    }

    fn put(&mut self, which: &[usize], to: Between) {
        let (comp, layers): (_, Vec<_>) = (self.comp, which.iter().map(|i| self.all[*i]).collect());
        self.edit(|e| e.put_between(comp, &layers, to));
    }

    fn places(&self) -> Vec<u32> {
        self.all.iter().filter_map(|l| self.store.project().layer(*l)).map(|l| l.place).collect()
    }

    fn track(&self, row: usize) -> TrackId {
        self.comp().tracks[row].id
    }
}

#[test]
fn clips_without_anything_over_them_store_no_place() {
    let mut s = scene(&[(0, 0, 50), (0, 60, 100), (0, 100, 150)]);
    assert_eq!(s.places(), [0, 0, 0]);
    let before = s.comp();
    s.go(&[0], 25, 0, &over);
    s.go(&[0], -25, 0, &over);
    assert_eq!(*s.comp(), *before, "there and back is as it was");
}

#[test]
fn a_layer_dragged_past_the_start_of_another_stays_in_front() {
    let mut s = scene(&[(0, 10, 60), (0, 80, 120)]);
    s.go(&[1], -30, 0, &over);
    assert_eq!((s.read(), s.seen(55)), ("a10-60 b50-90".into(), "ab".into()));
    s.go(&[1], -45, 0, &over);
    assert_eq!((s.read(), s.seen(20)), ("a10-60 b5-45".into(), "ab".into()));
    s.go(&[0], 100, 0, &over);
    s.go(&[0], -100, 0, &over);
    assert_eq!(s.seen(20), "ab");
}

#[test]
fn a_clip_on_a_closed_track_cuts_what_is_under_it() {
    let with_keys = |s: &mut Scene| {
        let at = Address::layer(s.all[0], "opacity");
        s.edit(|e| {
            e.set_key(&at, Frame(10), &Value::Number(0.0))?;
            e.set_key(&at, Frame(90), &Value::Number(100.0))
        });
    };
    let mut s = scene(&[(0, 0, 100), (0, 150, 170)]);
    with_keys(&mut s);
    let before = s.store.project().clone();
    s.go(&[1], -110, 0, &cuts);
    assert_eq!(s.read(), "a0-40 b40-60 a60-100", "in the middle: two halves");
    assert_eq!(s.places(), [0, 0]);
    let keys =
        |l: &app_project::Layer| l.params.get("opacity").unwrap().keys.iter().map(|k| k.frame.0).collect::<Vec<_>>();
    let comp = s.comp();
    let halves: Vec<_> = comp.layers().filter(|l| l.id != s.all[1]).map(|l| (keys(l), l.source_start)).collect();
    assert_eq!(halves, [(vec![10, 90], 0.0), (vec![10, 90], 60.0 / 25.0)], "both halves go on as before");
    s.store.undo();
    assert!(s.store.project().same_content(&before), "one undo brings it all back");
    s.go(&[1], -160, 0, &cuts);
    assert_eq!(s.read(), "b-10-10 a10-100");
    s.store.undo();
    s.go(&[1], -65, 0, &cuts);
    assert_eq!(s.read(), "a0-85 b85-105");
    s.store.undo();
    s.go(&[0], 100, 0, &cuts);
    assert_eq!(s.read(), "a100-200", "b is gone");
    s.store.undo();
    assert!(s.store.project().same_content(&before));
}

#[test]
fn clips_that_move_together_never_cut_each_other() {
    let mut s = scene(&[(0, 0, 50), (0, 100, 130), (1, 10, 40), (1, 60, 70)]);
    s.go(&[0], 90, 0, &over);
    assert_eq!(s.read(), "a90-140 b100-130 | c10-40 d60-70");
    s.go(&[0, 1], -80, 1, &cuts);
    assert_eq!((s.read(), s.seen(30)), (" | a10-60 b20-50 d60-70".into(), "ab".into()));
}

#[test]
fn nothing_goes_onto_or_off_a_locked_track() {
    let mut s = scene(&[(0, 0, 50), (1, 0, 50)]);
    let (high, comp) = (s.track(1), s.comp());
    s.edit(|e| {
        e.track(high)?.locked = true;
        Ok(())
    });
    let low = s.all[0];
    let went = s.try_edit(|e| {
        e.layer(low)?.track = high;
        e.lay(&comp, &[(low, None)], &cuts, Frame(0))
    });
    assert_eq!(went, Err(EditError::Locked));
}

#[test]
fn halves_lie_where_the_whole_one_did() {
    let mut s = scene(&[(0, 0, 100), (0, 50, 80)]);
    let before = s.picture();
    let clip = s.all[0];
    let after = s.edit(|e| e.split_layer(clip, Frame(60)));
    assert_eq!((s.read(), s.picture()), ("a0-60 a60-100 b50-80".into(), before));
    s.all.push(after);
    s.go(&[2], -5, 0, &over);
    assert_eq!(s.seen(58), "aab", "it stays under b");
}

#[test]
fn what_is_cut_under_others_keeps_its_order() {
    // c lies over a and b, which lie over each other.
    let mut s = scene(&[(0, 0, 100), (0, 20, 90), (0, 150, 160)]);
    s.go(&[2], -110, 0, &cuts);
    assert_eq!(s.read(), "a0-40 a50-100 b20-40 c40-50 b50-90");
    let seen = [10, 30, 45, 60, 95].map(|f| s.seen(f));
    assert_eq!(seen, ["a", "ab", "c", "ab", "a"]);
}

#[test]
fn a_row_changes_only_who_is_in_front() {
    let mut s = scene(&[(0, 0, 50), (0, 20, 70), (0, 40, 90)]);
    let track = s.track(0);
    s.put(&[0], Between::Layers(track, 3));
    assert_eq!((s.read(), s.seen(45)), ("b20-70 c40-90 a0-50".into(), "bca".into()));
    s.put(&[1, 2], Between::Layers(track, 3));
    assert_eq!(s.read(), "a0-50 b20-70 c40-90");
    assert_eq!(s.places(), [0, 0, 0], "back in time: nothing to store");
}

#[test]
fn a_layer_put_between_two_rows_makes_the_track_two() {
    let mut s = scene(&[(0, 0, 100), (0, 20, 60), (0, 30, 90), (1, 10, 80)]);
    s.put(&[3], Between::Layers(s.track(0), 1));
    assert_eq!(s.read(), "a0-100 | d10-80 | b20-60 c30-90");
    assert_eq!(s.seen(40), "adbc");
    s.store.undo();
    s.put(&[3], Between::Layers(s.track(0), 3));
    assert_eq!(s.read(), "a0-100 b20-60 c30-90 | d10-80", "above them all it only lies over");
    s.put(&[3], Between::Layers(s.track(0), 0));
    assert_eq!(s.read(), "d10-80 | a0-100 b20-60 c30-90");
}

#[test]
fn a_split_track_keeps_its_switches_and_its_colour() {
    let mut s = scene(&[(0, 0, 100), (0, 20, 60), (1, 10, 80), (1, 100, 120)]);
    let low = s.track(0);
    s.edit(|e| {
        let track = e.track(low)?;
        (track.muted, track.color) = (true, Some("red".into()));
        Ok(())
    });
    s.put(&[2], Between::Layers(low, 1));
    assert_eq!(s.read(), "a0-100 | c10-80 | b20-60 | d100-120");
    let looks: Vec<_> = s.comp().tracks.iter().map(|t| (t.muted, t.color.is_some())).collect();
    assert_eq!(looks, [(true, true), (false, false), (true, true), (false, false)]);
}

#[test]
fn a_layer_joins_a_track_with_room_and_gets_one_of_its_own_between_tracks() {
    let mut s = scene(&[(0, 0, 50), (0, 20, 40), (1, 60, 80)]);
    s.put(&[2], Between::Layers(s.track(0), 1));
    assert_eq!(s.read(), "a0-50 c60-80 b20-40", "the track it left is gone");
    s.put(&[1], Between::Tracks(0));
    assert_eq!(s.read(), "b20-40 | a0-50 c60-80");
    s.put(&[1], Between::Tracks(2));
    assert_eq!((s.read(), s.comp().tracks.len()), ("a0-50 c60-80 | b20-40".into(), 2));
}

#[test]
fn copies_and_nested_layers_look_as_before() {
    let mut s = scene(&[(0, 0, 100), (0, 20, 60), (0, 30, 90)]);
    s.put(&[0], Between::Layers(s.track(0), 2));
    assert_eq!(s.read(), "b20-60 a0-100 c30-90");
    let (comp, all) = (s.comp, s.all.clone());
    s.edit(|e| {
        let track = e.add_track(comp, None)?;
        // Asked for in another order than they lie in.
        let copies = [0, 1, 2].map(|i| CopyTo { layer: all[i], track, by: Frame(100) });
        e.copy_layers(comp, &copies)
    });
    assert_eq!(s.read(), "b20-60 a0-100 c30-90 | b120-160 a100-200 c130-190");
    s.store.undo();
    s.edit(|e| e.nest_layers(&[all[0]], Name::own("n"), Frame(0)));
    let rows: Vec<_> = s.comp().tracks.iter().map(|t| s.comp().stack(t.id).len()).collect();
    assert_eq!((rows, s.seen(40).chars().last()), (vec![1, 1, 1], Some('c')), "it goes in between");
    s.store.undo();
    s.edit(|e| e.nest_layers(&all, Name::own("n"), Frame(0)));
    let inside = s.store.project().layer(all[0]).unwrap();
    assert_eq!(inside.place, 1);
}

#[test]
fn another_rate_keeps_clips_over_each_other() {
    let mut s = scene(&[(0, 0, 100), (0, 20, 60), (0, 21, 40), (0, 100, 101), (0, 101, 102)]);
    s.put(&[2], Between::Layers(s.track(0), 1));
    let comp = s.comp;
    s.edit(|e| e.retime_comp(comp, Fps::new(10, 1).unwrap()));
    assert_eq!(s.read(), "a0-40 c8-16 b8-24 d40-41 e41-42");
}

/// The same each time.
struct Dice(u64);

impl Dice {
    fn up_to(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        usize::try_from((self.0 >> 33) % n as u64).unwrap()
    }
}

#[test]
fn whatever_he_does_the_picture_only_changes_where_it_should() {
    for seed in 0..12 {
        let mut dice = Dice(seed);
        let mut s = scene(&[(0, 0, 60), (0, 70, 120), (0, 120, 160), (1, 10, 40), (1, 50, 90), (2, 30, 100)]);
        let first = s.store.project().clone();
        let mut steps = 0;
        for _ in 0..60 {
            let before = (s.picture(), s.comp());
            let all: Vec<_> = before.1.layers().map(|l| l.id).collect();
            if all.is_empty() {
                break;
            }
            let picked: Vec<_> = (0..=dice.up_to(2)).map(|_| all[dice.up_to(all.len())]).collect();
            s.all = all;
            let made = s.store.made();
            match dice.up_to(5) {
                0 => {
                    let frame = Frame(dice.up_to(160) as i64);
                    let inside = before.1.layer(picked[0]).unwrap().span.has_inside(frame);
                    if inside {
                        s.edit(|e| e.split_layer(picked[0], frame));
                    }
                    assert_eq!(s.picture(), before.0, "a cut changes nothing to see");
                }
                1 => {
                    let tracks = before.1.tracks.len();
                    let track = s.track(dice.up_to(tracks));
                    let to = Between::Layers(track, dice.up_to(4));
                    let comp = s.comp;
                    s.edit(|e| e.put_between(comp, &picked, to));
                    for (now, was) in s.picture().iter().zip(&before.0) {
                        let names = |s: &str| {
                            let mut all: Vec<_> = s.chars().collect();
                            all.sort_unstable();
                            all
                        };
                        assert_eq!(names(now), names(was), "only the order may change");
                    }
                }
                n => {
                    let up = isize::try_from(dice.up_to(3)).unwrap() - 1;
                    let row = |l: &LayerId| {
                        let track = before.1.layer(*l).unwrap().track;
                        before.1.tracks.iter().position(|t| t.id == track).unwrap()
                    };
                    let fits =
                        picked.iter().all(|l| row(l).checked_add_signed(up).is_some_and(|r| r < before.1.tracks.len()));
                    let which: Vec<_> = picked.iter().map(|l| s.all.iter().position(|a| a == l).unwrap()).collect();
                    let by = dice.up_to(80) as i64 - 40;
                    let lands = if n == 2 { Lands::Cuts } else { Lands::Over };
                    if fits {
                        s.go(&which, by, up, &|_| lands);
                    }
                }
            }
            steps += s.store.made() - made;
            let comp = s.comp();
            assert!(comp.layers().all(|l| l.span.start < l.span.end), "{}", s.read());
        }
        for _ in 0..steps {
            s.store.undo();
        }
        assert!(s.store.project().same_content(&first), "all the way back");
    }
}
