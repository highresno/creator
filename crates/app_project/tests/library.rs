//! Files, bins and smart bins in the project.

#![cfg(test)]

use app_project::{
    BinId, CompId, Edit, EditError, EntryKind, FileAbout, Filter, LayerId, LayerKind, MediaFacts, MediaId, MediaKind,
    Name, NewMedia, Place, Rule, ScenePass, SceneSource, Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};

fn file(path: &str, kind: MediaKind, size: [u32; 2]) -> NewMedia {
    let fps = (kind == MediaKind::Video).then_some(Fps::FPS_25);
    let facts = MediaFacts { kind, size, fps, seconds: 4.0, has_sound: kind != MediaKind::Image };
    NewMedia { path: path.to_owned(), facts, about: FileAbout::default(), color_profile: None }
}

fn edit<T>(store: &mut Store, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
    store.edit("test", Place::default(), change).unwrap()
}

fn import(store: &mut Store, path: &str, bin: Option<BinId>) -> MediaId {
    edit(store, |e| Ok(e.add_files(vec![file(path, MediaKind::Video, [1920, 1080])], bin, 7)))[0]
}

fn comp_with(store: &mut Store, media: MediaId) -> (CompId, LayerId) {
    edit(store, |e| {
        let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(100));
        let track = e.comp(comp)?.tracks[0].id;
        let span = Span { start: Frame(0), end: Frame(50) };
        Ok((comp, e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?))
    })
}

#[test]
fn a_file_is_called_what_it_is_called_on_the_disk() {
    let mut store = Store::default();
    for (path, name) in [("D:\\Clips\\A001 day.mov", "A001 day.mov"), ("/home/x/b.png", "b.png")] {
        let id = import(&mut store, path, None);
        assert_eq!(store.project().media_item(id).unwrap().name, Name::Own(name.into()));
    }
}

#[test]
fn only_the_bin_itself_goes_and_what_lay_in_it_moves_up() {
    let mut store = Store::default();
    let (outer, middle, inner) = edit(&mut store, |e| {
        let outer = e.add_bin(None);
        let middle = e.add_bin(Some(outer));
        Ok((outer, middle, e.add_bin(Some(middle))))
    });
    let deep = import(&mut store, "a.mov", Some(inner));
    let smart = edit(&mut store, |e| {
        Ok(e.add_smart_bin(Rule { words: String::new(), filters: vec![Filter::Bin(inner), Filter::Bin(outer)] }))
    });
    edit(&mut store, |e| e.remove(&[Thing::Bin(middle)], Frame(0)));
    let bin_of = |s: &Store| s.project().media_item(deep).unwrap().filing.bin;
    assert_eq!(bin_of(&store), Some(inner), "a file stays in the bin it lies in");
    let parents = |s: &Store| s.project().bins().map(|b| (b.id, b.parent)).collect::<Vec<_>>();
    assert_eq!(parents(&store), [(outer, None), (inner, Some(outer))], "and that one moves up");
    let filters = |s: &Store| s.project().smart_bin(smart).unwrap().rule.filters.clone();
    assert_eq!(filters(&store), [Filter::Bin(inner), Filter::Bin(outer)]);
    edit(&mut store, |e| e.remove(&[Thing::Bin(inner)], Frame(0)));
    assert_eq!((bin_of(&store), filters(&store)), (Some(outer), vec![Filter::Bin(outer), Filter::Bin(outer)]));
    edit(&mut store, |e| e.remove(&[Thing::Bin(outer)], Frame(0)));
    assert_eq!((bin_of(&store), filters(&store)), (None, vec![Filter::NoBin, Filter::NoBin]));
    (0..3).for_each(|_| _ = store.undo());
    assert_eq!((bin_of(&store), store.project().bins().count()), (Some(inner), 3));
}

#[test]
fn several_bins_at_once_also_when_one_lies_in_the_other() {
    let mut store = Store::default();
    let (outer, inner) = edit(&mut store, |e| {
        let outer = e.add_bin(None);
        Ok((outer, e.add_bin(Some(outer))))
    });
    let deepest = edit(&mut store, |e| Ok(e.add_bin(Some(inner))));
    edit(&mut store, |e| e.remove(&[Thing::Bin(outer), Thing::Bin(inner)], Frame(0)));
    let left: Vec<_> = store.project().bins().map(|b| (b.id, b.parent)).collect();
    assert_eq!(left, [(deepest, None)], "past both that went");
}

#[test]
fn a_bin_can_not_lie_in_itself() {
    let mut store = Store::default();
    let (outer, inner) = edit(&mut store, |e| {
        let outer = e.add_bin(None);
        Ok((outer, e.add_bin(Some(outer))))
    });
    for parent in [outer, inner] {
        assert!(store.edit("test", Place::default(), |e| e.move_bin(outer, Some(parent))).is_err());
    }
    edit(&mut store, |e| e.move_bin(inner, None));
    edit(&mut store, |e| e.move_bin(outer, Some(inner)));
    let path: Vec<_> = store.project().bin_path(outer).iter().map(|b| b.id).collect();
    assert_eq!(path, [inner, outer]);
}

#[test]
fn a_file_that_goes_takes_its_layers_along_in_one_step() {
    let mut store = Store::default();
    let media = import(&mut store, "a.mov", None);
    let (comp, layer) = comp_with(&mut store, media);
    assert!(store.edit("test", Place::default(), |e| e.remove(&[Thing::Media(media)], Frame(0))).is_err());
    assert_eq!(store.project().layers_showing(&[Thing::Media(media)]), [layer]);
    edit(&mut store, |e| e.remove_with_layers(&[Thing::Media(media)], Frame(0)));
    assert!(store.project().media_item(media).is_none() && store.project().layer(layer).is_none());
    store.undo();
    assert!(store.project().media_item(media).is_some() && store.project().layer(layer).is_some());
    // The comp and the file at once: the layer goes with the comp it is in.
    edit(&mut store, |e| e.remove_with_layers(&[Thing::Media(media), Thing::Comp(comp)], Frame(0)));
    assert_eq!((store.project().media().count(), store.project().comps().count()), (0, 0));
}

#[test]
fn a_found_file_keeps_its_name_and_a_new_one_does_not() {
    let mut store = Store::default();
    let media = import(&mut store, "a.mov", None);
    edit(&mut store, |e| {
        e.color(media)?.picked = Some("slog3_sgamut3cine".into());
        e.rename(Thing::Media(media), "Sunset")
    });
    let (_, layer) = comp_with(&mut store, media);
    let moved = || file("E:/new/a.mov", MediaKind::Video, [1920, 1080]);
    edit(&mut store, |e| e.change_file(media, moved(), true));
    let item = store.project().media_item(media).unwrap().clone();
    let kept = Name::Renamed { text: "Sunset".into(), first: Name::own("a.mov").into() };
    assert_eq!((&item.name, item.path.as_str()), (&kept, "E:/new/a.mov"));
    assert_eq!(item.color().0.code, "slog3_sgamut3cine");

    edit(&mut store, |e| e.change_file(media, file("still.png", MediaKind::Image, [960, 2160]), false));
    let item = store.project().media_item(media).unwrap().clone();
    assert_eq!((item.name.clone(), item.color().0.code), (Name::own("still.png"), "srgb"));
    let layer = store.project().layer(layer).unwrap();
    assert_eq!(layer.kind, LayerKind::Image { media }, "the layer shows a picture now, not a film");
    let anchor = &layer.params.get("anchor").unwrap().base;
    assert_eq!(anchor, &Value::Pair([480.0, 1080.0]), "the anchor is on the same spot of the picture");
    assert!(layer.params.get("volume").is_none(), "a picture has no sound");
}

#[test]
fn a_smart_bin_is_called_what_it_looks_for_until_it_gets_a_name() {
    let mut store = Store::default();
    let rule = Rule { words: "sea".into(), filters: vec![Filter::Kind(EntryKind::Image)] };
    let id = edit(&mut store, |e| Ok(e.add_smart_bin(rule)));
    let name = |s: &Store| s.project().smart_bin(id).unwrap().name.clone();
    assert_eq!(name(&store), Name::Source);
    edit(&mut store, |e| e.rename(Thing::SmartBin(id), "Sea"));
    assert_eq!(name(&store), Name::own("Sea"));
    edit(&mut store, |e| e.rename(Thing::SmartBin(id), " "));
    assert_eq!(name(&store), Name::Source);
}

#[test]
fn a_scene_is_media_with_a_name_and_a_place_to_begin() {
    let mut store = Store::default();
    let source = SceneSource { scene: "Shot".into(), camera: None, pass: ScenePass::Depth, first: 1001 };
    let new = file("D:/3d/shot.blend", MediaKind::Video, [1920, 1080]);
    let made = store.edit("media.import", Place::default(), |e| Ok(e.add_scenes(vec![(new, source.clone())], None, 7)));
    let item = store.project().media_item(made.unwrap()[0]).unwrap().clone();
    assert_eq!((item.name.clone(), item.scene.clone(), item.filing.added), (Name::own("Shot"), Some(source), 7));
    // Before its first picture there is nothing, after its last one it stands still.
    let fps = item.facts.fps.unwrap();
    let last = fps.frame_at(item.facts.seconds).0 - 1;
    assert_eq!(item.frame_at(-0.01), None);
    assert_eq!(item.frame_at(0.0), Some(Frame(0)));
    assert_eq!(item.frame_at(1000.0), Some(Frame(last)));
}
