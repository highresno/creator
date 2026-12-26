//! A graph on a layer: what comes out of it, looked at texel by texel. That single numbers are the same on the card as in
//! `app_project` is in `graph_numbers`.

use super::scene::{RED, SIZE, Scene, near};
use app_project::graph::{Flow, IN, OUT, ROUND, Socket, Spot};
use app_project::schema::GRAPH;
use app_project::{GraphId, ItemId, LayerId, LayerKind, Name, ParamKey, Thing, Value};
use app_render::{Look, Pixels, Shot, Watched, WatchedNode};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;

pub struct Graph {
    pub scene: Scene,
    /// The effect that has the graph.
    pub user: ItemId,
    pub graph: GraphId,
    pub start: ItemId,
    pub end: ItemId,
}

/// A display value in linear light, with no end upwards.
pub fn light(d: f64) -> f32 {
    let light = if d > 1.0 {
        1.0 + (d - 1.0) * 2.275
    } else if d > 0.04045 {
        ((d + 0.055) / 1.055).powf(2.4)
    } else {
        d / 12.92
    };
    light as f32
}

/// The number a texel holds.
pub fn number(light: f32) -> f64 {
    let l = f64::from(light);
    if l > 1.0 {
        1.0 + (l - 1.0) / 2.275
    } else if l > 0.003_130_8 {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    } else {
        l * 12.92
    }
}

pub fn grey(d: f64) -> [f32; 4] {
    let l = light(d);
    [l, l, l, 1.0]
}

impl Graph {
    /// On a grey layer that covers the comp.
    pub fn new() -> Self {
        Self::on([0.5, 0.5, 0.5, 1.0])
    }

    pub fn on(color: [f64; 4]) -> Self {
        let mut scene = Scene::new();
        let layer = scene.solid(color);
        Self::on_layer(scene, layer)
    }

    pub fn on_layer(mut scene: Scene, layer: LayerId) -> Self {
        let graph = scene.edit(|e| e.new_graph(Name::own("Look"), Fps::FPS_25));
        let user = scene.effect(layer, "effect_nodes");
        scene.set(Thing::Item(user), GRAPH, Value::Ref(Some(Thing::Graph(graph))));
        let nodes = scene.store.project().graph(graph).unwrap().clone();
        let [start, end] = ["in", "out"].map(|k| nodes.nodes().iter().find(|n| n.kind.as_str() == k).unwrap().id);
        Self { scene, user, graph, start, end }
    }

    pub fn add(&mut self, kind: &str, values: &[(&str, Value)]) -> ItemId {
        let graph = self.graph;
        let node = self.scene.edit(|e| e.add_node(graph, kind, [0.0, 0.0]));
        for (key, value) in values {
            self.scene.set(Thing::Item(node), key, value.clone());
        }
        node
    }

    pub fn wire(&mut self, from: (ItemId, &str), to: (ItemId, &str)) {
        let graph = self.graph;
        self.scene.edit(|e| e.link(graph, &Socket::new(from.0, from.1), &Socket::new(to.0, to.1)));
    }

    /// In a row from the start to the end of the graph.
    pub fn chain(&mut self, nodes: &[ItemId]) {
        let mut from = self.start;
        for node in nodes.iter().chain([&self.end.clone()]) {
            self.wire((from, OUT), (*node, IN));
            from = *node;
        }
    }

    pub fn ends_with(&mut self, node: ItemId, key: &str) {
        self.wire((node, key), (self.end, IN));
    }

    /// A picture that goes from 0 to 1 across the layer.
    pub fn across(&mut self) -> ItemId {
        self.add("coordinates", &[])
    }

    pub fn middle(&mut self) -> [f32; 4] {
        self.scene.light().at(SIZE[0] / 2, SIZE[1] / 2)
    }

    fn seen_with(&mut self, look: Look) -> Pixels {
        let shot = Shot { look, ..self.scene.shot() };
        let picture = self.scene.renderer.light(self.scene.store.project(), &shot, &self.scene.sources).unwrap();
        self.scene.renderer.read(&picture.texture).unwrap()
    }
}

fn float(n: f64) -> Value {
    Value::Number(n)
}

pub fn gives(pixel: [f32; 4], wanted: f64) {
    near(pixel, grey(wanted));
}

#[test]
fn an_empty_graph_changes_nothing() {
    let mut g = Graph::new();
    gives(g.middle(), 0.5);
}

#[test]
fn effects_in_a_graph_look_like_the_same_effects_on_the_layer() {
    for kind in ["gaussian_blur", "invert", "pixelate", "lens_distortion", "glow", "hue_saturation", "grain"] {
        let make = |in_graph: bool| {
            let mut scene = Scene::new();
            let layer = scene.solid(RED);
            scene.effect_with(layer, "checker", &[("check_size", Value::Pair([9.0, 7.0]))]);
            let values: &[(&str, Value)] = match kind {
                "lens_distortion" => &[("lens_bend", float(80.0))],
                "hue_saturation" => &[("hue", float(70.0))],
                "gaussian_blur" | "glow" => &[("radius", float(5.0))],
                _ => &[],
            };
            if in_graph {
                let mut g = Graph::on_layer(scene, layer);
                let node = g.add(kind, values);
                g.chain(&[node]);
                scene = g.scene;
            } else {
                scene.effect_with(layer, kind, values);
            }
            scene.light()
        };
        let (own, node) = (make(false), make(true));
        let far = own.rgba.iter().zip(&node.rgba).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(far < 0.002, "{kind} is {far} off");
    }
}

#[test]
fn how_much_of_the_effect_there_is_counts_for_the_graph() {
    let mut g = Graph::new();
    let node = g.add("invert", &[]);
    g.chain(&[node]);
    g.scene.set(Thing::Item(node), "amount", float(0.0));
    gives(g.middle(), 0.5);
    g.scene.set(Thing::Item(node), "amount", float(100.0));
    let color = g.add("color", &[("color", Value::Color([1.0; 4]))]);
    g.ends_with(color, OUT);
    gives(g.middle(), 1.0);
    let user = Thing::Item(g.user);
    g.scene.set(user, "amount", float(50.0));
    let half = f32::midpoint(light(0.5), 1.0);
    near(g.middle(), [half, half, half, 1.0]);
}

#[test]
fn a_number_far_above_white_or_below_black_comes_back_whole() {
    for (value, times) in [(100.0, 128.0), (3.0, 256.0), (-5.0, 64.0), (0.25, -100.0)] {
        let mut g = Graph::new();
        // A picture of one number, times something and back.
        let across = g.across();
        let start = g.add("math", &[("math_operation", Value::choice("multiply")), ("math_b", float(0.0))]);
        g.wire((across, "x"), (start, "math_a"));
        let set = g.add("math", &[("math_b", float(value))]);
        let more = g.add("math", &[("math_operation", Value::choice("multiply")), ("math_b", float(times))]);
        let less = g.add("math", &[("math_operation", Value::choice("divide")), ("math_b", float(times))]);
        let end = g.add("math", &[("math_operation", Value::choice("divide")), ("math_b", float(value))]);
        for (from, to) in [(start, set), (set, more), (more, less), (less, end)] {
            g.wire((from, OUT), (to, IN));
        }
        g.ends_with(end, OUT);
        let got = number(g.middle()[0]);
        assert!((got - 1.0).abs() < 0.004, "{value} times {times} came back as {got}");
    }
}

#[test]
fn a_picture_on_a_radius_blurs_more_where_it_is_brighter() {
    let mut scene = Scene::new();
    let layer = scene.solid([1.0; 4]);
    scene.effect_with(layer, "checker", &[("check_size", Value::Pair([4.0, 4.0]))]);
    let mut g = Graph::on_layer(scene, layer);
    let blur = g.add("gaussian_blur", &[]);
    let across = g.across();
    let more = g.add("math", &[("math_operation", Value::choice("multiply")), ("math_b", float(12.0))]);
    g.wire((across, "x"), (more, IN));
    g.wire((more, OUT), (blur, "radius"));
    g.chain(&[blur]);
    let pixels = g.scene.light();
    // How different the texels of a piece of a row are.
    let spread = |from: u32| {
        let row: Vec<_> = (from..from + 8).map(|x| pixels.at(x, 16)[0]).collect();
        row.iter().copied().fold(0.0, f32::max) - row.iter().copied().fold(1.0, f32::min)
    };
    assert!(spread(0) > 0.5 && spread(50) < 0.15, "{} {}", spread(0), spread(50));
}

#[test]
fn a_picture_on_the_strength_moves_each_texel_as_that_strength_by_itself_does() {
    // What is on the strength at a column, in one wire or on one of the two numbers.
    let make = |most: f64, part: Option<u8>, at: Option<u32>| {
        let mut scene = Scene::new();
        let layer = scene.solid([1.0; 4]);
        scene.effect_with(layer, "checker", &[("check_size", Value::Pair([5.0, 5.0]))]);
        let mut g = Graph::on_layer(scene, layer);
        let own = 7.0;
        let there = at.map_or(0.0, |x| most * (f64::from(x) + 0.5) / f64::from(SIZE[0]));
        let strength = [0, 1].map(|n| if part.is_none_or(|p| p == n) { there } else { own });
        let values = [("displace_strength", Value::Pair(strength)), ("displace_size", float(15.0))];
        let displace = g.add("displace", &values);
        g.chain(&[displace]);
        if at.is_none() {
            let across = g.across();
            let more = g.add("math", &[("math_operation", Value::choice("multiply")), ("math_b", float(most))]);
            g.wire((across, "x"), (more, IN));
            let to = Socket { part, ..Socket::new(displace, "displace_strength") };
            let graph = g.graph;
            g.scene.edit(|e| e.link(graph, &Socket::new(more, OUT), &to));
        }
        g.scene.light()
    };
    for (most, part) in [(20.0, None), (-20.0, None), (20.0, Some(0)), (20.0, Some(1))] {
        let wired = make(most, part, None);
        for x in [9, 30, 45, 58] {
            let alone = make(most, part, Some(x));
            for y in 4..28 {
                let [is, wanted] = [&wired, &alone].map(|p| p.at(x, y));
                let far = is.iter().zip(wanted).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                assert!(far < 0.03, "{most} {part:?} at {x} {y}: {is:?} and not {wanted:?}");
            }
        }
    }
}

#[test]
fn a_switch_and_a_whole_value_take_the_average_of_a_picture() {
    for (white, wanted) in [(0.8, 1.0), (0.2, 0.0)] {
        let mut g = Graph::on([white, white, white, 1.0]);
        let switch = g.add("switch", &[]);
        g.wire((g.start, OUT), (switch, "switch_on"));
        g.ends_with(switch, OUT);
        gives(g.middle(), wanted);
    }
    let mut g = Graph::new();
    let across = g.across();
    let average = g.add("average", &[]);
    g.wire((across, "x"), (average, IN));
    g.ends_with(average, OUT);
    let got = number(g.middle()[0]);
    assert!((got - 0.5).abs() < 0.01, "{got}");
}

#[test]
fn blend_lays_the_top_over_the_base() {
    let mut g = Graph::on([0.0, 0.0, 1.0, 1.0]);
    let top = g.add("color", &[("color", Value::Color(RED))]);
    let half = g.add("set_alpha", &[("alpha_value", float(0.5))]);
    let blend = g.add("blend", &[]);
    g.wire((top, OUT), (half, IN));
    g.wire((g.start, OUT), (blend, "a"));
    g.wire((half, OUT), (blend, "b"));
    g.ends_with(blend, OUT);
    near(g.middle(), [0.5, 0.0, 0.5, 1.0]);
    g.scene.set(Thing::Item(blend), "blend", Value::choice("add"));
    near(g.middle(), [0.5, 0.0, 1.0, 1.0]);
    g.scene.set(Thing::Item(blend), "amount", float(0.0));
    near(g.middle(), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn what_is_laid_over_a_layer_stays_inside_its_shape() {
    let mut g = Graph::on([0.0, 0.0, 1.0, 1.0]);
    let (base, top) = (g.add("set_alpha", &[]), g.add("color", &[("color", Value::Color(RED))]));
    let blend = g.add("blend", &[]);
    g.wire((g.start, OUT), (base, IN));
    g.wire((base, OUT), (blend, "a"));
    g.wire((top, OUT), (blend, "b"));
    g.ends_with(blend, OUT);
    let mut with = |there: f64, amount: f64, keeps: bool| {
        g.scene.set(Thing::Item(base), "alpha_value", float(there));
        g.scene.set(Thing::Item(blend), "amount", float(amount));
        g.scene.set(Thing::Item(blend), "keep_shape", Value::Bool(keeps));
        g.middle()
    };
    near(with(0.0, 100.0, true), [0.0; 4]);
    // As in a project from before the switch came.
    near(with(0.0, 100.0, false), [1.0, 0.0, 0.0, 1.0]);
    near(with(0.5, 100.0, true), [0.5, 0.0, 0.0, 0.5]);
    near(with(1.0, 100.0, true), [1.0, 0.0, 0.0, 1.0]);
    near(with(1.0, 50.0, true), [0.5, 0.0, 0.5, 1.0]);
}

fn with_blur_and_turn() -> (Graph, [ItemId; 2]) {
    let mut scene = Scene::new();
    let layer = scene.solid(RED);
    scene.effect_with(
        layer,
        "checker",
        &[("check_size", Value::Pair([9.0, 7.0])), ("blend", Value::choice("multiply"))],
    );
    let mut g = Graph::on_layer(scene, layer);
    let blur = g.add("gaussian_blur", &[("radius", float(3.0))]);
    let turn = g.add("hue_saturation", &[("hue", float(60.0))]);
    g.chain(&[blur, turn]);
    (g, [blur, turn])
}

fn same(a: &Pixels, b: &Pixels) -> bool {
    a.rgba.iter().zip(&b.rgba).all(|(a, b)| (a - b).abs() < 1e-4)
}

#[test]
fn a_group_looks_like_what_is_in_it() {
    let (mut g, nodes) = with_blur_and_turn();
    let before = g.scene.light();
    let graph = g.graph;
    let picked: BTreeSet<_> = nodes.into();
    g.scene.edit(|e| e.make_group(graph, &picked, Name::own("Both"), &|_| 0.0));
    assert_eq!(g.scene.store.project().graph(graph).unwrap().nodes().len(), 3);
    assert!(same(&before, &g.scene.light()));
}

#[test]
fn muted_and_soloed_nodes_leave_the_others_as_they_are() {
    let (mut g, [blur, turn]) = with_blur_and_turn();
    let both = g.scene.light();
    let alone = g.seen_with(Look { solo: [blur].into(), shown: None, watched: None });
    g.scene.turn_off(Thing::Item(turn));
    let muted = g.scene.light();
    assert!(!same(&both, &muted));
    assert!(same(&alone, &muted));
}

#[test]
fn a_node_can_be_looked_at_by_itself() {
    let (mut g, [blur, turn]) = with_blur_and_turn();
    let user = Thing::Item(g.user);
    g.scene.set(user, "amount", float(0.0));
    let shown = Some((g.user, Spot::new(blur), ParamKey::new(OUT)));
    let seen = g.seen_with(Look { shown, ..Look::default() });
    g.scene.set(user, "amount", float(100.0));
    g.scene.turn_off(Thing::Item(turn));
    assert!(same(&seen, &g.scene.light()));
}

#[test]
fn single_nodes_are_seen_beside_the_picture_and_change_nothing_in_it() {
    let (mut g, [blur, turn]) = with_blur_and_turn();
    let before = g.scene.light();
    let node = |id, time: bool| WatchedNode { spot: Spot::new(id), out: ParamKey::new(OUT), picture: !time, time };
    let watched = Some(Watched { effect: g.user, nodes: vec![node(blur, false), node(turn, true)] });
    let after = g.seen_with(Look { watched, ..Look::default() });
    assert!(same(&before, &after));
    let seen = g.scene.renderer.seen_nodes().unwrap();
    let [small, timed] = seen.as_slice() else { panic!("{}", seen.len()) };
    let (size, rgba) = small.picture.as_ref().unwrap();
    assert_eq!(rgba.len(), (size[0] * size[1] * 4) as usize);
    assert!(rgba.iter().any(|n| *n > 0) && small.took.is_none());
    assert!(timed.picture.is_none() && timed.took.is_some());
}

#[test]
fn a_repeat_goes_round_with_a_picture() {
    let mut g = Graph::on([0.1, 0.1, 0.1, 1.0]);
    let graph = g.graph;
    let [first, last] = g.scene.edit(|e| e.add_repeat(graph, Flow::Picture, [0.0, 0.0]));
    let line = g.scene.store.project().graph(graph).unwrap().list(first)[0].key.clone();
    let add = g.add("math", &[("math_b", float(0.1))]);
    g.wire((g.start, OUT), (first, line.as_str()));
    g.wire((first, line.as_str()), (add, IN));
    g.wire((add, OUT), (last, line.as_str()));
    g.ends_with(last, line.as_str());
    gives(g.middle(), 0.4);
    g.scene.set(Thing::Item(first), "repeat_rounds", float(7.0));
    gives(g.middle(), 0.8);
    // The number of the round, from 0: 0.1 + 0 + 1 + 2.
    g.wire((first, ROUND), (add, "math_b"));
    g.scene.set(Thing::Item(first), "repeat_rounds", float(3.0));
    gives(g.middle(), 3.1);
    g.scene.set(Thing::Item(first), "repeat_rounds", float(0.0));
    gives(g.middle(), 0.1);
}

#[test]
fn another_layer_comes_in_through_an_input_also_when_it_is_hidden() {
    let mut scene = Scene::new();
    let other = scene.square(16.0, RED);
    let layer = scene.solid([0.0, 0.0, 0.0, 1.0]);
    let mut g = Graph::on_layer(scene, layer);
    let graph = g.graph;
    let key = g.scene.edit(|e| {
        e.layer(other)?.muted = true;
        e.add_input(graph, app_project::graph::GraphInput::picture(Name::own("Matte")))
    });
    g.wire((g.start, key.as_str()), (g.end, IN));
    // Nothing chosen yet: the layer stays as it is.
    near(g.middle(), [0.0, 0.0, 0.0, 1.0]);
    g.scene.set(Thing::Item(g.user), key.as_str(), Value::Ref(Some(Thing::Layer(other))));
    let pixels = g.scene.light();
    near(pixels.at(32, 16), [1.0, 0.0, 0.0, 1.0]);
    near(pixels.at(10, 16), [0.0; 4]);
}

#[test]
fn time_offset_shows_the_layer_at_another_moment() {
    let mut scene = Scene::new();
    let layer = scene.add(LayerKind::Solid);
    let color = app_project::Address::new(Thing::Layer(layer), "solid_color");
    scene.edit(|e| {
        e.set_key(&color, Frame(0), &Value::Color(RED))?;
        e.set_key(&color, Frame(10), &Value::Color([0.0, 0.0, 1.0, 1.0]))
    });
    let mut g = Graph::on_layer(scene, layer);
    let offset = g.add("time_offset", &[("time_offset", float(-10.0))]);
    g.chain(&[offset]);
    g.scene.frame = 10.0;
    near(g.middle(), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn what_is_kept_from_the_last_picture_is_not_shown_after_a_change() {
    let (mut g, [blur, turn]) = with_blur_and_turn();
    let first = g.scene.light();
    assert!(same(&first, &g.scene.light()));
    g.scene.set(Thing::Item(blur), "radius", float(9.0));
    assert!(!same(&first, &g.scene.light()));
    g.scene.set(Thing::Item(blur), "radius", float(3.0));
    g.scene.set(Thing::Item(turn), "hue", float(-60.0));
    assert!(!same(&first, &g.scene.light()));
    g.scene.set(Thing::Item(turn), "hue", float(60.0));
    assert!(same(&first, &g.scene.light()));
}

#[test]
fn the_longest_chain_is_drawn() {
    let work = || {
        let mut g = Graph::on([0.1, 0.1, 0.1, 1.0]);
        let graph = g.graph;
        let (start, end) = (g.start, g.end);
        g.scene.edit(|e| {
            let mut from = start;
            for _ in 0..250 {
                let node = e.add_node(graph, "math", [0.0, 0.0])?;
                e.item(node)?.params.get_mut("math_b").unwrap().base = float(0.004);
                e.link(graph, &Socket::new(from, OUT), &Socket::new(node, IN))?;
                from = node;
            }
            e.link(graph, &Socket::new(from, OUT), &Socket::new(end, IN))
        });
        let got = number(g.middle()[0]);
        assert!((got - 1.1).abs() < 0.05, "{got}");
    };
    std::thread::Builder::new().stack_size(app_render::STACK).spawn(work).unwrap().join().unwrap();
}
