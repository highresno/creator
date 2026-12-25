//! What comes into an Output node: comps, nodes between them, and another size.

use crate::scene::{SIZE, Scene};
use app_media::{FilmColor, RgbaImage};
use app_project::graph::{IN, OUT, Socket, kind};
use app_project::{Address, CompId, GraphId, ItemId, LayerId, LayerKind, Name, Span, Thing, Value};
use app_render::Shot;
use app_time::{Fps, Frame};

const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f64; 4] = [0.0, 1.0, 0.0, 1.0];

/// A graph with an Output, beside the comp of the scene.
struct Films {
    scene: Scene,
    graph: GraphId,
    film: ItemId,
}

impl Films {
    fn new() -> Self {
        let mut scene = Scene::new();
        let (graph, film) = scene.edit(|e| {
            let graph = e.new_file_graph(Name::own("Films"), Fps::FPS_25)?;
            Ok((graph, e.add_node(graph, kind::FILE, [400.0, 0.0])?))
        });
        Self { scene, graph, film }
    }

    fn node(&mut self, kind: &str) -> ItemId {
        let graph = self.graph;
        self.scene.edit(|e| e.add_node(graph, kind, [0.0; 2]))
    }

    fn comp(&mut self, comp: CompId) -> ItemId {
        let node = self.node(kind::COMP);
        self.set(node, "comp", Value::Ref(Some(Thing::Comp(comp))));
        node
    }

    fn set(&mut self, node: ItemId, key: &str, value: Value) {
        self.scene.set(Thing::Item(node), key, value);
    }

    fn wire(&mut self, from: ItemId, to: (ItemId, &str)) {
        let graph = self.graph;
        self.scene.edit(|e| e.link(graph, &Socket::new(from, OUT), &Socket::new(to.0, to.1)));
    }

    fn at(&mut self, frame: f64) -> RgbaImage {
        let project = self.scene.store.project().clone();
        let lead = project.film_facts(self.film).unwrap().lead;
        let shot = Shot { output: Some(self.film), ..Shot::new(lead, frame) };
        self.scene.renderer.deliver(&project, &shot, &self.scene.sources, (FilmColor::Rec709, true)).unwrap()
    }

    /// Another comp, all in one colour, that lasts ten frames.
    fn plain(&mut self, size: [u32; 2], color: [f64; 4]) -> (CompId, LayerId) {
        self.scene.edit(|e| {
            let comp = e.add_comp(Name::own("Other"), size, Fps::FPS_25, Frame(10));
            let track = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(10) };
            let layer = e.add_layer(comp, track, span, LayerKind::Solid, Name::Source)?;
            let set = |key| Address::new(Thing::Layer(layer), key);
            e.change_value(&set("solid_color"), Frame(0), &Value::Color(color), false)?;
            Ok((comp, layer))
        })
    }
}

fn texel(image: &RgbaImage, [x, y]: [u32; 2]) -> [u8; 4] {
    image.pixels[(y * image.size[0] + x) as usize].map(|n| (n >> 8) as u8)
}

#[test]
fn a_comp_right_into_an_output_is_the_comp() {
    let mut f = Films::new();
    f.scene.solid([0.2, 0.5, 0.8, 0.5]);
    let source = f.comp(f.scene.comp);
    f.wire(source, (f.film, IN));
    let project = f.scene.store.project().clone();
    let shot = f.scene.shot();
    let whole = f.scene.renderer.deliver(&project, &shot, &f.scene.sources, (FilmColor::Rec709, true)).unwrap();
    let film = f.at(0.0);
    assert_eq!((film.size, film.pixels), (SIZE, whole.pixels));
}

#[test]
fn two_comps_are_laid_over_each_other_and_the_shorter_one_ends() {
    let mut f = Films::new();
    f.scene.solid(RED);
    let (small, _) = f.plain([20, 10], GREEN);
    let (below, over, blend) = (f.comp(f.scene.comp), f.comp(small), f.node("blend"));
    f.wire(below, (blend, "a"));
    f.wire(over, (blend, "b"));
    f.wire(blend, (f.film, IN));
    let film = f.at(5.0);
    assert_eq!(film.size, SIZE);
    // In the middle, from 22, 11 to 42, 21.
    assert_eq!([[32, 16], [22, 11], [41, 20]].map(|at| texel(&film, at)), [[0, 255, 0, 255]; 3]);
    assert_eq!([[21, 16], [42, 16], [32, 10], [32, 21]].map(|at| texel(&film, at)), [[255, 0, 0, 255]; 4]);
    assert_eq!(texel(&f.at(10.0), [32, 16]), [255, 0, 0, 255], "it lasts ten frames");
}

#[test]
fn a_resize_fits_fills_and_stretches() {
    let mut f = Films::new();
    let (comp, _) = f.plain([40, 20], GREEN);
    let (source, resize) = (f.comp(comp), f.node(kind::RESIZE));
    f.wire(source, (resize, IN));
    f.wire(resize, (f.film, IN));
    f.set(resize, "canvas_size", Value::Pair([60.0, 60.0]));
    let (green, empty) = ([0, 255, 0, 255], [0; 4]);
    let film = f.at(0.0);
    assert_eq!(film.size, [60, 60]);
    // 60 x 30 in the middle.
    assert_eq!([[0, 15], [59, 44], [30, 30]].map(|at| texel(&film, at)), [green; 3]);
    assert_eq!([[30, 13], [30, 46]].map(|at| texel(&film, at)), [empty; 2]);
    for (how, corner, side) in [("fill", green, green), ("stretch", green, green), ("original", empty, empty)] {
        f.set(resize, "frame_fit", Value::choice(how));
        let film = f.at(0.0);
        assert_eq!((texel(&film, [0, 0]), texel(&film, [4, 30])), (corner, side), "{how}");
        assert_eq!(texel(&film, [30, 30]), green, "{how}");
    }
}

#[test]
fn an_output_of_another_size_shows_the_whole_comp_in_its_place() {
    let mut f = Films::new();
    let (comp, _) = f.plain([40, 20], GREEN);
    let source = f.comp(comp);
    f.wire(source, (f.film, IN));
    f.set(f.film, "film_size", Value::choice("own"));
    let (green, empty) = ([0, 255, 0, 255], [0; 4]);
    // The size, how, and the first and the last point with something in it.
    for (size, how, from, to) in [
        ([80, 40], "fit", [0, 0], [79, 39]),
        ([32, 16], "fit", [0, 0], [31, 15]),
        ([60, 60], "fit", [0, 15], [59, 44]),
        ([60, 60], "fill", [0, 0], [59, 59]),
        ([60, 60], "stretch", [0, 0], [59, 59]),
        ([60, 60], "original", [10, 20], [49, 39]),
    ] {
        f.set(f.film, "canvas_size", Value::Pair(size.map(f64::from)));
        f.set(f.film, "frame_fit", Value::choice(how));
        let film = f.at(0.0);
        assert_eq!(film.size, size);
        assert_eq!([from, to].map(|at| texel(&film, at)), [green; 2], "{size:?} {how}");
        let full = film.pixels.iter().filter(|p| p[3] != 0).count() as u32;
        assert_eq!(full, (to[0] + 1 - from[0]) * (to[1] + 1 - from[1]), "{size:?} {how}");
        if from != [0, 0] {
            assert_eq!(texel(&film, [0, 0]), empty, "{size:?} {how}");
        }
    }
}

#[test]
fn an_output_with_a_size_of_its_own_and_a_layer_that_becomes_larger_stays_sharp() {
    let mut f = Films::new();
    let layer = f.scene.solid(RED);
    // Its edge lies in the middle of the comp.
    f.scene.set(Thing::Layer(layer), "solid_size", Value::Pair([32.0, 32.0]));
    f.scene.set(Thing::Layer(layer), "anchor", Value::Pair([0.0, 0.0]));
    f.scene.set(Thing::Layer(layer), "position", Value::Pair([0.0, 0.0]));
    let source = f.comp(f.scene.comp);
    f.wire(source, (f.film, IN));
    f.set(f.film, "film_size", Value::choice("own"));
    f.set(f.film, "canvas_size", Value::Pair([256.0, 128.0]));
    let film = f.at(0.0);
    assert_eq!(film.size, [256, 128]);
    let row: Vec<u8> = (0..256).map(|x| texel(&film, [x, 64])[3]).collect();
    let soft = row.iter().filter(|a| !matches!(a, 0 | 255)).count();
    assert!(row.contains(&0) && row.contains(&255) && soft <= 1, "blown up it would be soft: {soft} texels are");
}
