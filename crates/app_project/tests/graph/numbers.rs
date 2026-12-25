use crate::scene::Scene;
use app_project::graph::{Flow, OUT, chance, compare, from_hsv, logic, map_range, math, to_hsv};
use app_project::{Address, Eval, Expression, Moment, Thing, Value};
use app_time::Frame;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

#[test]
fn math_never_gives_a_number_that_is_not_real() {
    for (op, a, b, wanted) in [
        ("add", 1.0, 2.0, 3.0),
        ("divide", 1.0, 0.0, 0.0),
        ("power", -1.0, 0.5, 0.0),
        ("logarithm", 8.0, 2.0, 3.0),
        ("round", 2.5, 0.0, 3.0),
        ("modulo", -5.0, 3.0, -2.0),
        ("snap", 7.0, 3.0, 6.0),
        ("exponent", 5000.0, 0.0, 0.0),
        ("sign", -3.0, 0.0, -1.0),
    ] {
        near(math(op, a, b), wanted);
    }
}

#[test]
fn logic_and_compare_say_what_they_are_called() {
    assert!(logic("nimply", true, false) && !logic("nimply", true, true) && logic("imply", false, false));
    assert!(logic("not", false, true) && !logic("xor", true, true) && logic("nand", false, true));
    assert!(compare("equal", 1.0, 1.0005, 0.001) && compare("not_equal", 1.0, 1.1, 0.001));
}

#[test]
fn colors_go_to_hsv_and_back() {
    for color in [[1.0, 0.0, 0.0], [0.2, 0.7, 0.4], [0.5, 0.5, 0.5], [0.1, 0.2, 0.9]] {
        from_hsv(to_hsv(color)).iter().zip(color).for_each(|(a, b)| near(*a, b));
    }
}

#[test]
fn a_range_is_mapped_as_the_effect_does() {
    near(map_range(0.5, [0.0, 1.0], [10.0, 20.0], "linear", 4.0, false), 15.0);
    near(map_range(2.0, [0.0, 1.0], [0.0, 1.0], "linear", 4.0, true), 1.0);
    near(map_range(0.5, [0.0, 1.0], [0.0, 1.0], "smooth", 4.0, false), 0.5);
}

#[test]
fn chance_is_the_same_every_time_and_spread_out() {
    let all: Vec<f64> = (0..1000).map(|i| chance([f64::from(i), 0.0, 0.0])).collect();
    assert_eq!(chance([3.0, 0.0, 0.0]), all[3]);
    assert_eq!(chance([-0.0, 0.0, 0.0]), all[0]);
    let average = all.iter().sum::<f64>() / 1000.0;
    assert!((0.45..0.55).contains(&average) && all.iter().all(|n| (0.0..=1.0).contains(n)));
}

#[test]
fn a_wire_carries_one_number_whatever_it_goes_between() {
    let mut s = Scene::new();
    let (value, blur, blend, switch) = (s.add("value"), s.add("gaussian_blur"), s.add("blend"), s.add("switch"));
    s.number(value, "value", 0.4);
    s.wire((value, OUT), (blur, "radius"));
    assert_eq!(s.arrives(blur, "radius"), Some(Value::Number(0.4)));
    s.wire((value, OUT), (blend, "amount"));
    assert_eq!(s.arrives(blend, "amount"), Some(Value::Number(40.0)));
    s.wire((value, OUT), (switch, "switch_on"));
    assert_eq!(s.arrives(switch, "switch_on"), Some(Value::Bool(false)));
    s.number(value, "value", 0.6);
    assert_eq!(s.arrives(switch, "switch_on"), Some(Value::Bool(true)));
    // The index of a dropdown, held to the last one.
    s.wire((value, OUT), (blur, "dimensions"));
    assert_eq!(s.arrives(blur, "dimensions"), Some(Value::choice("horizontal")));
    s.number(value, "value", 99.0);
    assert_eq!(s.arrives(blur, "dimensions"), Some(Value::choice("vertical")));
    // Held to the range of what it goes into.
    assert_eq!(s.arrives(blend, "amount"), Some(Value::Number(100.0)));
    let color = s.add("color");
    s.set(color, "color", Value::Color([0.0, 1.0, 0.0, 1.0]));
    s.wire((color, OUT), (blur, "radius"));
    assert_eq!(s.arrives(blur, "radius"), Some(Value::Number(0.7152)));
}

#[test]
fn nodes_work_numbers_out_together() {
    let mut s = Scene::new();
    let (a, b, menu) = (s.add("math"), s.add("math"), s.add("menu_switch"));
    s.number(a, "math_a", 2.0);
    s.number(a, "math_b", 3.0);
    s.wire((a, OUT), (b, "math_a"));
    s.wire((a, OUT), (b, "math_b"));
    s.set(b, "math_operation", Value::choice("multiply"));
    near(s.out(b), 25.0);
    let lines: Vec<String> = s.home().list(menu).iter().map(|l| l.key.as_str().to_owned()).collect();
    s.wire((b, OUT), (menu, &lines[1]));
    near(s.out(menu), 0.0);
    s.set(menu, "menu_item", Value::choice(&lines[1]));
    near(s.out(menu), 25.0);
}

#[test]
fn many_nodes_that_each_need_the_last_one_twice_take_no_time() {
    let mut s = Scene::new();
    let graph = s.graph;
    let last = s.edit(|e| {
        let mut last = e.add_node(graph, "value", [0.0; 2])?;
        for _ in 0..200 {
            let next = e.add_node(graph, "math", [0.0; 2])?;
            for key in ["math_a", "math_b"] {
                e.link(graph, &app_project::Socket::new(last, OUT), &app_project::Socket::new(next, key))?;
            }
            e.change_value(
                &Address::new(Thing::Item(next), "math_operation"),
                Frame(0),
                &Value::choice("maximum"),
                false,
            )?;
            last = next;
        }
        Ok(last)
    });
    near(s.out(last), 0.5);
}

#[test]
fn a_repeat_starts_each_round_with_what_the_last_one_ended_with() {
    let mut s = Scene::new();
    let graph = s.graph;
    let [start, end] = s.edit(|e| e.add_repeat(graph, Flow::Number, [0.0; 2]));
    let line = s.home().list(end)[0].key.as_str().to_owned();
    let (add, times) = (s.add("math"), s.add("math"));
    s.wire((start, &line), (times, "math_a"));
    s.number(times, "math_b", 2.0);
    s.set(times, "math_operation", Value::choice("multiply"));
    s.wire((times, OUT), (add, "math_a"));
    s.wire((start, "index"), (add, "math_b"));
    s.wire((add, OUT), (end, &line));
    s.number(start, &line, 1.0);
    s.number(start, "repeat_rounds", 4.0);
    // ((((1·2+0)·2+1)·2+2)·2+3)
    near(s.out_at(end, &line, 0.0), 27.0);
    // A look at a node inside it shows the last round.
    near(s.out(times), 24.0);
    near(s.out_at(start, "index", 0.0), 3.0);
    s.edit(|e| {
        e.item(start)?.enabled = false;
        Ok(())
    });
    near(s.out_at(end, &line, 0.0), 1.0);
}

#[test]
fn time_and_keys_count_in_the_comp() {
    let mut s = Scene::new();
    let (time, value) = (s.add("scene_time"), s.add("value"));
    near(s.out_at(time, "sec", 50.0), 2.0);
    near(s.out_at(time, "frame", 50.4), 50.0);
    let at = Address::new(Thing::Item(value), "value");
    s.edit(|e| {
        e.add_key(&at, Frame(0))?;
        e.set_key(&at, Frame(10), &Value::Number(1.5))
    });
    near(s.out_at(value, OUT, 5.0), 1.0);
}

#[test]
fn a_picture_on_a_number_makes_a_picture_and_an_average_makes_a_number() {
    let mut s = Scene::new();
    let (math, average, turn) = (s.add("math"), s.add("average"), s.add("switch"));
    let start = s.start;
    let flow =
        |s: &Scene, node| s.store.project().wiring(s.graph).unwrap().flow_out(&app_project::Socket::new(node, OUT));
    assert_eq!(flow(&s, math), Flow::Number);
    s.wire((start, OUT), (math, "math_b"));
    assert_eq!(flow(&s, math), Flow::Picture);
    s.wire((start, OUT), (average, "in"));
    assert_eq!(flow(&s, average), Flow::Number);
    s.wire((average, OUT), (math, "math_b"));
    assert_eq!(flow(&s, math), Flow::Number);
    // On or off is one for the whole picture.
    s.wire((start, OUT), (turn, "switch_on"));
    assert_eq!(flow(&s, turn), Flow::Number);
}

#[test]
fn an_expression_in_a_shared_graph_can_be_kept() {
    let mut s = Scene::new();
    let value = s.add("value");
    s.edit(|e| {
        let source = "1 + 1".to_owned();
        e.item(value)?.params.get_mut("value").unwrap().expression =
            Some(Expression { source, refs: Vec::new(), enabled: true, seed: None });
        Ok(())
    });
    let project = s.store.project();
    let comp = project.comp_of(Thing::Layer(s.layer)).unwrap().id;
    let eval = Eval::new(project).used_by(s.layer);
    // Without somebody to run it, it does nothing.
    near(eval.number(Thing::Item(value), "value", Moment::new(comp, Frame(0))), 0.5);
}

#[test]
fn a_muted_node_passes_its_main_number_on() {
    let mut s = Scene::new();
    let math = s.add("math");
    s.number(math, "math_a", 3.0);
    s.edit(|e| {
        e.item(math)?.enabled = false;
        Ok(())
    });
    near(s.out(math), 3.0);
}

#[test]
fn a_muted_node_that_gives_something_else_passes_its_first_number_on() {
    let first = [("compare", "compare_a"), ("random", "random_min"), ("combine_color", "channel_1")];
    for (kind, key) in first {
        let mut s = Scene::new();
        let node = s.add(kind);
        s.number(node, key, 0.7);
        s.edit(|e| {
            e.item(node)?.enabled = false;
            Ok(())
        });
        near(s.out(node), 0.7);
    }
    let mut s = Scene::new();
    let node = s.add("boolean_math");
    s.set(node, "logic_a", Value::Bool(true));
    s.edit(|e| {
        e.item(node)?.enabled = false;
        Ok(())
    });
    near(s.out(node), 1.0);
}

#[test]
fn a_hue_goes_round() {
    let mut s = Scene::new();
    let [node, one] = ["combine_color", "value"].map(|k| s.add(k));
    s.set(node, "color_model", Value::choice("hsv"));
    s.number(node, "channel_2", 1.0);
    s.number(node, "channel_3", 1.0);
    s.number(one, "value", 1.5);
    s.wire((one, OUT), (node, "channel_1"));
    assert_eq!(s.arrives(node, "channel_1"), Some(Value::Number(1.5)));
    let hue = s.add("hue_saturation");
    s.number(one, "value", 270.0);
    s.wire((one, OUT), (hue, "hue"));
    assert_eq!(s.arrives(hue, "hue"), Some(Value::Number(270.0)));
}
