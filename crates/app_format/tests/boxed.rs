//! A project file with more in it than the project.

#![cfg(test)]

use app_format::{Piece, Source, bytes_of, has_all, is_boxed, names_in, open, pieces_in, save, save_with, write};
use app_project::{Name, Place, Store};
use app_time::{Fps, Frame};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn project() -> Store {
    let mut store = Store::default();
    let comp = store.edit("comp", Place::default(), |e| {
        Ok(e.add_comp(Name::own("Main \u{e5}"), [1920, 1080], Fps::FPS_25, Frame(100)))
    });
    comp.unwrap();
    store
}

fn inside(file: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let read = pieces_in(file, |name, from| {
        let mut bytes = Vec::new();
        from.read_to_end(&mut bytes)?;
        out.insert(name.to_owned(), bytes);
        Ok(())
    });
    read.unwrap();
    out
}

#[test]
fn what_goes_along_is_there_again_and_the_text_can_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let [one, two, file, next] = ["1", "2", "film.create", "next.create"].map(|name| folder.path().join(name));
    fs::write(&one, "the first").unwrap();
    let store = project();
    let pieces = [
        Piece { name: "along/about".to_owned(), from: Source::Bytes(b"about".to_vec()) },
        Piece { name: "along/1".to_owned(), from: Source::File(one.clone()) },
        Piece { name: "along/2".to_owned(), from: Source::File(two.clone()) },
    ];
    save_with(store.project(), &pieces, None, &file).unwrap();
    assert!(open(&file).unwrap().store.project().same_content(store.project()));
    let text = write(store.project()).unwrap();
    assert_eq!(bytes_of(&file).unwrap(), text.as_bytes());
    let raw = fs::read(&file).unwrap();
    assert!(raw.windows(text.len()).any(|part| part == text.as_bytes()), "it is not packed");
    assert_eq!(Vec::from_iter(inside(&file).into_keys()), ["along/1", "along/about"], "what is not there is left out");
    assert!(has_all(&file, &pieces));
    fs::write(&two, "the second").unwrap();
    assert!(!has_all(&file, &pieces), "there is more now");
    // What the app does not have any more is taken from the file it was in.
    fs::remove_file(&one).unwrap();
    save_with(store.project(), &pieces, Some(&file), &next).unwrap();
    save_with(store.project(), &pieces, Some(&file), &file).unwrap();
    for file in [&file, &next] {
        assert_eq!(inside(file)["along/1"], b"the first");
        assert_eq!(inside(file)["along/2"], b"the second");
    }
}

#[test]
fn a_project_with_nothing_to_bring_along_is_only_text() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("film.create");
    let store = project();
    save(store.project(), &file).unwrap();
    let before = fs::read(&file).unwrap();
    save_with(store.project(), &[], Some(&file), &file).unwrap();
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(!is_boxed(&file) && inside(&file).is_empty());
}

#[test]
fn a_box_that_is_cut_off_still_has_the_project_when_its_text_is_whole() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("film.create");
    let piece = Piece { name: "along/1".to_owned(), from: Source::Bytes(vec![7; 5000]) };
    let store = project();
    save_with(store.project(), &[piece], None, &file).unwrap();
    let whole = fs::read(&file).unwrap();
    let text = write(store.project()).unwrap().len();
    for length in [0, 3, 4, 40, text / 2] {
        fs::write(&file, &whole[..length]).unwrap();
        assert!(open(&file).is_err(), "{length}");
        assert_eq!(bytes_of(&file).unwrap().len(), length);
    }
    for length in [text + 200, whole.len() / 2, whole.len() - 1] {
        fs::write(&file, &whole[..length]).unwrap();
        assert!(open(&file).unwrap().store.project().same_content(store.project()), "{length}");
        assert!(names_in(&file).is_empty());
    }
}
