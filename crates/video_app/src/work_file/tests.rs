use super::*;
use app_project::{Name, Place};
use app_time::{Fps, Frame};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("video_app_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn add_comp(store: &mut Store) {
    let name = Name::Word("test".into());
    store.edit("test", Place::default(), |e| Ok(e.add_comp(name, [10, 10], Fps::FPS_25, Frame(5)))).unwrap();
}

#[test]
fn work_is_there_again_the_next_time() {
    let folder = folder("again");
    let (mut file, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    file.close(&store);
    let (_, store) = WorkFile::open(&folder);
    assert_eq!(store.project().comps().count(), 1);
}

#[test]
fn work_found_after_a_crash_survives_another_one() {
    let folder = folder("two_crashes");
    let (mut file, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    let work = file.autosave.as_mut().unwrap();
    assert!(work.due(&store, About::default, Instant::now()).is_none());
    let later = Instant::now() + std::time::Duration::from_secs(9);
    work.due(&store, About::default, later).unwrap().write().unwrap();
    file.is_started();
    // The lock goes, the file stays: that is a crash.
    drop(file);
    for _ in 0..2 {
        let (file, store) = WorkFile::open(&folder);
        assert_eq!(store.project().comps().count(), 1);
        drop(file);
    }
    // Twice on the way up is enough: it may be the project that stops the app.
    let (mut file, store) = WorkFile::open(&folder);
    assert_eq!((store.project().comps().count(), &file.news[..]), (0, &["message.opened_empty"][..]));
    let kept = fs::read_dir(folder.join("recovered")).unwrap().filter_map(|e| Some(e.ok()?.path()));
    assert!(kept.map(|f| comps(&f)).max() == Some(1), "his work is kept");
    file.close(&store);
    assert!(!folder.join(kept_files::STARTING).exists());
}

#[test]
fn a_saved_project_is_still_looked_after() {
    let folder = folder("stay");
    let (mut file, mut store) = WorkFile::open(&folder);
    file.save(&store).unwrap();
    assert_eq!(file.keep(&store), None);
    add_comp(&mut store);
    assert!(file.keep(&store).is_some(), "it asks to be asked again");
}

#[test]
fn he_is_told_when_his_work_can_not_be_saved_and_it_is_tried_again() {
    let folder = folder("full");
    let (mut file, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    // A file where the folder should be: nothing can be written there, as on a full disk.
    file.stop().unwrap();
    let place = folder.join("autosave");
    fs::remove_dir_all(&place).unwrap();
    fs::write(&place, "").unwrap();
    file.start(&store);
    assert!(file.is_failing, "it stands there as long as it is so");
    assert!(file.keep(&store).is_some(), "it asks to be asked again");
    fs::remove_file(&place).unwrap();
    file.tried = Instant::now().checked_sub(TRY_AGAIN * 2).unwrap();
    assert!(file.keep(&store).is_some());
    assert!(!file.is_failing);
    assert!(file.autosave.as_ref().unwrap().is_behind(&store), "what he did meanwhile is written too");
}

#[test]
fn he_is_told_when_the_work_of_a_crash_can_not_be_read() {
    let folder = folder("crash_unreadable");
    fs::create_dir_all(folder.join("autosave")).unwrap();
    fs::write(folder.join("autosave").join(format!("work-1.{EXTENSION}")), "half a proj").unwrap();
    let (file, _) = WorkFile::open(&folder);
    assert_eq!(file.news, ["message.last_unreadable"]);
    assert_eq!(fs::read_dir(folder.join("recovered")).unwrap().count(), 1);
}

#[test]
fn a_copy_of_the_folder_never_writes_in_his_file() {
    let folder = folder("copy");
    let (mut work, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    work.save_as(store.project(), &folder.join("film")).unwrap();
    work.close(&store);
    take_work_along(&folder, &folder);
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (None, 1));
}

#[test]
fn a_copy_begins_with_what_he_has_open_now() {
    let (his, copy) = (folder("open_now"), folder("open_now_copy"));
    let (mut work, mut store) = WorkFile::open(&his);
    add_comp(&mut store);
    work.save_as(store.project(), &his.join("film")).unwrap();
    add_comp(&mut store);
    work.number += 1;
    let about = About { work_on: work.file.clone(), number: work.number, ..About::default() };
    work.autosave.as_mut().unwrap().now(&store, || about).write().unwrap();
    for file in ["film_begun", "view.saving"] {
        fs::write(his.join(file), "").unwrap();
    }
    crate::begin_with_a_copy(&copy, &his).unwrap();
    assert!(!copy.join("film_begun").exists() && !copy.join("view.saving").exists());
    let (other, mut store) = WorkFile::open(&copy);
    assert_eq!((other.file(), store.project().comps().count()), (None, 2));
    drop(other);

    // It is only copied the first time.
    add_comp(&mut store);
    crate::begin_with_a_copy(&copy, &his).unwrap();
    assert_eq!(WorkFile::open(&copy).1.project().comps().count(), 2);
}

#[test]
fn a_quick_build_never_writes_in_his_file() {
    let folder = folder("only_copies");
    let (mut work, mut store) = WorkFile::open(&folder);
    let film = folder.join("film.create");
    add_comp(&mut store);
    app_format::save(store.project(), &film).unwrap();
    work.only_copies = true;
    let mut store = work.go_to(store.project(), &film).unwrap();
    assert!(!work.is_unsaved(store.project()), "his own file has it");
    add_comp(&mut store);
    assert!(work.is_unsaved(store.project()));
    work.close(&store);
    assert_eq!(comps(&film), 1);
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (None, 2));
}

fn comps(path: &Path) -> usize {
    app_format::open(path).unwrap().store.project().comps().count()
}

#[test]
fn a_project_with_a_file_is_written_to_it_when_he_leaves_it() {
    let folder = folder("named");
    let (mut work, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    work.save_as(store.project(), &folder.join("film")).unwrap();
    let film = folder.join("film.create");
    assert_eq!((work.file(), comps(&film)), (Some(film.as_path()), 1));
    add_comp(&mut store);
    let store = work.start_new(store.project()).unwrap();
    assert_eq!((work.file(), store.project().comps().count(), comps(&film)), (None, 0, 2));
    assert_eq!(earlier_comps(&folder), [1], "the file as it was before is kept");
    let mut store = work.go_to(store.project(), &film).unwrap();
    add_comp(&mut store);
    work.close(&store);
    assert_eq!(comps(&film), 3);
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 3));
}

#[test]
fn a_project_without_a_file_is_not_lost_when_another_is_opened() {
    let folder = folder("unnamed");
    let (mut work, store) = WorkFile::open(&folder);
    let mut store = work.start_new(store.project()).unwrap();
    assert!(!folder.join("projects").exists(), "an empty one is nothing to keep");
    add_comp(&mut store);
    work.start_new(store.project()).unwrap();
    let mut store = work.start_new(store.project()).unwrap();
    let kept: Vec<_> = fs::read_dir(folder.join("projects")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(kept.iter().map(|p| comps(p)).collect::<Vec<_>>(), [1, 1]);
    add_comp(&mut store);
    let broken = folder.join("broken.create");
    fs::write(&broken, "half a proj").unwrap();
    assert!(work.go_to(store.project(), &broken).is_err());
    assert_eq!((work.file(), fs::read_to_string(&broken).unwrap().as_str()), (None, "half a proj"));
}

#[test]
fn the_newest_of_the_file_and_the_work_is_what_opens() {
    let folder = folder("newest");
    let (mut work, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    let film = folder.join("film.create");
    work.save_as(store.project(), &film).unwrap();
    work.close(&store);
    // Changed on another computer.
    add_comp(&mut store);
    app_format::save(store.project(), &film).unwrap();
    let later = SystemTime::now() + std::time::Duration::from_secs(60);
    fs::File::options().append(true).open(&film).unwrap().set_modified(later).unwrap();
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 2));
    drop(work);
    fs::remove_file(&film).unwrap();
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 2), "its disk is gone");
}

#[test]
fn a_file_that_can_not_be_read_is_kept() {
    let folder = folder("broken");
    fs::create_dir_all(&folder).unwrap();
    fs::write(last(&folder), "half a proj").unwrap();
    let (mut file, store) = WorkFile::open(&folder);
    file.close(&store);
    let kept: Vec<_> = fs::read_dir(folder.join("recovered")).unwrap().collect();
    let kept = fs::read_to_string(kept[0].as_ref().unwrap().path()).unwrap();
    assert_eq!(kept, "half a proj");
}

/// Someone else opens the file, adds a comp and saves it. The clock of that computer may say anything.
fn changed_elsewhere(film: &Path, when: SystemTime) {
    let mut store = app_format::open(film).unwrap().store;
    add_comp(&mut store);
    add_comp(&mut store);
    app_format::save(store.project(), film).unwrap();
    fs::File::options().append(true).open(film).unwrap().set_modified(when).unwrap();
}

/// The app dies with its work written down.
fn crash(mut work: WorkFile, store: &Store) {
    work.autosave.as_mut().unwrap().failed();
    let later = Instant::now() + Duration::from_secs(60);
    let about = || {
        let (work_on, file_sign, number) = (work.file.clone(), work.sign.clone(), work.number + 1);
        About { work_on, file_sign, coming_sign: work.coming.clone(), not_in_file: true, number }
    };
    let autosave = work.autosave.as_mut().unwrap();
    assert!(autosave.due(store, about, Instant::now()).is_none());
    autosave.due(store, about, later).unwrap().write().unwrap();
}

fn named(name: &str) -> (PathBuf, PathBuf, WorkFile, Store) {
    let folder = folder(name);
    let (mut work, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    let film = folder.join("film.create");
    work.save_as(store.project(), &film).unwrap();
    (folder, film, work, store)
}

#[test]
fn a_file_changed_elsewhere_is_never_written_over_after_a_crash() {
    let (folder, film, work, mut store) = named("crash_other");
    add_comp(&mut store);
    crash(work, &store);
    changed_elsewhere(&film, SystemTime::now());
    let (mut work, store) = WorkFile::open(&folder);
    let own = folder.join("film 2.create");
    assert_eq!((work.file(), store.project().comps().count()), (Some(own.as_path()), 2));
    assert_eq!(work.news, ["message.recovered", "message.file_changed_elsewhere"]);
    work.start_new(store.project()).unwrap();
    assert_eq!((comps(&film), comps(&own)), (3, 2));
}

#[test]
fn a_file_changed_elsewhere_while_the_app_was_open_is_what_opens() {
    let (folder, film, mut work, store) = named("open_other");
    let hour = Duration::from_secs(3600);
    changed_elsewhere(&film, SystemTime::now() - hour);
    work.close(&store);
    let (mut work, mut store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 3));
    // Now both have done something.
    add_comp(&mut store);
    changed_elsewhere(&film, SystemTime::now() - hour);
    let store = work.start_new(store.project()).unwrap();
    assert_eq!(work.news, ["message.file_changed_elsewhere"]);
    assert_eq!((comps(&film), comps(&folder.join("film 2.create"))), (5, 4));
    let mut store = work.go_to(store.project(), &film).unwrap();
    add_comp(&mut store);
    changed_elsewhere(&film, SystemTime::now() - hour);
    work.close(&store);
    assert_eq!(comps(&film), 7);
    let (work, store) = WorkFile::open(&folder);
    let own = folder.join("film 3.create");
    assert_eq!((work.file(), store.project().comps().count()), (Some(own.as_path()), 6));
}

#[test]
fn work_from_a_crash_is_found_also_when_the_clock_went_back() {
    let folder = folder("clock");
    let (work, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    crash(work, &store);
    let later = SystemTime::now() + Duration::from_secs(3600);
    fs::File::options().append(true).open(last(&folder)).unwrap().set_modified(later).unwrap();
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((store.project().comps().count(), work.news.as_slice()), (1, ["message.recovered"].as_slice()));
}

#[test]
fn he_is_told_when_work_is_put_aside() {
    let (folder, _, work, store) = named("aside");
    let mut other = Store::default();
    add_comp(&mut other);
    add_comp(&mut other);
    drop(work);
    let old = folder.join("autosave").join(format!("work-1.{EXTENSION}"));
    app_format::save_work(other.project(), &About { number: 1, ..About::default() }, &old).unwrap();
    let (work, opened) = WorkFile::open(&folder);
    assert!(opened.project().same_content(store.project()));
    assert_eq!(work.news, ["message.work_set_aside"]);
}

#[test]
fn his_file_is_written_when_the_folder_of_the_app_takes_no_more() {
    let (folder, film, mut work, mut store) = named("full");
    add_comp(&mut store);
    // A file where a folder should be: nothing can be written there, as on a full disk.
    _ = fs::remove_dir_all(folder.join("earlier"));
    fs::write(folder.join("earlier"), "").unwrap();
    fs::remove_file(last(&folder)).unwrap();
    fs::create_dir_all(last(&folder).join("in the way")).unwrap();
    work.save(&store).unwrap();
    assert_eq!((comps(&film), comps(&folder.join("film.earlier.create"))), (2, 1));
    // Without a file of his own there is nowhere left.
    let mut store = work.start_new(store.project()).unwrap();
    work.save(&store).unwrap();
    add_comp(&mut store);
    add_comp(&mut store);
    assert!(work.save(&store).is_err(), "he must be asked before the app closes");
}

#[test]
fn the_folder_of_the_app_is_made_again() {
    let folder = folder("taken_away");
    let (mut work, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    fs::remove_dir_all(&folder).unwrap();
    work.close(&store);
    assert_eq!(WorkFile::open(&folder).1.project().comps().count(), 1);
}

#[test]
fn he_can_go_on_with_something_else_when_the_disk_of_his_file_is_gone() {
    let (folder, _, mut work, mut store) = named("gone");
    let away = folder.join("stick");
    fs::create_dir_all(&away).unwrap();
    work.save_as(store.project(), &away.join("film")).unwrap();
    add_comp(&mut store);
    fs::remove_dir_all(&away).unwrap();
    work.close(&store);
    let (mut work, store) = WorkFile::open(&folder);
    assert_eq!(work.news, ["message.file_not_written"]);
    let new = work.start_new(store.project()).unwrap();
    assert_eq!((new.project().comps().count(), work.file()), (0, None));
    assert_eq!(work.news.last(), Some(&"message.kept_in_projects"));
    assert_eq!(comps(&folder.join("projects").join("film.create")), 2);
}

#[test]
fn work_from_a_crash_is_what_opens() {
    let folder = folder("crash");
    let (_, mut store) = WorkFile::open(&folder);
    add_comp(&mut store);
    // The file a crashed app leaves: written, and nobody holds its lock.
    let text = app_format::write(store.project()).unwrap();
    fs::write(folder.join("autosave").join(format!("work-1.{EXTENSION}")), text).unwrap();
    let (_, store) = WorkFile::open(&folder);
    assert_eq!(store.project().comps().count(), 1);
}

/// How many comps the earlier files have, oldest first.
fn earlier_comps(folder: &Path) -> Vec<usize> {
    let inside = |folder: PathBuf| fs::read_dir(folder).into_iter().flatten().map(|e| e.unwrap().path());
    let mut files: Vec<_> = inside(folder.join("earlier")).flat_map(inside).collect();
    files.sort();
    files.iter().map(|f| comps(f)).collect()
}

/// As if so long had passed since his own file was seen to.
fn file_is_due(work: &mut WorkFile) {
    work.filed = Instant::now().checked_sub(FILE_EVERY).unwrap();
}

/// The window goes on until nothing is being written.
fn go_on(work: &mut WorkFile, store: &Store) {
    let began = Instant::now();
    loop {
        work.keep(store);
        if work.writing.is_none() && work.filing.is_none() {
            return;
        }
        assert!(began.elapsed() < Duration::from_secs(20), "it is written in no time");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn his_file_is_written_while_he_works() {
    let (folder, film, mut work, mut store) = named("while_he_works");
    add_comp(&mut store);
    go_on(&mut work, &store);
    assert_eq!(comps(&film), 1, "not all the time");
    file_is_due(&mut work);
    store.begin_drag("test", Place::default()).unwrap();
    let name = Name::Word("test".into());
    store.drag(|e| Ok(e.add_comp(name, [10, 10], Fps::FPS_25, Frame(5)))).unwrap();
    go_on(&mut work, &store);
    assert_eq!(comps(&film), 1, "never half a drag");
    store.cancel_drag().unwrap();
    go_on(&mut work, &store);
    assert_eq!((comps(&film), earlier_comps(&folder)), (2, vec![1]));
    assert_eq!(work.keep(&store), None, "all is written again");
    // It is asked again by itself, also when he does nothing more.
    add_comp(&mut store);
    work.autosave.as_mut().unwrap().now(&store, About::default);
    assert!(work.keep(&store).is_some_and(|wait| wait > SOON && wait <= FILE_EVERY));
    file_is_due(&mut work);
    go_on(&mut work, &store);
    add_comp(&mut store);
    work.close(&store);
    assert_eq!((comps(&film), earlier_comps(&folder)), (4, vec![1, 2, 3]));
}

#[test]
fn a_file_changed_elsewhere_is_left_alone_while_he_works() {
    let (_, film, mut work, mut store) = named("while_changed");
    changed_elsewhere(&film, SystemTime::now());
    add_comp(&mut store);
    file_is_due(&mut work);
    go_on(&mut work, &store);
    assert_eq!(comps(&film), 3);
    work.start_new(store.project()).unwrap();
    assert_eq!((comps(&film), comps(&free(&film).with_file_name("film 2.create"))), (3, 2));
}

#[test]
fn a_crash_right_after_his_file_was_written_is_not_someone_else() {
    let (folder, film, mut work, mut store) = named("crash_filing");
    add_comp(&mut store);
    file_is_due(&mut work);
    while work.filing.is_none() {
        work.keep(&store);
    }
    // Written, but the app has not seen it yet. He goes on meanwhile, and that is written down too.
    while comps(&film) == 1 || !work.filing.as_ref().unwrap().2.is_finished() {
        std::thread::sleep(Duration::from_millis(5));
    }
    add_comp(&mut store);
    crash(work, &store);
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (Some(film.as_path()), 3));
    assert!(!work.news.contains(&"message.file_changed_elsewhere"));
}

#[test]
fn what_he_made_in_a_quick_build_comes_to_experimental_as_a_project_of_its_own() {
    let home = folder("quick_work");
    let (own, quick) = (home.join("app"), home.join("quick_curves"));
    let bring = || crate::bring_quick_work(&own, "quick_");
    let projects = || fs::read_dir(own.join("projects")).map_or(0, Iterator::count);
    let comps =
        |name: &str| app_format::open(&own.join("projects").join(name)).unwrap().store.project().comps().count();
    let (mut work, mut store) = WorkFile::open(&own);
    add_comp(&mut store);
    work.close(&store);
    crate::begin_with_a_copy(&quick, &own).unwrap();
    assert!(!bring(), "he has done nothing in it");
    let more = || {
        let (mut work, mut store) = WorkFile::open(&quick);
        add_comp(&mut store);
        work.close(&store);
    };
    more();
    assert!(bring() && !bring(), "once");
    assert_eq!(comps("curves.create"), 2);
    more();
    assert!(bring());
    assert_eq!((projects(), comps("curves.create")), (1, 3), "the same project, further on");
    // He has gone on with it here: that one is never written over.
    let mut here = app_format::open(&own.join("projects/curves.create")).unwrap().store;
    for _ in 0..3 {
        add_comp(&mut here);
    }
    app_format::save(here.project(), &own.join("projects/curves.create")).unwrap();
    assert!(!bring(), "he has done nothing more there");
    more();
    assert!(bring());
    assert_eq!((comps("curves.create"), comps("curves 2.create")), (6, 4));
    fs::create_dir_all(quick.join("projects")).unwrap();
    let left = quick.join("projects/left.create");
    fs::write(&left, fs::read(own.join("last.create")).unwrap()).unwrap();
    let changed = |ago| {
        let time = std::time::SystemTime::now() - Duration::from_secs(ago);
        fs::File::options().write(true).open(&left).unwrap().set_modified(time).unwrap();
    };
    changed(3600);
    assert!(!bring(), "it was there when the quick build began");
    changed(0);
    assert!(bring() && !bring());
    assert_eq!((comps("left.create"), projects()), (1, 3));
    assert_eq!(WorkFile::open(&own).1.project().comps().count(), 1, "what he has open here is as it was");
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_project_that_is_moved_is_written_at_its_new_place() {
    let (folder, film, mut work, store) = named("moved_file");
    let there = folder.join("Day 1").join("film.create");
    fs::create_dir(folder.join("Day 1")).unwrap();
    fs::rename(&film, &there).unwrap();
    work.follow(&[(film.clone(), there.clone())], store.project());
    // The app falls over before he does anything more.
    drop(work);
    let (mut work, mut store) = WorkFile::open(&folder);
    assert_eq!((work.file(), film.exists()), (Some(there.as_path()), false));
    add_comp(&mut store);
    file_is_due(&mut work);
    go_on(&mut work, &store);
    assert_eq!((work.file(), comps(&there), film.exists()), (Some(there.as_path()), 2, false));
    work.close(&store);
    let (work, store) = WorkFile::open(&folder);
    assert_eq!((work.file(), store.project().comps().count()), (Some(there.as_path()), 2));
}
