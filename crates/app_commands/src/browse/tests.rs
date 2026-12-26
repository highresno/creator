use super::*;
use crate::App;
use app_project::Store;
use std::fs;
use std::time::{Duration, Instant};

const FILM: &str = "film.mov";

/// Only files the test has made itself are moved here.
fn folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for within in ["a", "b"] {
        fs::create_dir(folder.path().join(within)).unwrap();
    }
    fs::write(folder.path().join("a").join(FILM), "not really").unwrap();
    folder
}

fn wait(app: &mut App, there: impl Fn(&App) -> bool) -> Vec<(PathBuf, PathBuf)> {
    let (began, mut moves) = (Instant::now(), Vec::new());
    loop {
        moves.extend(app.look_after_browse());
        if there(app) {
            return moves;
        }
        assert!(began.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn read(app: &mut App) {
    wait(app, |a| !a.browse.is_moving_files() && a.browse.reader.state != State::Reading);
}

fn choosing(what: ChooseFor, folder: &Path, name: &str) -> App {
    let mut app = App::default();
    app.browse.choose(what, vec![folder.to_path_buf()], name.to_owned());
    read(&mut app);
    app
}

fn with_film(app: &mut App, path: &Path) {
    let facts =
        app_project::MediaFacts { kind: MediaKind::Video, size: [16, 9], fps: None, seconds: 1.0, has_sound: false };
    let about = app_project::FileAbout::default();
    let new = app_project::NewMedia { path: path.display().to_string(), facts, about, color_profile: None };
    let place = app.place();
    app.store.edit("file.import", place, |e| Ok::<_, app_project::EditError>(e.add_files(vec![new], None, 0))).unwrap();
}

fn film_of(store: &Store) -> PathBuf {
    store.project().media().next().map(|m| PathBuf::from(&m.path)).unwrap()
}

#[test]
fn it_opens_in_the_first_folder_that_is_there() {
    let folder = folder();
    let mut app = App::default();
    let (gone, there) = (folder.path().join("gone"), folder.path().join("a"));
    app.browse.choose(ChooseFor::OpenProject, vec![gone.clone(), there.clone()], String::new());
    wait(&mut app, |a| a.browse.reader.state == State::Done);
    assert_eq!(app.browse.open.as_ref().unwrap().folder(), there);
    app.browse.go(&gone);
    wait(&mut app, |a| matches!(a.browse.reader.state, State::Failed(_)));
    assert_eq!(why_nothing(&app.browse), Some(Trouble::Gone), "where he went himself he is told");
}

#[test]
fn enter_never_replaces_a_file() {
    let folder = folder();
    let mut app = choosing(ChooseFor::ExportPlace, &folder.path().join("a"), "FILM");
    assert_eq!(app.browse.name_state(), NameState::Taken, "whatever its letters");
    app.browse.accept(false);
    assert_eq!(app.browse.take_chosen(), None);
    // One that came just now, from another program.
    let late = folder.path().join("a/late.mov");
    fs::write(&late, "").unwrap();
    app.browse.open.as_mut().unwrap().name = "late.mov".to_owned();
    assert_eq!(app.browse.name_state(), NameState::Free);
    app.browse.accept(true);
    assert_eq!((app.browse.take_chosen(), app.browse.name_state()), (None, NameState::Taken));
    app.browse.accept(true);
    assert_eq!(app.browse.take_chosen(), Some((ChooseFor::ExportPlace, vec![late])));
    assert_eq!(app.browse.kept.last, [folder.path().join("a")]);
}

#[test]
fn names_windows_refuses_are_not_saved() {
    let folder = folder();
    let mut app = choosing(ChooseFor::SaveProjectAs, folder.path(), "");
    let mut state = |name: &str| {
        name.clone_into(&mut app.browse.open.as_mut().unwrap().name);
        (app.browse.name_state(), app.browse.can_accept())
    };
    assert_eq!(state("  "), (NameState::Nothing, false));
    assert_eq!(state("what?"), (NameState::Refused, false));
    assert_eq!(state("a/b"), (NameState::Refused, false));
    assert_eq!(state(".."), (NameState::Refused, false));
    assert_eq!(state("Café film 夏 v02"), (NameState::Free, true));
}

#[test]
fn a_moved_film_is_found_by_the_project_and_by_undo() {
    let folder = folder();
    let (from, to) = (folder.path().join("a").join(FILM), folder.path().join("b").join(FILM));
    let mut app = choosing(ChooseFor::Files(FilesFor::Import(None)), &folder.path().join("a"), "");
    with_film(&mut app, &from);
    app.pin_everywhere(&[folder.path().join("a")], true);
    app.move_files_to(vec![from.clone()], folder.path().join("b"));
    let moves = wait(&mut app, |a| !a.browse.is_moving_files());
    assert_eq!((moves, film_of(&app.store)), (vec![(from.clone(), to.clone())], to.clone()));
    app.store.undo();
    app.store.redo();
    assert_eq!(film_of(&app.store), to, "what he did before knows it too");
    assert!(app.browse.work.can_undo());
    app.undo_files();
    wait(&mut app, |a| !a.browse.is_moving_files());
    assert_eq!((film_of(&app.store), from.exists(), to.exists()), (from.clone(), true, false));
    // The folder itself, with him in it.
    read(&mut app);
    app.rename_file(&folder.path().join("a"), "Day 1");
    wait(&mut app, |a| !a.browse.is_moving_files());
    let there = folder.path().join("Day 1");
    assert_eq!(film_of(&app.store), there.join(FILM));
    assert_eq!(
        (app.browse.open.as_ref().unwrap().folder(), &app.browse.kept.pins),
        (there.as_path(), &vec![there.clone()])
    );
}

#[test]
fn a_new_name_keeps_the_ending_and_never_takes_that_of_another() {
    let folder = folder();
    let place = folder.path().join("a");
    fs::write(place.join("other.mov"), "").unwrap();
    let mut app = choosing(ChooseFor::Files(FilesFor::Import(None)), &place, "");
    for (typed, why) in [("Other", Trouble::Taken), ("a:b", Trouble::BadName)] {
        app.rename_file(&place.join(FILM), typed);
        let said = app.browse.work.said().cloned();
        assert!(matches!(said, Some(Said::Trouble(_, w)) if w == why), "{said:?}");
    }
    app.rename_file(&place.join(FILM), "boat.mov");
    wait(&mut app, |a| !a.browse.is_moving_files());
    assert_eq!(app.browse.work.said(), Some(&Said::Renamed("boat.mov".to_owned())));
    assert!(place.join("boat.mov").exists());
}

#[test]
fn what_the_project_uses_is_not_deleted_without_a_yes() {
    let folder = folder();
    let film = folder.path().join("a").join(FILM);
    let mut app = choosing(ChooseFor::Files(FilesFor::Import(None)), folder.path(), "");
    with_film(&mut app, &film);
    app.browse.pick(&folder.path().join("a"), Pick::Only);
    app.delete_picked_files();
    let asks = app.browse.open.as_ref().unwrap().asks.as_ref().map(|a| a.used);
    assert_eq!((asks, app.browse.is_moving_files(), film.exists()), (Some(1), false, true));
    // Nor is the project itself.
    let project = folder.path().join("b").join("film.create");
    fs::write(&project, "").unwrap();
    app.browse.project_file = Some(project.clone());
    app.browse.look_again();
    read(&mut app);
    app.browse.pick(&folder.path().join("b"), Pick::Only);
    app.delete_picked_files();
    let asks = app.browse.open.as_ref().unwrap().asks.as_ref().map(|a| (a.used, a.is_open));
    assert_eq!((asks, app.browse.is_moving_files(), project.exists()), (Some((0, true)), false, true));
}

#[test]
fn numbered_pictures_are_followed_when_all_of_them_go() {
    let folder = folder();
    let (a, b) = (folder.path().join("a"), folder.path().join("b"));
    let all: Vec<_> = (1..=3).map(|n| (a.join(format!("p_{n:03}.png")), b.join(format!("p_{n:03}.png")))).collect();
    all.iter().for_each(|(from, _)| fs::write(from, "").unwrap());
    let name = app_media::sequence_around(&all[0].0).unwrap();
    let there = work::place_of_media(&name.display().to_string(), &all);
    assert_eq!(there, Some(b.join(name.file_name().unwrap()).display().to_string()));
    assert_eq!(work::place_of_media(&name.display().to_string(), &all[..2]), None, "one of them is still there");
    fs::remove_file(&all[2].0).unwrap();
    assert!(work::place_of_media(&name.display().to_string(), &all[..2]).is_some(), "it was a hole");
}

#[test]
fn a_film_that_is_being_made_keeps_its_files() {
    let folder = folder();
    let film = folder.path().join("a").join(FILM);
    let mut app = choosing(ChooseFor::Files(FilesFor::Import(None)), folder.path(), "");
    with_film(&mut app, &film);
    app.export.progress = crate::ExportProgress::Waiting;
    let folder_of_it = folder.path().join("a");
    app.browse.pick(&folder_of_it, Pick::Only);
    let tries: [fn(&mut App, &Path); 3] = [
        |a, from| a.rename_file(from, "c"),
        |a, from| a.move_files_to(vec![from.to_path_buf()], from.with_file_name("b")),
        |a, _| a.delete_picked_files(),
    ];
    for touch in tries {
        touch(&mut app, &folder_of_it);
        assert!(!app.browse.is_moving_files() && film.exists());
        assert_eq!(app.browse.work.said(), Some(&Said::Trouble("a".to_owned(), Trouble::InFilm)));
    }
}
