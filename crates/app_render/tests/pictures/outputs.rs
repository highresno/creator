//! The picture of a film: comps, nodes between them, and another size.

use crate::scene::{SIZE, Scene};
use app_media::{FilmColor, RgbaImage};
use app_project::graph::{IN, OUT, Socket, kind};
use app_project::{Address, CompId, GraphId, ItemId, LayerId, LayerKind, Name, Span, Thing, Value};
use app_render::Shot;
use app_time::{Fps, Frame};

const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f64; 4] = [0.0, 1.0, 0.0, 1.0];

/// A graph with an Encode that goes to an Output folder, beside the comp of the scene. `film` = the Encode.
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
            let film = e.add_node(graph, kind::ENCODE, [400.0, 0.0])?;
            let folder = e.add_node(graph, kind::FILE, [600.0, 0.0])?;
            e.link(graph, &Socket::new(film, OUT), &Socket::new(folder, IN))?;
            Ok((graph, film))
        });
        Self { scene, graph, film }
    }

    fn node(&mut self, kind: &str) -> ItemId {
        let graph = self.graph;
        self.scene.edit(|e| e.add_node(graph, kind, [0.0; 2]))
    }

    fn comp(&mut self, comp: CompId) -> ItemId {
        let node = self.node(kind::COMP);
        let line = self.scene.store.project().graph(self.graph).unwrap().list(node)[0].key.clone();
        self.set(node, line.as_str(), Value::Ref(Some(Thing::Comp(comp))));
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
        let film = project.films(self.graph).remove(0);
        let lead = project.film_facts(&film).unwrap().lead.comp().unwrap();
        let shot = Shot { output: Some(film), ..Shot::new(lead, frame) };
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
fn a_comp_that_is_only_packed_is_the_comp() {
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
fn a_resize_has_the_whole_comp_in_its_place() {
    let mut f = Films::new();
    let (comp, _) = f.plain([40, 20], GREEN);
    let (source, resize) = (f.comp(comp), f.node(kind::RESIZE));
    f.wire(source, (resize, IN));
    f.wire(resize, (f.film, IN));
    // The size, how, and the first and the last point with something in it.
    for (size, how, from, to) in [
        ([80, 40], "fit", [0, 0], [79, 39]),
        ([32, 16], "fit", [0, 0], [31, 15]),
        ([60, 60], "fit", [0, 15], [59, 44]),
        ([60, 60], "original", [10, 20], [49, 39]),
    ] {
        f.set(resize, "canvas_size", Value::Pair(size.map(f64::from)));
        f.set(resize, "frame_fit", Value::choice(how));
        let film = f.at(0.0);
        assert_eq!(film.size, size);
        assert_eq!([from, to].map(|at| texel(&film, at)), [[0, 255, 0, 255]; 2], "{size:?} {how}");
        let full = film.pixels.iter().filter(|p| p[3] != 0).count() as u32;
        assert_eq!(full, (to[0] + 1 - from[0]) * (to[1] + 1 - from[1]), "{size:?} {how}");
    }
}

/// The green comp lies over the red one, from 22, 11 to 42, 21.
#[test]
fn a_crop_is_what_lies_in_its_frame_and_can_be_resized() {
    let mut f = Films::new();
    f.scene.solid(RED);
    let (small, _) = f.plain([20, 10], GREEN);
    let (below, over, blend) = (f.comp(f.scene.comp), f.comp(small), f.node("blend"));
    let (crop, name) = (f.node(kind::CROP), f.node(kind::NAME));
    for (from, to) in
        [(below, (blend, "a")), (over, (blend, "b")), (blend, (crop, IN)), (crop, (name, IN)), (name, (f.film, IN))]
    {
        f.wire(from, to);
    }
    f.set(crop, "crop_shape", Value::choice("own"));
    f.set(crop, "canvas_size", Value::Pair([20.0, 32.0]));
    f.set(crop, "crop_at", Value::Pair([100.0, 50.0]));
    let (red, green) = ([255, 0, 0, 255], [0, 255, 0, 255]);
    let film = f.at(0.0);
    assert_eq!(film.size, [20, 32]);
    // The frame goes from 44 to 64, and sees only the red.
    assert!(film.pixels.iter().all(|p| p.map(|n| (n >> 8) as u8) == red));
    f.set(crop, "crop_at", Value::Pair([0.0, 50.0]));
    let film = f.at(0.0);
    assert_eq!([[10, 16], [19, 16]].map(|at| texel(&film, at)), [red; 2]);
    f.set(crop, "crop_at", Value::Pair([50.0, 0.0]));
    let film = f.at(0.0);
    assert_eq!([[0, 11], [19, 20], [0, 10], [19, 21]].map(|at| texel(&film, at)), [green, green, red, red]);
    let resize = f.node(kind::RESIZE);
    f.wire(name, (resize, IN));
    f.wire(resize, (f.film, IN));
    f.set(resize, "canvas_size", Value::Pair([40.0, 64.0]));
    let film = f.at(0.0);
    assert_eq!(film.size, [40, 64]);
    assert_eq!([[1, 23], [38, 40], [20, 19], [20, 44]].map(|at| texel(&film, at)), [green, green, red, red]);
}

#[test]
fn a_small_film_has_only_even_sizes() {
    let mut f = Films::new();
    let (comp, _) = f.plain([41, 21], GREEN);
    let source = f.comp(comp);
    f.wire(source, (f.film, IN));
    assert_eq!(f.at(0.0).size, [41, 21]);
    f.set(f.film, "film_kind", Value::choice("hevc"));
    let film = f.at(0.0);
    assert_eq!(film.size, [40, 20]);
    assert!(film.pixels.iter().all(|p| p.map(|n| (n >> 8) as u8) == [0, 255, 0, 255]), "and nothing is blurred");
}

/// A file in the list of a Media node is made into a comp first, and that comp can be shown like any other.
#[test]
fn a_file_becomes_a_comp_of_its_own() {
    let mut f = Films::new();
    let facts = app_project::MediaFacts {
        kind: app_project::MediaKind::Video,
        size: [48, 24],
        fps: Some(Fps::FPS_25),
        seconds: 2.0,
        has_sound: false,
    };
    let media = f.scene.edit(|e| Ok(e.add_media("a", "gone.mov", facts)));
    let source = f.node(kind::MEDIA);
    let line = f.scene.store.project().graph(f.graph).unwrap().list(source)[0].key.clone();
    f.set(source, line.as_str(), Value::Ref(Some(Thing::Media(media))));
    f.wire(source, (f.film, IN));
    let project = std::sync::Arc::new(f.scene.store.project().with_files_as_comps().unwrap());
    let film = project.films(f.graph).remove(0);
    let facts = project.film_facts(&film).unwrap();
    assert_eq!((facts.size, facts.timing().frames()), ([48, 24], 50));
    let shot = Shot { output: Some(film), ..Shot::new(facts.lead.comp().unwrap(), 0.0) };
    let image = f.scene.renderer.deliver(&project, &shot, &f.scene.sources, (FilmColor::Rec709, true));
    assert!(image.is_ok_and(|i| i.size == [48, 24]), "there is no such file, but there is a film");
}

#[test]
fn a_layer_that_becomes_larger_stays_sharp() {
    let mut f = Films::new();
    let layer = f.scene.solid(RED);
    // Its edge lies in the middle of the comp.
    f.scene.set(Thing::Layer(layer), "solid_size", Value::Pair([32.0, 32.0]));
    f.scene.set(Thing::Layer(layer), "anchor", Value::Pair([0.0, 0.0]));
    f.scene.set(Thing::Layer(layer), "position", Value::Pair([0.0, 0.0]));
    let (source, resize) = (f.comp(f.scene.comp), f.node(kind::RESIZE));
    f.wire(source, (resize, IN));
    f.wire(resize, (f.film, IN));
    f.set(resize, "canvas_size", Value::Pair([256.0, 128.0]));
    let film = f.at(0.0);
    assert_eq!(film.size, [256, 128]);
    let row: Vec<u8> = (0..256).map(|x| texel(&film, [x, 64])[3]).collect();
    let soft = row.iter().filter(|a| !matches!(a, 0 | 255)).count();
    assert!(row.contains(&0) && row.contains(&255) && soft <= 1, "blown up it would be soft: {soft} texels are");
}
