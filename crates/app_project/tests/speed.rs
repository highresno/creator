//! Clips that go slower, faster, backwards or stand still, and what stands on them.

#![cfg(test)]

use app_project::{
    Address, ClipTime, Edit, EditError, Family, LayerId, LayerKind, MediaFacts, MediaKind, Name, Place, Span, Store,
    Thing, Value,
};
use app_time::{Fps, Frame};

struct Scene {
    store: Store,
    clip: LayerId,
}

const FILM: f64 = 8.0;

/// Eight seconds of film from frame 10 on, 200 frames, with an opacity of 50 on frame 110 and a marker of 10 frames there.
fn scene() -> Scene {
    let mut store = Store::default();
    let clip = store.edit("setup", Place::default(), |e| {
        let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(1000));
        let track = e.comp(comp)?.tracks[0].id;
        let size = [1920, 1080];
        let facts = MediaFacts { kind: MediaKind::Video, size, fps: Some(Fps::FPS_25), seconds: FILM, has_sound: true };
        let media = e.add_media("A", "A.mov", facts);
        let span = Span { start: Frame(10), end: Frame(210) };
        let clip = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
        for frame in [10, 110] {
            e.set_key(&Address::layer(clip, "opacity"), Frame(frame), &Value::Number(50.0))?;
        }
        let marker = e.add_marker(Thing::Layer(clip), Frame(110))?;
        e.marker(marker)?.length = Frame(10);
        Ok(clip)
    });
    Scene { store, clip: clip.unwrap() }
}

impl Scene {
    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    fn layer(&self) -> &app_project::Layer {
        self.store.project().layer(self.clip).unwrap()
    }

    fn time(&mut self, stop: Option<i64>, change: impl Fn(&ClipTime) -> ClipTime) {
        let now = change(&self.layer().time_now(Fps::FPS_25));
        let clip = self.clip;
        self.edit(|e| e.set_clip_time(clip, &now, stop.map(Frame)));
    }

    /// Where it begins and ends, and where its keys are.
    fn frames(&self) -> (i64, i64, Vec<i64>) {
        let layer = self.layer();
        let keys = layer.params.get("opacity").unwrap().keys.iter().map(|k| k.frame.0).collect();
        (layer.span.start.0, layer.span.end.0, keys)
    }

    /// What is seen on a frame, in frames of the film.
    fn seen(&self, frame: i64) -> f64 {
        (self.layer().source_time(frame as f64, Fps::FPS_25) * 25_000.0).round() / 1000.0
    }
}

#[test]
fn a_slower_clip_is_longer_and_what_stands_on_it_goes_along() {
    let mut s = scene();
    s.time(None, |t| t.with_speed(0, 0.5, FILM));
    assert_eq!(s.frames(), (10, 410, vec![10, 210]));
    let marker = &s.layer().markers[0];
    assert_eq!((marker.frame.0, marker.length.0), (210, 20));
    assert_eq!([s.seen(10), s.seen(210), s.seen(410)], [0.0, 100.0, 200.0]);
    let longest = s.store.project().longest(s.layer(), Fps::FPS_25).unwrap();
    assert_eq!((longest.start, longest.end), (Frame(10), Frame(410)));
    s.time(None, |t| t.with_speed(0, 1.0, FILM));
    assert_eq!(s.frames(), (10, 210, vec![10, 110]));
    assert!(s.layer().time.is_plain(), "as it was filmed is no other time");
}

#[test]
fn what_is_trimmed_away_comes_back_at_the_same_speed() {
    let mut s = scene();
    let clip = s.clip;
    s.edit(|e| e.trim_start(clip, Frame(60)));
    s.time(None, |t| t.with_speed(0, 2.0, FILM));
    assert_eq!((s.frames().0, s.frames().1), (60, 135));
    assert_eq!([s.seen(60), s.seen(135)], [50.0, 200.0]);
    let longest = s.store.project().longest(s.layer(), Fps::FPS_25).unwrap();
    assert_eq!((longest.start, longest.end), (Frame(35), Frame(135)));
    s.edit(|e| e.trim_start(clip, Frame(35)));
    assert_eq!([s.seen(35), s.seen(60)], [0.0, 50.0]);
    s.edit(|e| e.slip(clip, Frame(-10)));
    assert_eq!(s.seen(35), 20.0);
}

#[test]
fn a_clip_that_is_stopped_hides_the_rest_and_shows_it_again_when_there_is_room() {
    let mut s = scene();
    s.time(Some(300), |t| t.with_speed(0, 0.5, FILM));
    assert_eq!((s.frames().1, s.seen(300)), (300, 145.0));
    s.time(Some(300), |t| t.with_speed(0, 1.0, FILM));
    assert_eq!((s.frames().1, s.seen(210)), (210, 200.0));
}

#[test]
fn both_halves_of_a_cut_show_what_the_whole_did() {
    let mut s = scene();
    s.time(None, |t| t.with_point(3.0).0.with_speed(0, -0.5, FILM).with_point(12.0).0.frozen(8.0, 1.0));
    let before: Vec<_> = (10..s.frames().1).map(|f| s.seen(f)).collect();
    let (clip, end) = (s.clip, s.frames().1);
    let after = s.edit(|e| e.split_layer(clip, Frame(101)));
    let points = |s: &Scene, l| s.store.project().layer(l).unwrap().time.points().len();
    assert_eq!([points(&s, clip), points(&s, after)], [2, 6], "each has its own");
    let mut now: Vec<_> = (10..101).map(|f| s.seen(f)).collect();
    s.clip = after;
    now.extend((101..end).map(|f| s.seen(f)));
    let far = before.iter().zip(&now).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(now.len() == before.len() && far < 0.01, "{far}");
}

#[test]
fn the_shape_of_a_mask_that_follows_the_clip_follows_the_film_and_another_stays() {
    let mut s = scene();
    let clip = s.clip;
    let (mask, feather) = s.edit(|e| {
        let comp = e.project().comp_of(Thing::Layer(clip)).unwrap().id;
        let mask = e.add_mask(comp, Name::own("Mask"), Some(clip))?;
        let shape = e.add_item(Thing::Mask(mask), Family::Shape, "outline")?;
        let effect = e.add_item(Thing::Layer(clip), Family::Effect, "mask")?;
        e.item(effect)?.params.insert("mask", app_project::Prop::fixed(Value::Ref(Some(Thing::Mask(mask)))));
        let at = Address::new(Thing::Item(shape), "position");
        e.add_key(&at, Frame(110))?;
        Ok((mask, at))
    });
    let key = |s: &Scene| s.store.project().prop(&feather).unwrap().keys[0].frame.0;
    s.time(None, |t| t.with_speed(0, 0.5, FILM));
    assert_eq!(key(&s), 210);
    s.edit(|e| {
        e.mask(mask)?.follows = None;
        Ok(())
    });
    s.time(None, |t| t.with_speed(0, 1.0, FILM));
    assert_eq!(key(&s), 210);
}

#[test]
fn a_clip_that_was_let_out_past_its_last_point_can_be_cut_there() {
    let mut s = scene();
    s.time(None, |t| t.with_speed(0, 4.0, FILM));
    let clip = s.clip;
    // Two seconds of time, let out to eight, which stand on the last picture from there on.
    s.edit(|e| e.trim_end(clip, Frame(210)));
    let whole: Vec<_> = (10..210).map(|f| s.seen(f)).collect();
    let after = s.edit(|e| e.split_layer(clip, Frame(110)));
    let first: Vec<_> = (10..110).map(|f| s.seen(f)).collect();
    s.clip = after;
    let second: Vec<_> = (110..210).map(|f| s.seen(f)).collect();
    assert_eq!([first, second].concat(), whole);
    let now = s.layer().time_now(Fps::FPS_25);
    let layer = s.layer();
    assert_eq!(now.ends().map(|at| layer.frame_of(at, Fps::FPS_25).round()), [110.0, 210.0]);
    s.time(None, |t| t.with_speed(0, 2.0, 1e6));
    assert_eq!(s.seen(110), whole[100], "it begins with the same picture");
}

#[test]
fn a_length_that_is_no_whole_frame_hides_nothing() {
    let mut s = scene();
    s.time(Some(900), |t| t.with_speed(0, 0.3, FILM));
    assert_eq!(s.frames().1, 677);
    s.time(Some(900), |t| t.and_then(app_project::FilmPlace::By(-2.0), FILM));
    assert_eq!(s.frames().1, 727);
}

#[test]
fn what_he_trimmed_stays_trimmed_until_he_makes_the_clip_longer() {
    let mut s = scene();
    let clip = s.clip;
    s.time(None, |t| t.with_speed(0, 0.5, FILM));
    s.edit(|e| e.trim_end(clip, Frame(210)));
    s.time(None, |t| t.with_speed(0, 0.25, FILM));
    assert_eq!(s.frames().1, 410, "the same moment of the film");
    s.time(None, |t| t.and_then(app_project::FilmPlace::By(-1.0), FILM));
    assert_eq!(s.frames().1, 835);
}

#[test]
fn normal_time_puts_everything_back_on_its_moment() {
    let mut s = scene();
    let clip = s.clip;
    s.edit(|e| {
        // As from the film backwards after its end: at seconds 7, 6 and 5 on the way back.
        let now = ClipTime::through(&[[0.0, 0.0, 0.0], [8.0, 8.0, 0.0], [12.0, 4.0, 0.0]]).unwrap();
        e.set_clip_time(clip, &now, None)?;
        [235, 260, 285]
            .into_iter()
            .try_for_each(|f| e.set_key(&Address::layer(clip, "opacity"), Frame(f), &Value::Number(1.0)))
    });
    s.time(None, |t| t.as_filmed([0.0, FILM], [0.0, FILM]));
    assert_eq!(s.frames(), (10, 210, vec![10, 110, 135, 160, 185]));
    assert!(s.layer().time.is_plain());
}

#[test]
fn backwards_shows_the_pictures_that_were_there_and_turns_what_stands_on_it() {
    let mut s = scene();
    let clip = s.clip;
    s.edit(|e| {
        e.trim_end(clip, Frame(110))?;
        let opacity = e.prop(&Address::layer(clip, "opacity"))?;
        opacity.keys[0].hold = true;
        Ok(())
    });
    let picture = |s: &Scene, frame: i64| Fps::FPS_25.frame_at(s.layer().picture_time(frame as f64, Fps::FPS_25)).0;
    assert_eq!([picture(&s, 10), picture(&s, 109)], [0, 99]);
    s.time(None, |t| t.with_speed(0, -1.0, FILM));
    assert_eq!([picture(&s, 10), picture(&s, 109)], [99, 0]);
    let keys = &s.layer().params.get("opacity").unwrap().keys;
    assert_eq!(keys.iter().map(|k| (k.frame.0, k.hold)).collect::<Vec<_>>(), [(10, true), (110, false)]);
    let marker = &s.layer().markers[0];
    assert_eq!((marker.frame.0, marker.length.0), (110, 10), "it lies right after the end");
}

#[test]
fn a_clip_with_another_time_can_show_a_still_instead() {
    let mut s = scene();
    s.time(None, |t| t.with_speed(0, 0.5, FILM));
    let clip = s.clip;
    s.edit(|e| {
        let facts = MediaFacts { kind: MediaKind::Image, size: [10, 10], fps: None, seconds: 0.0, has_sound: false };
        let media = e.add_media("B", "B.png", facts);
        e.change_source(clip, LayerKind::Image { media })
    });
    assert!(s.layer().time.is_plain());
}
