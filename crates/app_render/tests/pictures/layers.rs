use crate::scene::{GREY, RED, SIZE, Scene, near};
use app_project::{LayerKind, Name, Span, Thing, Value};
use app_render::Shot;
use app_time::{Fps, Frame};
use std::collections::BTreeSet;

#[test]
fn a_colour_comes_out_as_it_was_picked_and_nothing_is_see_through() {
    let mut scene = Scene::new();
    near(scene.shown(1).at(10, 10), [0.0; 4]);
    scene.solid([0.2, 0.6, 0.9, 1.0]);
    near(scene.shown(1).at(0, 0), [0.2, 0.6, 0.9, 1.0]);
    near(scene.shown(1).at(63, 31), [0.2, 0.6, 0.9, 1.0]);
}

#[test]
fn a_layer_is_drawn_where_its_matrix_says() {
    let mut scene = Scene::new();
    let layer = Thing::Layer(scene.solid(RED));
    scene.set(layer, "solid_size", Value::Pair([10.0, 4.0]));
    scene.set(layer, "anchor", Value::Pair([5.0, 2.0]));
    scene.set(layer, "position", Value::Pair([20.0, 16.0]));
    let flat = scene.shown(1);
    near(flat.at(15, 14), [1.0, 0.0, 0.0, 1.0]);
    near(flat.at(24, 17), [1.0, 0.0, 0.0, 1.0]);
    near(flat.at(14, 14), [0.0; 4]);
    near(flat.at(15, 13), [0.0; 4]);
    scene.set(layer, "rotation", Value::Number(90.0));
    let turned = scene.shown(1);
    near(turned.at(18, 11), [1.0, 0.0, 0.0, 1.0]);
    near(turned.at(15, 16), [0.0; 4]);
}

#[test]
fn see_through_layers_are_mixed_in_linear_light() {
    let mut scene = Scene::new();
    scene.solid([0.0, 0.0, 0.0, 1.0]);
    let white = scene.solid([1.0; 4]);
    scene.set(Thing::Layer(white), "opacity", Value::Number(50.0));
    // Half the light is 0.735 on the screen, not 0.5.
    near(scene.shown(1).at(5, 5), [0.735, 0.735, 0.735, 1.0]);
}

#[test]
fn light_above_white_is_kept_until_the_screen() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    let more = scene.solid([1.0; 4]);
    scene.set(Thing::Layer(more), "blend", Value::choice("add"));
    near(scene.light().at(5, 5), [2.0, 2.0, 2.0, 1.0]);
    near(scene.shown(1).at(5, 5), [1.0; 4]);
}

#[test]
fn blend_modes_give_what_their_formula_says() {
    for (mode, wanted) in
        [("multiply", 0.246), ("screen", 0.6547), ("difference", 0.0), ("overlay", 0.5), ("hard_mix", 1.0)]
    {
        let mut scene = Scene::new();
        scene.solid(GREY);
        let top = scene.solid(GREY);
        scene.set(Thing::Layer(top), "blend", Value::choice(mode));
        let is = scene.shown(1).at(5, 5);
        assert!((is[0] - wanted).abs() < 0.02, "{mode}: {is:?} should be {wanted}");
    }
}

#[test]
fn a_blur_spreads_the_light_and_keeps_all_of_it() {
    for radius in [3.0, 9.0, 40.0] {
        let mut scene = Scene::new();
        let id = scene.solid([1.0; 4]);
        let layer = Thing::Layer(id);
        scene.set(layer, "solid_size", Value::Pair([4.0, 4.0]));
        scene.set(layer, "anchor", Value::Pair([2.0, 2.0]));
        let blur = Thing::Item(scene.effect(id, "gaussian_blur"));
        scene.set(blur, "radius", Value::Number(radius));
        // Cut at the layer with its edges drawn out, a plain colour stays as it was.
        near(scene.shown(1).at(32, 16), [1.0; 4]);
        near(scene.shown(1).at(28, 16), [0.0; 4]);
        scene.set(blur, "clip", Value::Bool(false));
        let after = scene.light();
        let sum: f32 = after.rgba.iter().skip(3).step_by(4).sum();
        assert!(after.at(28, 16)[3] > 0.001, "radius {radius} does not reach outside");
        if radius < 15.0 {
            assert!((sum - 16.0).abs() < 0.4, "radius {radius}: {sum} should be 16");
        }
        let (left, right) = (after.at(27, 16), after.at(36, 15));
        near(left, right);
    }
}

/// The blur reaches much further out than the layer is large, and what lies outside the comp is not drawn.
#[test]
fn a_small_layer_is_blurred_as_far_as_it_is_seen_and_no_further() {
    let mut scene = Scene::new();
    let id = scene.square(4.0, [1.0; 4]);
    let blur = scene.effect_with(id, "gaussian_blur", &[("radius", Value::Number(12.0))]);
    scene.set(blur, "clip", Value::Bool(false));
    let far = scene.light().at(32 - 13, 16)[3];
    assert!(far > 0.0003, "{far} is seen 13 pixels out");
    // Another effect after it gets all of it: the same picture, with nothing cut.
    let last = scene.effect_with(id, "gaussian_blur", &[("radius", Value::Number(0.0))]);
    scene.set(last, "clip", Value::Bool(false));
    let whole = scene.light().at(32, 16)[3];
    scene.turn_off(last);
    let cut = scene.light().at(32, 16)[3];
    assert!((whole - cut).abs() < 0.002, "{whole} and {cut}");
}

#[test]
fn half_the_amount_is_half_the_effect() {
    let mut scene = Scene::new();
    let id = scene.solid([1.0; 4]);
    scene.set(Thing::Layer(id), "solid_size", Value::Pair([4.0, 4.0]));
    scene.set(Thing::Layer(id), "anchor", Value::Pair([2.0, 2.0]));
    let blur = Thing::Item(scene.effect(id, "gaussian_blur"));
    scene.set(blur, "clip", Value::Bool(false));
    let whole = scene.light().at(32, 16)[3];
    scene.set(blur, "amount", Value::Number(50.0));
    let half = scene.light().at(32, 16)[3];
    assert!((half - (1.0 + whole) / 2.0).abs() < 0.01, "{half} should be between 1 and {whole}");
}

#[test]
fn an_adjustment_layer_changes_what_is_below_inside_its_shape_only() {
    let mut scene = Scene::new();
    let below = Thing::Layer(scene.solid([1.0; 4]));
    scene.set(below, "solid_size", Value::Pair([32.0, 32.0]));
    scene.set(below, "anchor", Value::Pair([0.0, 0.0]));
    scene.set(below, "position", Value::Pair([0.0, 0.0]));
    let id = scene.add(LayerKind::Adjustment);
    let blur = Thing::Item(scene.effect(id, "gaussian_blur"));
    scene.set(blur, "radius", Value::Number(9.0));
    // Only the lower half of the comp.
    scene.set(Thing::Layer(id), "position", Value::Pair([32.0, 32.0]));
    let is = scene.light();
    near(is.at(30, 4), [1.0; 4]);
    near(is.at(33, 4), [0.0; 4]);
    assert!(is.at(33, 28)[3] > 0.2 && is.at(30, 28)[3] < 0.9, "it should be soft: {:?}", is.at(33, 28));
}

#[test]
fn a_comp_in_a_comp_shows_its_layers_and_half_size_looks_the_same() {
    let mut scene = Scene::new();
    let inner = scene.comp;
    scene.solid([0.2, 0.6, 0.9, 1.0]);
    let outer = scene.edit(|e| Ok(e.add_comp(Name::Word("test".into()), SIZE, Fps::FPS_25, Frame(50))));
    scene.comp = outer;
    let layer = Thing::Layer(scene.add(LayerKind::Comp { comp: inner }));
    scene.set(layer, "scale", Value::Pair([50.0, 50.0]));
    let whole = scene.shown(1);
    near(whole.at(32, 16), [0.2, 0.6, 0.9, 1.0]);
    near(whole.at(10, 16), [0.0; 4]);
    let half = scene.shown(2);
    assert_eq!(half.size, [32, 16]);
    near(half.at(16, 8), [0.2, 0.6, 0.9, 1.0]);
    near(half.at(5, 8), [0.0; 4]);
}

#[test]
fn a_comp_in_a_comp_runs_at_its_own_rate_from_its_own_start_also_in_solo() {
    let mut scene = Scene::new();
    let outer = scene.comp;
    let inner = scene.edit(|e| {
        let inner = e.add_comp(Name::Word("test".into()), SIZE, Fps::new(50, 1).unwrap(), Frame(120));
        e.comp(inner)?.range.start = Frame(20);
        Ok(inner)
    });
    scene.comp = inner;
    let flash = scene.solid([0.2, 0.6, 0.9, 1.0]);
    // Two frames of its own are one of the other comp.
    scene.edit(|e| e.layer(flash).map(|l| l.span = Span { start: Frame(30), end: Frame(32) }));
    scene.comp = outer;
    let clip = scene.add(LayerKind::Comp { comp: inner });
    scene.edit(|e| e.move_layer(clip, Frame(5)));
    for solo in [None, Some(BTreeSet::from([clip]))] {
        for (frame, alpha) in [(9.0, 0.0), (10.0, 1.0), (11.0, 0.0)] {
            let shot = Shot { frame, solo: solo.clone(), ..scene.shot() };
            assert_eq!(scene.shown_as(&shot).at(32, 16)[3], alpha, "frame {frame}, {solo:?}");
        }
    }
}

#[test]
fn muted_layers_and_layers_at_another_time_are_not_there() {
    let mut scene = Scene::new();
    let id = scene.solid([1.0; 4]);
    scene.edit(|e| {
        e.layer(id)?.muted = true;
        Ok(())
    });
    near(scene.shown(1).at(5, 5), [0.0; 4]);
    scene.edit(|e| {
        e.layer(id)?.muted = false;
        e.move_layer(id, Frame(3))
    });
    near(scene.shown(1).at(5, 5), [0.0; 4]);
}

#[test]
fn a_picture_too_large_for_the_card_is_made_smaller_not_a_crash() {
    let mut scene = Scene::new();
    let comp = scene.comp;
    scene.edit(|e| {
        e.comp(comp)?.size = [32_768, 100];
        Ok(())
    });
    scene.solid([1.0; 4]);
    let is = scene.shown(1);
    near(is.at(5, 5), [1.0; 4]);
    let [w, h] = is.size.map(f64::from);
    assert!((w / h - 327.68).abs() < 6.0, "the shape changed: {w} x {h}");
}

#[test]
fn the_exclusion_of_something_brighter_than_white_is_never_below_black() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    for mode in ["add", "exclusion"] {
        let layer = scene.solid([1.0; 4]);
        scene.set(Thing::Layer(layer), "blend", Value::choice(mode));
    }
    near(scene.light().at(5, 5), [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_line_thinner_than_a_texel_is_as_much_fainter() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    let layer = Thing::Layer(layer);
    scene.set(layer, "solid_size", Value::Pair([20.0; 2]));
    scene.set(layer, "anchor", Value::Pair([10.0; 2]));
    scene.set(layer, "scale", Value::Pair([1.25, 100.0]));
    let is = scene.light();
    let across: f32 = (0..SIZE[0]).map(|x| is.at(x, SIZE[1] / 2)[0]).sum();
    assert!((across - 0.25).abs() < 0.03, "{across}");
}
