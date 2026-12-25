use crate::scene::{Scene, assert_near, choice};
use app_geom::draw::Ink;
use app_project::Value::{self, Bool, Number, Pair};
use app_text::{TextPicture, Unit, changes, does_change, remove_change, unit_boxes};

fn on(rest: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
    let straight = [("ease", choice("linear")), ("delay", Number(0.0)), ("duration", Number(10.0))];
    straight.into_iter().chain(rest.iter().cloned()).collect()
}

fn opacities(picture: &TextPicture) -> Vec<f64> {
    picture.drawn.iter().map(|d| (d.opacity * 100.0).round() / 100.0).collect()
}

const FADE: [(&str, Value); 2] = [("opacity_on", Bool(true)), ("opacity", Number(0.0))];

#[test]
fn letters_words_lines_and_all_are_the_pieces_that_move() {
    let layout = Scene::new("To be\nor not").layout();
    let sizes = |unit| unit_boxes(&layout, unit).iter().map(|u| u.letters.len()).collect::<Vec<_>>();
    assert_eq!(sizes(Unit::Letter), [1; 9]);
    assert_eq!(sizes(Unit::Word), [2, 2, 2, 3]);
    assert_eq!(sizes(Unit::Line), [5, 6]);
    assert_eq!(sizes(Unit::All), [11]);
    let all = unit_boxes(&layout, Unit::All).remove(0).bounds;
    assert_near(all.y0, layout.lines[0].y - layout.lines[0].cap_height, 1e-9);
    assert_near(all.y1, layout.lines[1].y, 1e-9);
}

#[test]
fn a_stagger_brings_the_letters_in_one_after_the_other() {
    let mut scene = Scene::new("ABC");
    let values = on(&[FADE[0].clone(), FADE[1].clone()]);
    let item = scene.animator(&values);
    // All start on the layer's first frame.
    assert_eq!(opacities(&scene.picture(15)), [0.5; 3]);
    scene.set_item(item, "delay", Number(5.0));
    assert_eq!(opacities(&scene.picture(15)), [0.5], "what is not seen is not drawn");
    assert_eq!(opacities(&scene.picture(20)), [1.0, 0.5]);
    assert_eq!(opacities(&scene.picture(30)), [1.0; 3]);
    scene.set_item(item, "order", choice("backward"));
    assert_eq!(opacities(&scene.picture(20)), [0.5, 1.0]);
}

#[test]
fn letters_can_come_from_the_middle_or_from_both_ends() {
    let mut scene = Scene::new("ABCDE");
    let item = scene.animator(&on(&[FADE[0].clone(), FADE[1].clone(), ("delay", Number(20.0))]));
    let there = |scene: &Scene, frame| opacities(&scene.picture(frame)).len();
    scene.set_item(item, "order", choice("center"));
    assert_eq!([22, 42, 62].map(|at| there(&scene, at)), [1, 3, 5]);
    scene.set_item(item, "order", choice("edges"));
    assert_eq!([22, 42, 62].map(|at| there(&scene, at)), [2, 4, 5]);
}

#[test]
fn on_the_way_out_the_last_letter_is_gone_on_the_last_frame() {
    let mut scene = Scene::new("AB");
    let mut values = on(&FADE);
    values.extend([("direction", choice("out")), ("delay", Number(5.0))]);
    scene.animator(&values);
    assert_eq!(opacities(&scene.picture(44)), [1.0, 1.0]);
    assert_eq!(opacities(&scene.picture(49)), [0.5, 1.0]);
    assert_eq!(opacities(&scene.picture(59)), []);
}

#[test]
fn a_range_covers_a_share_of_the_letters_at_any_time() {
    let mut scene = Scene::new("ABCD");
    let mut values = FADE.to_vec();
    values.extend([("timing", choice("range")), ("end", Number(50.0)), ("opacity", Number(20.0))]);
    scene.animator(&values);
    for frame in [10, 40] {
        let seen = opacities(&scene.picture(frame));
        assert!(seen[0] < 0.25 && seen[3] == 1.0, "{seen:?}");
    }
}

#[test]
fn waves_and_wiggles_move_all_the_time_and_always_the_same_way() {
    for timing in ["wave", "wiggle"] {
        let mut scene = Scene::new("ABC");
        scene.animator(&[("position_on", Bool(true)), ("position", Pair([0.0, 50.0])), ("timing", choice(timing))]);
        let heights = |frame| scene.picture(frame).drawn.iter().map(|d| d.place.translation().y).collect::<Vec<_>>();
        assert_eq!(heights(20), heights(20));
        assert_ne!(heights(20), heights(23));
        assert_ne!(heights(20)[0], heights(20)[1]);
    }
}

/// The number comes from the prototype. It is the promise that a project looks the same in every version.
#[test]
fn a_wiggle_is_the_same_on_every_computer() {
    let mut scene = Scene::new("A");
    let still = scene.picture(20).drawn[0].place.translation().y;
    scene.animator(&[("position_on", Bool(true)), ("position", Pair([0.0, 100.0])), ("timing", choice("wiggle"))]);
    assert_near(scene.picture(20).drawn[0].place.translation().y - still, -35.845_187_504, 1e-6);
}

#[test]
fn letters_turn_and_grow_around_their_own_anchor() {
    let mut scene = Scene::new("H");
    let still = scene.picture(10);
    let item = scene.animator(&on(&[("scale_on", Bool(true)), ("scale", Pair([200.0, 200.0]))]));
    let ink = |p: &TextPicture| p.ink_bounds().unwrap();
    let (small, big) = (ink(&still), ink(&scene.picture(10)));
    assert_near(big.width(), small.width() * 2.0, 0.1);
    assert_near(big.center().y, small.center().y, 1.0);
    scene.set_item(item, "anchor", Pair([50.0, 100.0]));
    assert_near(ink(&scene.picture(10)).y1, still.layout.lines[0].y, 0.5);
}

#[test]
fn tracking_pushes_the_neighbours_and_the_middle_stays() {
    let mut scene = Scene::new("ABC");
    scene.set("align", choice("center"));
    let still = scene.picture(10);
    scene.animator(&on(&[("tracking_on", Bool(true)), ("tracking", Number(200.0))]));
    let moved = scene.picture(10);
    let x = |p: &TextPicture, i: usize| p.layout.letters[i].x;
    assert_near(x(&moved, 0), x(&still, 0) - 30.0, 0.01);
    assert_near(x(&moved, 2), x(&still, 2) + 10.0, 0.01);
}

#[test]
fn line_height_pushes_the_lines_below_and_letters_still_turn_around_themselves() {
    let mut scene = Scene::new("A\nB\nC");
    let still = scene.picture(10);
    scene.animator(&on(&[("line_height_on", Bool(true)), ("line_height", Number(50.0)), ("unit", choice("all"))]));
    let moved = scene.picture(10);
    let by = |i: usize| moved.layout.lines[i].y - still.layout.lines[i].y;
    assert_eq!([0, 1, 2].map(|i| by(i).round()), [0.0, 50.0, 100.0]);
    scene.animator(&on(&[("scale_on", Bool(true)), ("scale", Pair([50.0, 50.0]))]));
    let center = |p: &TextPicture| {
        p.drawn[2].place.transform_rect_bbox(kurbo::Shape::bounding_box(&*p.drawn[2].outline)).center()
    };
    assert_near(center(&scene.picture(10)).y, center(&moved).y, 1.0);
}

#[test]
fn a_font_axis_widens_letters_or_keeps_their_places() {
    let mut scene = Scene::new("mm");
    let still = scene.picture(10);
    let item = scene.animator(&on(&[]));
    scene.add_change(Some(item), "axis_wght");
    let bold = scene.picture(10);
    assert!(bold.layout.letters[1].x > still.layout.letters[1].x + 1.0);
    scene.set_item(item, "keep_spacing", Bool(true));
    let kept = scene.picture(10);
    assert_near(kept.layout.letters[1].x, still.layout.letters[1].x, 1e-9);
    assert_ne!(kept.drawn[0].outline, still.drawn[0].outline);
}

#[test]
fn colours_blur_stroke_and_the_clip_box_follow_the_timing() {
    let mut scene = Scene::new("A");
    scene.animator(&on(&[
        ("fill_color_on", Bool(true)),
        ("fill_color", Value::Color([0.0, 0.0, 0.0, 1.0])),
        ("blur_on", Bool(true)),
        ("blur", Number(8.0)),
        ("stroke_width_on", Bool(true)),
        ("stroke_width", Number(6.0)),
        ("clip_to_box_on", Bool(true)),
    ]));
    let half = scene.picture(15);
    let [stroke, fill] = &half.drawn[..] else { panic!("{:?}", half.drawn) };
    assert!(matches!(stroke.mark, app_geom::draw::Mark::Stroke(_)));
    assert_eq!((&fill.ink, fill.blur), (&Ink::Color([0.5, 0.5, 0.5, 1.0]), 4.0));
    let line = &half.layout.lines[0];
    let clip = fill.clip.unwrap();
    assert_near(clip.y0, line.y - line.ascent, 1e-9);
    assert_near(clip.y1, line.y + line.descent, 1e-9);
    assert_eq!(scene.picture(40).drawn.len(), 1, "the stroke is gone when it is over");
}

#[test]
fn an_animator_that_is_off_does_nothing() {
    let mut scene = Scene::new("AB");
    let item = scene.animator(&on(&FADE));
    assert!(scene.picture(10).drawn.is_empty());
    scene.set_item(item, "amount", Number(50.0));
    assert_eq!(opacities(&scene.picture(10)), [0.5, 0.5]);
    scene.turn_off(item);
    assert_eq!(opacities(&scene.picture(10)), [1.0, 1.0]);
}

#[test]
fn every_change_shows_at_once_and_can_be_taken_away() {
    let mut scene = Scene::new("AB\nC");
    let still = scene.picture(10).drawn;
    let all: Vec<&str> = changes().chain(["axis_wght"]).collect();
    assert_eq!(all.len(), 13);
    for what in all {
        let item = scene.add_change(None, what);
        // A clip box does not show by itself, and a colour of a stroke that is not there does not either.
        if !["clip_to_box", "stroke_color"].contains(&what) {
            assert_ne!(scene.picture(10).drawn, still, "{what}");
        }
        assert!(does_change(scene.store.project().item(item).unwrap(), what));
        scene.edit(|e| remove_change(e, item, what));
        assert_eq!(scene.picture(10).drawn, still, "{what}");
    }
}

#[test]
fn a_change_goes_on_the_picked_animator_unless_it_has_it() {
    let mut scene = Scene::new("AB");
    let first = scene.add_change(None, "opacity");
    assert_eq!(scene.add_change(Some(first), "position"), first);
    assert_ne!(scene.add_change(Some(first), "position"), first);
}

#[test]
fn an_animator_without_changes_leaves_joined_letters_alone() {
    let mut scene = Scene::new("office");
    let joined = scene.picture(10).layout.letters.len();
    assert!(joined < 6);
    scene.animator(&[]);
    assert_eq!(scene.picture(10).layout.letters.len(), joined);
}
