//! What must come out number by number: nothing is lost, made up or read from too few places.

use crate::films::{Files, film};
use crate::scene::{GREY, SIZE, Scene, near};
use app_media::{Chroma, Coding, Layout, Picture};
use app_project::Thing;
use app_project::Value::{self, Bool, Number, Pair};

/// A picture as large as the comp, or twice as large, with a colour for each pixel.
fn picture(size: [u32; 2], color: impl Fn(u32, u32) -> [u8; 4]) -> Picture {
    let bytes = (0..size[1]).flat_map(|y| (0..size[0]).flat_map(move |x| [x, y])).collect::<Vec<_>>();
    let bytes = bytes.as_chunks::<2>().0.iter().flat_map(|[x, y]| color(*x, *y)).collect();
    Picture::from_planes(size, Layout::Rgba8, Coding::default(), vec![bytes]).unwrap()
}

fn board(x: u32, y: u32) -> [u8; 4] {
    if (x + y).is_multiple_of(2) { [255; 4] } else { [0, 0, 0, 255] }
}

#[test]
fn a_picture_that_is_made_a_little_smaller_is_not_read_from_single_points() {
    let size = SIZE.map(|n| n * 2);
    let mut scene = Scene::new();
    let layer = Thing::Layer(film(&mut scene, Files::of(picture(size, board)), size));
    // How far from even grey the finest detail there is may come out.
    for (scale, most) in [(100.0, 0.51), (75.0, 0.26), (60.0, 0.1), (51.0, 0.05), (50.0, 0.01)] {
        scene.set(layer, "scale", Pair([scale; 2]));
        let is = scene.light();
        let seen = |x, y| (is.at(x, y)[0] - 0.5).abs();
        let far = (8..24).flat_map(|y| (16..48).map(move |x| (x, y))).map(|(x, y)| seen(x, y)).fold(0.0, f32::max);
        assert!(far < most, "{scale} %: {far} from grey");
    }
}

#[test]
fn a_move_by_whole_pixels_changes_no_pixel() {
    let noise = |x: u32, y: u32| [(x * 37 + y * 91) as u8, (x * y * 13) as u8, (x * 5) as u8, 255];
    let moved = |kind: &str, values: &[(&str, Value)]| {
        let mut scene = Scene::new();
        let layer = film(&mut scene, Files::of(picture(SIZE, noise)), SIZE);
        let before = scene.light();
        scene.effect_with(layer, kind, values);
        (before, scene.light())
    };
    let corners = ["pin_top_left", "pin_top_right", "pin_bottom_left", "pin_bottom_right"];
    let (before, after) = moved("corner_pin", &corners.map(|c| (c, Pair([16.0, 8.0]))));
    for (x, y) in [(17, 9), (30, 20), (63, 31), (40, 15)] {
        near(after.at(x, y), before.at(x - 16, y - 8));
    }
    // A quarter of the picture to the side. What goes out comes in again.
    let roll = [("tiles", Pair([1.0; 2])), ("tile_offset", Pair([25.0, 0.0])), ("tile_mirror", Bool(false))];
    let (before, after) = moved("mirror_tile", &roll);
    for (x, y) in [(0, 0), (15, 9), (16, 9), (17, 9), (63, 31)] {
        near(after.at(x, y), before.at((x + 48) % 64, y));
    }
}

#[test]
fn hard_mix_of_a_picture_and_its_opposite_is_white() {
    let ramp = |x: u32, _| [(x * 4 + 1) as u8, (x * 3) as u8, (255 - x * 2) as u8, 255];
    let mut scene = Scene::new();
    let below = film(&mut scene, Files::of(picture(SIZE, ramp)), SIZE);
    let copy = scene.store.project().layer(below).unwrap().kind.clone();
    let above = scene.add(copy);
    scene.effect(above, "invert");
    scene.set(Thing::Layer(above), "blend", Value::choice("hard_mix"));
    let is = scene.shown(1);
    (0..64).for_each(|x| near(is.at(x, 5), [1.0; 4]));
}

#[test]
fn light_above_white_goes_through_a_blend_mode_made_around_grey() {
    for mode in ["overlay", "soft_light", "color", "linear_light", "pin_light", "vivid_light", "hue", "saturation"] {
        let mut scene = Scene::new();
        let below = scene.solid([1.0; 4]);
        scene.effect_with(below, "exposure", &[("exposure", Number(2.0))]);
        let above = scene.solid(GREY);
        scene.set(Thing::Layer(above), "blend", Value::choice(mode));
        let is = scene.light().at(5, 5);
        assert!((is[0] - 4.0).abs() < 0.05, "{mode}: {is:?} should still be four times white");
        // What makes white black does the same with what is above it.
        scene.set(Thing::Layer(above), "solid_color", Value::Color([0.0, 0.0, 0.0, 1.0]));
        if mode == "linear_light" {
            near(scene.light().at(5, 5), [0.0, 0.0, 0.0, 1.0]);
        }
    }
}

#[test]
fn a_blur_of_what_is_shown_makes_no_ring() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    let square = scene.square(12.0, [1.0; 4]);
    let values = [("radius", Number(6.0)), ("linear_light", Bool(false)), ("clip", Bool(false))];
    scene.effect_with(square, "gaussian_blur", &values);
    let is = scene.light();
    (0..64).for_each(|x| near(is.at(x, 16), [1.0; 4]));
}

#[test]
fn a_matte_grows_with_the_colour_that_is_nearest() {
    // Red, a gap, and blue farther to the right.
    let color = |x: u32, _| match x {
        16..24 => [255, 0, 0, 255],
        44..52 => [0, 0, 255, 255],
        _ => [0; 4],
    };
    let mut scene = Scene::new();
    let layer = film(&mut scene, Files::of(picture(SIZE, color)), SIZE);
    scene.effect_with(layer, "shrink_grow_matte", &[("matte_size", Number(30.0))]);
    let is = scene.light();
    near(is.at(28, 16), [1.0, 0.0, 0.0, 1.0]);
    near(is.at(40, 16), [0.0, 0.0, 1.0, 1.0]);
    near(is.at(4, 16), [1.0, 0.0, 0.0, 1.0]);
}

/// Cameras write up to 109 % (1023 of 940), and it can be taken down again.
#[test]
fn whites_above_white_in_a_film_are_still_there() {
    let level = |n: u16| {
        let plane = |v: u16, count: u32| (0..count).flat_map(|_| v.to_le_bytes()).collect::<Vec<u8>>();
        let whole = SIZE[0] * SIZE[1];
        let layout = Layout::Yuv { chroma: Chroma::Full, bits: 10, alpha: false };
        let planes = vec![plane(n, whole), plane(512, whole), plane(512, whole)];
        Picture::from_planes(SIZE, layout, Coding::default(), planes).unwrap()
    };
    let light = |n: u16, profile: &str| {
        let mut scene = Scene::new();
        let layer = film(&mut scene, Files::of(level(n)), SIZE);
        let media = scene.store.project().layer(layer).unwrap().kind.media().unwrap();
        scene.edit(|e| {
            e.media_item(media)?.color.picked = Some(profile.into());
            Ok(())
        });
        scene.light().at(5, 5)[0]
    };
    assert!((light(940, "rec709") - 1.0).abs() < 0.003);
    let wanted = app_color::to_linear(app_color::Curve::Srgb, 955.0 / 876.0) as f32;
    assert!((light(1019, "rec709") - wanted).abs() < 0.005);
    // The curves for HDR end at the top of the signal.
    assert_eq!(light(1019, "rec2100_pq"), light(940, "rec2100_pq"));
}
