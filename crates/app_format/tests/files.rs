//! What is saved comes back, old files keep opening, and a damaged file never brings the app down.

#![cfg(test)]

use app_format::{Autosave, FORMAT, FileError, open, read, save, write};
use app_project::{Address, Driver, LayerKind, MediaKind, Name, Owner, Place, Span, Store, Value};
use app_time::{Fps, Frame};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// One of everything the format knows. Add to it when the format learns something new.
fn everything() -> Store {
    let mut store = Store::default();
    store
        .edit("setup", Place::default(), |e| {
            let span = Span { start: Frame(0), end: Frame(100) };
            let inner = e.add_comp(Name::own("Inner"), [640, 360], Fps::new(24000, 1001).unwrap(), Frame(48));
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250));
            let low = e.comp(comp)?.tracks[0].id;
            let high = e.add_track(comp, Some(low))?;
            let clip = e.add_media(MediaKind::Video, "A001", "D:/clips/A001.mov");
            let solid = e.add_layer(comp, low, span, LayerKind::Solid, Name::next("solid", std::iter::empty()))?;
            let video = e.add_layer(comp, high, span, LayerKind::Video { media: clip }, Name::Source)?;
            let nested = e.add_layer(
                comp,
                high,
                Span { start: Frame(100), end: Frame(120) },
                LayerKind::Comp { comp: inner },
                Name::own("Mine"),
            )?;
            e.layer(comp, video)?.parent = Some(solid);
            e.layer(comp, nested)?.source_start = 0.5;
            let at = |layer, param| Address::new(Owner::Layer { comp, layer }, param);
            e.add_key(&at(solid, "position"), Frame(0))?;
            e.change_value(&at(solid, "position"), Frame(50), &Value::Pair([0.1, -3.5]), false)?;
            let follow = Driver { component: Some(1), source: at(solid, "position"), source_component: Some(0) };
            e.add_driver(&at(video, "scale"), follow)?;
            e.add_effect(comp, solid, "gaussian_blur")?;
            e.comp(comp)?.tracks[0].color = Some("violet".into());
            Ok(())
        })
        .unwrap();
    store
}

#[test]
fn what_is_saved_comes_back() {
    let store = everything();
    let text = write(store.project()).unwrap();
    let back = read(&text).unwrap();
    assert_eq!(back.store.project(), store.project());
    assert_eq!(write(back.store.project()).unwrap(), text, "saving twice gives the same file");
}

/// The files in `tests/files` are never changed or removed: they are what Magnus has on his disk.
/// `CREATE_TEST_FILES=1 cargo test -p app_format` writes the one for a new `FORMAT`, when it is not there yet.
#[test]
fn files_from_every_format_still_open() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files");
    let newest = folder.join(format!("format-{FORMAT}.create"));
    if !newest.exists() && std::env::var_os("CREATE_TEST_FILES").is_some() {
        fs::write(&newest, write(everything().project()).unwrap()).unwrap();
    }
    for format in 1..=FORMAT {
        let file = folder.join(format!("format-{format}.create"));
        let opened = open(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert_eq!(opened.format, format);
        assert!(opened.store.project().comps().count() >= 2);
    }
    // The newest one must read as exactly the same project: a renamed field would otherwise be lost without a sound.
    assert_eq!(
        open(&newest).unwrap().store.project(),
        everything().project(),
        "the file format changed: raise FORMAT and add a step in upgrade.rs"
    );
}

#[test]
fn damaged_files_give_an_error() {
    let good = write(everything().project()).unwrap();
    for cut in (0..good.len()).step_by(97) {
        assert!(read(&good[..cut]).is_err());
    }
    for (from, to) in [("1920", "0"), ("\"normal\"", "\"nope\""), ("250", "-1")] {
        let bad = good.replace(from, to);
        assert_ne!(bad, good);
        assert!(matches!(read(&bad), Err(FileError::Broken(_))), "{from} -> {to}");
    }
    let newer = good.replacen(&format!("\"format\": {FORMAT}"), "\"format\": 999", 1);
    assert!(matches!(read(&newer), Err(FileError::TooNew { format: 999 })));
}

#[test]
fn saving_replaces_the_file_as_a_whole() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("film.create");
    save(Store::default().project(), &path).unwrap();
    save(everything().project(), &path).unwrap();
    assert_eq!(open(&path).unwrap().store.project(), everything().project());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1, "nothing is left lying beside it");
}

#[test]
fn a_crash_leaves_the_work_and_a_normal_close_does_not() {
    let folder = tempfile::tempdir().unwrap();
    let store = everything();
    let mut autosave = Autosave::start(folder.path(), 7, &Store::default()).unwrap();
    let start = Instant::now();
    assert!(autosave.due(&store, start).is_none(), "not on every change");
    let project = autosave.due(&store, start + Duration::from_secs(6)).unwrap();
    Autosave::write(autosave.file(), &project).unwrap();
    assert!(autosave.due(&store, start + Duration::from_secs(60)).is_none(), "nothing new to write");

    assert!(Autosave::left_behind(folder.path(), |id| id == 7).is_empty(), "that app is still running");
    let found = Autosave::left_behind(folder.path(), |_| false);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].project.as_ref().unwrap().store.project(), store.project());

    autosave.finish().unwrap();
    assert!(Autosave::left_behind(folder.path(), |_| false).is_empty());
}

#[test]
fn a_value_that_came_later_gets_its_default() {
    let mut file: serde_json::Value = serde_json::from_str(&write(everything().project()).unwrap()).unwrap();
    let mut gone = 0;
    for comp in file["project"]["comps"].as_object_mut().unwrap().values_mut() {
        for layer in comp["layers"].as_object_mut().unwrap().values_mut() {
            gone += usize::from(layer["params"].as_object_mut().unwrap().remove("opacity").is_some());
        }
    }
    assert_eq!(gone, 3);
    assert_eq!(read(&file.to_string()).unwrap().store.project(), everything().project());
}
