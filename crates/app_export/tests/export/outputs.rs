//! Films of an Output node: its own part and rate, and every file on its way.

use crate::common::{Scene, distance, export, heard, painted, span};
use app_export::ExportError;
use app_media::{PictureReader, SoundReader, look_into, to_rgba};
use app_project::graph::{IN, OUT, Socket, kind};
use app_project::{Address, CompId, GraphId, ItemId, LayerKind, Name, Thing, Value};
use app_time::{Fps, Frame};

/// A comp wired to an Output.
fn wired(scene: &mut Scene) -> (GraphId, ItemId, ItemId) {
    let comp = scene.comp;
    let made = scene.edit(|e| {
        let graph = e.new_file_graph(Name::own("Films"), Fps::FPS_25)?;
        let (source, film) = (e.add_node(graph, kind::COMP, [0.0; 2])?, e.add_node(graph, kind::FILE, [300.0, 0.0])?);
        e.link(graph, &Socket::new(source, OUT), &Socket::new(film, IN))?;
        Ok((graph, source, film))
    });
    set(scene, made.1, "comp", Value::Ref(Some(Thing::Comp(comp))));
    made
}

fn set(scene: &mut Scene, node: ItemId, key: &str, value: Value) {
    let at = Address::new(Thing::Item(node), key);
    scene.edit(|e| e.change_value(&at, Frame(0), &value, false));
}

#[test]
fn an_output_has_a_part_and_a_rate_of_its_own() {
    let mut scene = Scene::new(Fps::FPS_25, 60);
    scene.sound("a.wav", span(0, 60));
    let (_, _, film) = wired(&mut scene);
    set(&mut scene, film, "film_range", Value::choice("own"));
    set(&mut scene, film, "range_first", Value::Number(10.0));
    set(&mut scene, film, "range_last", Value::Number(19.0));
    set(&mut scene, film, "film_rate", Value::choice("50"));
    let mut plan = scene.plan();
    plan.output = Some(film);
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
    let (graph, source, film) = wired(&mut scene);
    let other: CompId = scene.edit(|e| Ok(e.add_comp(Name::own("Other"), [64, 64], Fps::FPS_25, Frame(10))));
    let (lost, unused) = (scene.path("lost.wav"), scene.path("unused.wav"));
    let media = [scene.file(&lost), scene.file(&unused)];
    scene.layer(other, LayerKind::Audio { media: media[0] }, span(0, 10));
    let blend = scene.edit(|e| {
        let (more, blend) = (e.add_node(graph, kind::COMP, [0.0; 2])?, e.add_node(graph, "blend", [0.0; 2])?);
        // A node that leads nowhere is not looked at.
        let loose = e.add_node(graph, "image", [0.0; 2])?;
        let point = |id, key| Address::new(Thing::Item(id), key);
        e.change_value(&point(more, "comp"), Frame(0), &Value::Ref(Some(Thing::Comp(other))), false)?;
        e.change_value(&point(loose, "media"), Frame(0), &Value::Ref(Some(Thing::Media(media[1]))), false)?;
        e.link(graph, &Socket::new(source, OUT), &Socket::new(blend, "a"))?;
        e.link(graph, &Socket::new(more, OUT), &Socket::new(blend, "b"))?;
        Ok(blend)
    });
    let mut plan = scene.plan();
    plan.output = Some(film);
    assert!(export(plan.clone()).is_ok(), "it is not wired yet");
    scene.edit(|e| e.link(graph, &Socket::new(blend, OUT), &Socket::new(film, IN)));
    let plan = app_export::ExportPlan { replace: true, output: Some(film), ..scene.plan() };
    assert_eq!(export(plan).unwrap_err(), ExportError::FilesMissing(vec![lost.display().to_string()]));
}

#[test]
fn an_output_without_a_comp_makes_nothing() {
    let mut scene = Scene::new(Fps::FPS_25, 10);
    let (graph, _, film) = wired(&mut scene);
    scene.edit(|e| e.unlink(graph, &Socket::new(film, IN)));
    let mut plan = scene.plan();
    plan.output = Some(film);
    assert_eq!(export(plan).unwrap_err(), ExportError::NoComp);
}
