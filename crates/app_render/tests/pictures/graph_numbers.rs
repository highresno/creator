//! The nodes that count do the same for every pixel of a picture as `app_project` does for a plain number.

use super::graphs::{Graph, gives, number};
use app_project::graph::{OUT, compare, from_hsv, logic, map_range, math, to_hsv};
use app_project::schema::{COMPARE, LOGIC, MATH};
use app_project::{ItemId, Value};

/// Where the texels are looked at, and which number a ramp from `low` to `high` has there.
fn places(low: f64, high: f64) -> impl Iterator<Item = (u32, f64)> {
    (0..64).step_by(7).map(move |x| (x, low + (f64::from(x) + 0.5) / 64.0 * (high - low)))
}

fn ramp(g: &mut Graph, key: &str, low: f64, high: f64) -> ItemId {
    let across = g.across();
    let range = [("to_min", Value::Number(low)), ("to_max", Value::Number(high))];
    let ramp = g.add("map_range", &range);
    g.wire((across, key), (ramp, "in"));
    ramp
}

fn close(got: f64, wanted: f64, what: &str) {
    assert!((got - wanted).abs() < 0.006 + wanted.abs() * 0.01, "{what}: {got} should be {wanted}");
}

#[test]
fn math_is_the_same() {
    for op in MATH {
        for b in [-1.5, 0.0, 0.7, 2.0] {
            let mut g = Graph::new();
            let a = ramp(&mut g, "x", -3.0, 3.0);
            let node = g.add("math", &[("math_operation", Value::choice(op)), ("math_b", Value::Number(b))]);
            g.wire((a, OUT), (node, "math_a"));
            g.ends_with(node, OUT);
            let pixels = g.scene.light();
            for (x, a) in places(-3.0, 3.0) {
                // Near a step or an end without end, a hair more or less is another number.
                let wanted = math(op, a, b);
                let steady = [a - 0.02, a + 0.02].iter().all(|a| (math(op, *a, b) - wanted).abs() < 0.15);
                if steady {
                    close(number(pixels.at(x, 16)[0]), wanted, &format!("{a} {op} {b}"));
                }
            }
        }
    }
}

#[test]
fn compare_and_logic_are_the_same() {
    for op in COMPARE {
        let mut g = Graph::new();
        let a = ramp(&mut g, "x", 0.0, 1.0);
        let slack = ("compare_slack", Value::Number(0.2));
        let half = ("compare_b", Value::Number(0.5));
        let node = g.add("compare", &[("compare_operation", Value::choice(op)), half, slack]);
        g.wire((a, OUT), (node, "compare_a"));
        g.ends_with(node, OUT);
        let pixels = g.scene.light();
        for (x, a) in places(0.0, 1.0) {
            gives(pixels.at(x, 16), f64::from(u8::from(compare(op, a, 0.5, 0.2))));
        }
    }
    for op in LOGIC {
        let mut g = Graph::new();
        let node = g.add("boolean_math", &[("logic_operation", Value::choice(op))]);
        for (key, into) in [("x", "logic_a"), ("y", "logic_b")] {
            let across = g.across();
            g.wire((across, key), (node, into));
        }
        g.ends_with(node, OUT);
        let pixels = g.scene.light();
        for (a, b) in [(false, false), (false, true), (true, false), (true, true)] {
            let [x, y] = [(a, 64), (b, 32)].map(|(on, size)| if on { size - 4 } else { 4 });
            gives(pixels.at(x, y), f64::from(u8::from(logic(op, a, b))));
        }
    }
}

#[test]
fn map_range_is_the_same_with_and_without_a_picture_on_its_ends() {
    for how in ["linear", "stepped", "smooth", "smoother"] {
        for (from_picture, clamp) in [(false, true), (false, false), (true, true), (true, false)] {
            let mut g = Graph::new();
            let a = ramp(&mut g, "x", -0.5, 1.5);
            let values = [("from_min", 0.2), ("from_max", 0.9), ("to_min", 1.0), ("to_max", 3.0), ("steps", 3.0)];
            let mut values: Vec<_> = values.map(|(k, v)| (k, Value::Number(v))).into();
            values.extend([("range_between", Value::choice(how)), ("clamp", Value::Bool(clamp))]);
            let node = g.add("map_range", &values);
            g.wire((a, OUT), (node, "in"));
            if from_picture {
                let low = ramp(&mut g, "x", 0.2, 0.2);
                g.wire((low, OUT), (node, "from_min"));
            }
            g.ends_with(node, OUT);
            let pixels = g.scene.light();
            for (x, a) in places(-0.5, 1.5) {
                let is_on = |a: f64| map_range(a, [0.2, 0.9], [1.0, 3.0], how, 3.0, clamp);
                if (is_on(a - 0.01) - is_on(a + 0.01)).abs() < 0.2 {
                    close(number(pixels.at(x, 16)[0]), is_on(a), &format!("{how} of {a}, {from_picture}"));
                }
            }
        }
    }
}

#[test]
fn colours_are_taken_apart_and_put_together_the_same() {
    let color = [0.8, 0.3, 0.5];
    let [r, g_, b] = color;
    for (model, wanted) in [("rgb", color), ("hsv", to_hsv(color))] {
        for (key, wanted) in ["r", "g", "b"].iter().zip(wanted) {
            let mut g = Graph::on([r, g_, b, 1.0]);
            let node = g.add("separate_color", &[("color_model", Value::choice(model))]);
            g.wire((g.start, OUT), (node, "in"));
            g.ends_with(node, key);
            gives(g.middle(), wanted);
        }
    }
    let mut g = Graph::new();
    let node = g.add("combine_color", &[("color_model", Value::choice("hsv"))]);
    let hue = ramp(&mut g, "x", 0.0, 1.0);
    g.wire((hue, OUT), (node, "channel_1"));
    for (key, value) in [("channel_2", 0.6), ("channel_3", 0.9)] {
        g.scene.set(app_project::Thing::Item(node), key, Value::Number(value));
    }
    g.ends_with(node, OUT);
    let pixels = g.scene.light();
    for (x, hue) in places(0.0, 1.0) {
        for (got, wanted) in pixels.at(x, 16).iter().zip(from_hsv([hue, 0.6, 0.9])) {
            close(number(*got), wanted, &format!("hue {hue}"));
        }
    }
}

#[test]
fn random_is_the_same_on_a_picture_as_on_a_number() {
    let make = |on_picture: bool| {
        let mut g = Graph::new();
        let node = g.add("random", &[("random_seed", Value::Number(4.0)), ("random_id", Value::Number(2.0))]);
        if on_picture {
            let two = ramp(&mut g, "x", 2.0, 2.0);
            g.wire((two, OUT), (node, "random_id"));
        }
        g.ends_with(node, OUT);
        number(g.middle()[0])
    };
    let (plain, picture) = (make(false), make(true));
    assert!(plain > 0.0 && plain < 1.0);
    close(picture, plain, "random");
}

#[test]
fn a_curve_bends_a_picture_like_a_number() {
    let mut curves = app_project::content::Curves::straight();
    curves.channels[0].insert(1, [0.5, 0.8]);
    let mut g = Graph::new();
    let node = g.add("number_curve", &[("number_curve", Value::Curves(curves.clone().into()))]);
    let a = ramp(&mut g, "x", 0.0, 1.0);
    g.wire((a, OUT), (node, "curve_value"));
    g.ends_with(node, OUT);
    let pixels = g.scene.light();
    let [line, ..] = curves.lines();
    for (x, a) in places(0.0, 1.0) {
        close(number(pixels.at(x, 16)[0]), line.at(a), &format!("curve at {a}"));
    }
}

#[test]
fn coordinates_and_noise_cover_the_layer() {
    for unit in ["normalized", "uniform", "pixels"] {
        let mut g = Graph::new();
        let node = g.add("coordinates", &[("coordinate_unit", Value::choice(unit))]);
        g.ends_with(node, "x");
        let pixels = g.scene.light();
        let [left, right] = [0, 63].map(|x| number(pixels.at(x, 16)[0]));
        let (l, r) = match unit {
            "normalized" => (0.0078, 0.9922),
            "uniform" => (-1.969, 1.969),
            _ => (-31.5, 31.5),
        };
        close(left, l, unit);
        close(right, r, unit);
    }
    let mut g = Graph::new();
    let noise = g.add("noise", &[]);
    g.ends_with(noise, OUT);
    let pixels = g.scene.light();
    let all: Vec<_> = pixels.rgba.chunks(4).map(|p| number(p[0])).collect();
    let average = all.iter().sum::<f64>() / all.len() as f64;
    let least = all.iter().copied().fold(1.0, f64::min);
    assert!((average - 0.5).abs() < 0.15 && least < 0.4, "{average} {least}");
}

#[test]
fn noise_is_as_fine_with_a_large_seed_as_with_a_small_one() {
    let steps = |seed: f64| {
        let mut g = Graph::new();
        let noise = g.add("noise", &[("noise_seed", Value::Number(seed))]);
        g.ends_with(noise, OUT);
        let pixels = g.scene.light();
        let row: Vec<_> = (0..64).map(|x| number(pixels.at(x, 16)[0])).collect();
        // Beside each other the same number twice is a block.
        row.windows(2).filter(|pair| (pair[0] - pair[1]).abs() < 1e-6).count()
    };
    let [small, large] = [3.0, 9_000_000.0].map(steps);
    assert!(large <= small + 3, "{large} of 63 are blocks, and {small} with a small seed");
}

/// A picture of one number goes through as if it were a plain number, also right on a step.
#[test]
fn whole_numbers_from_a_picture_are_whole() {
    let through = |kind: &str, values: &[(&str, Value)], key: &str, number: f64| {
        let mut g = Graph::new();
        let even = ramp(&mut g, "x", number, number);
        let node = g.add(kind, values);
        g.wire((even, OUT), (node, key));
        g.ends_with(node, OUT);
        super::graphs::number(g.middle()[0])
    };
    for op in ["floor", "ceil", "fraction", "modulo", "snap", "less_than", "greater_than"] {
        for a in [-2.0, 0.0, 0.5, 1.0, 2.0, 3.0, 5.0, 7.0] {
            for b in [0.5, 1.0, 2.0] {
                let values = [("math_operation", Value::choice(op)), ("math_b", Value::Number(b))];
                close(through("math", &values, "math_a", a), math(op, a, b), &format!("{a} {op} {b}"));
            }
        }
    }
    for op in COMPARE.iter().take(4) {
        for a in [0.5, 1.0, 3.0] {
            let values = [("compare_operation", Value::choice(op)), ("compare_b", Value::Number(a))];
            let wanted = f64::from(u8::from(compare(op, a, a, 0.0)));
            close(through("compare", &values, "compare_a", a), wanted, &format!("{a} {op} itself"));
        }
    }
    let steps = [("range_between", Value::choice("stepped")), ("steps", Value::Number(3.0))];
    let wanted = map_range(0.75, [0.0, 1.0], [0.0, 1.0], "stepped", 3.0, true);
    close(through("map_range", &steps, "in", 0.75), wanted, "stepped");
}
