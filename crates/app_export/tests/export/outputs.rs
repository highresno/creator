//! Films of an Output node: its own part and rate, and every file on its way.

use crate::common::{Scene, distance, export, heard, painted, span};
use app_export::ExportError;
use app_media::{PictureReader, SoundReader, look_into, to_rgba};
use app_project::graph::{FilmId, IN, OUT, Socket, kind};
use app_project::{Address, CompId, GraphId, ItemId, LayerKind, Name, Thing, Value};
use app_time::{Fps, Frame};

/// A comp wired to an Encode and an Output folder.
struct Wired {
    graph: GraphId,
    source: ItemId,
    encode: ItemId,
    output: ItemId,
}

impl Wired {
    fn new(scene: &mut Scene) -> Self {
        let comp = scene.comp;
        let made = scene.edit(|e| {
            let graph = e.new_file_graph(Name::own("Films"), Fps::FPS_25)?;
            let source = e.add_node(graph, kind::COMP, [0.0; 2])?;
            let encode = e.add_node(graph, kind::ENCODE, [300.0, 0.0])?;
            let output = e.add_node(graph, kind::FILE, [600.0, 0.0])?;
            e.link(graph, &Socket::new(source, OUT), &Socket::new(encode, IN))?;
            e.link(graph, &Socket::new(encode, OUT), &Socket::new(output, IN))?;
            Ok(Self { graph, source, encode, output })
        });
        let line = scene.store.project().graph(made.graph).unwrap().list(made.source)[0].key.clone();
        show(scene, made.source, line.as_str(), Thing::Comp(comp));
        made
    }

    fn film(&self, scene: &Scene) -> Option<FilmId> {
        scene.store.project().films(self.graph).into_iter().next()
    }
}

fn show(scene: &mut Scene, node: ItemId, key: &str, thing: Thing) {
    set(scene, node, key, Value::Ref(Some(thing)));
}

fn set(scene: &mut Scene, node: ItemId, key: &str, value: Value) {
    let at = Address::new(Thing::Item(node), key);
    scene.edit(|e| e.change_value(&at, Frame(0), &value, false));
}

#[test]
fn an_output_has_a_part_and_a_rate_of_its_own() {
    let mut scene = Scene::new(Fps::FPS_25, 60);
    scene.sound("a.wav", span(0, 60));
    let made = Wired::new(&mut scene);
    set(&mut scene, made.encode, "film_range", Value::choice("own"));
    set(&mut scene, made.encode, "range_first", Value::Number(10.0));
    set(&mut scene, made.encode, "range_last", Value::Number(19.0));
    set(&mut scene, made.encode, "film_rate", Value::choice("50"));
    let mut plan = scene.plan();
    plan.output = made.film(&scene);
    let path = export(plan.clone()).unwrap();
    let fps = Fps::new(50, 1).unwrap();
    assert_eq!(look_into(&path).unwrap().picture.unwrap().frames, 20);
    let mut reader = PictureReader::open_strict(&path, fps, 20).unwrap();
    for n in [0, 1, 7, 19] {
        let back = to_rgba(&reader.picture(Frame(n)).unwrap());
        assert!(distance(&back, &painted(10 + n / 2)) < 600.0, "frame {n}");
    }
    // The sound goes as fast as before: ten frames of 25, from the tenth.
    let mut reader = SoundReader::open(&path).unwrap();
    assert_eq!(reader.facts().moments, 10 * 1920);
    let mut sound = [0.0; 4];
    reader.read(0, &mut sound).unwrap();
    assert_eq!(sound, [heard(19_200), heard(19_200), heard(19_201), heard(19_201)]);

    (plan.sound, plan.replace) = (false, true);
    assert!(!look_into(&export(plan).unwrap()).unwrap().facts.has_sound);
}

#[test]
fn a_file_that_is_gone_is_found_in_every_comp_on_the_way() {
    let mut scene = Scene::new(Fps::FPS_25, 10);
    let made = Wired::new(&mut scene);
    let graph = made.graph;
    let other: CompId = scene.edit(|e| Ok(e.add_comp(Name::own("Other"), [64, 64], Fps::FPS_25, Frame(10))));
    let (lost, unused) = (scene.path("lost.wav"), scene.path("unused.wav"));
    let media = [scene.file(&lost), scene.file(&unused)];
    scene.layer(other, LayerKind::Audio { media: media[0] }, span(0, 10));
    let blend = scene.edit(|e| {
        let (more, blend) = (e.add_node(graph, kind::COMP, [0.0; 2])?, e.add_node(graph, "blend", [0.0; 2])?);
        // A node that leads nowhere is not looked at.
        let loose = e.add_node(graph, "image", [0.0; 2])?;
        let point = |id, key: &str| Address::new(Thing::Item(id), key);
        let line = e.project().graph(graph).unwrap().list(more)[0].key.clone();
        let comp = Value::Ref(Some(Thing::Comp(other)));
        e.change_value(&point(more, line.as_str()), Frame(0), &comp, false)?;
        e.change_value(&point(loose, "media"), Frame(0), &Value::Ref(Some(Thing::Media(media[1]))), false)?;
        e.link(graph, &Socket::new(made.source, OUT), &Socket::new(blend, "a"))?;
        e.link(graph, &Socket::new(more, OUT), &Socket::new(blend, "b"))?;
        Ok(blend)
    });
    let mut plan = scene.plan();
    plan.output = made.film(&scene);
    assert!(export(plan.clone()).is_ok(), "it is not wired yet");
    scene.edit(|e| e.link(graph, &Socket::new(blend, OUT), &Socket::new(made.encode, IN)));
    let plan = app_export::ExportPlan { replace: true, output: made.film(&scene), ..scene.plan() };
    assert_eq!(export(plan).unwrap_err(), ExportError::FilesMissing(vec![lost.display().to_string()]));
}

#[test]
fn an_output_without_a_comp_makes_nothing() {
    let mut scene = Scene::new(Fps::FPS_25, 10);
    let made = Wired::new(&mut scene);
    let mut plan = scene.plan();
    plan.output = made.film(&scene);
    assert!(plan.output.is_some());
    scene.edit(|e| e.unlink(made.graph, &Socket::new(made.output, IN)));
    plan.project = std::sync::Arc::clone(scene.store.project());
    assert_eq!(export(plan).unwrap_err(), ExportError::NoComp);
}
