//! What the panels ask for: new files, missing files and small pictures, without waiting for the disk.

use crate::common::{film, soon};
use app_media::{Files, Purpose, SmallWant, Want};
use app_time::Frame;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn started() -> (Files<u8>, Arc<AtomicUsize>) {
    let woken = Arc::new(AtomicUsize::new(0));
    let wake = woken.clone();
    let files = Files::start(None, 1 << 26, Arc::new(move || _ = wake.fetch_add(1, Ordering::Relaxed))).unwrap();
    (files, woken)
}

#[test]
fn a_folder_gives_what_can_be_used_and_a_file_that_can_not_says_why() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("inner")).unwrap();
    std::fs::copy(film("h264_groups.mov"), dir.path().join("inner/b.mov")).unwrap();
    std::fs::copy(film("h264_groups.mov"), dir.path().join("a.mov")).unwrap();
    std::fs::write(dir.path().join("notes.txt"), "not a film").unwrap();
    let asked = vec![dir.path().to_owned(), dir.path().join("notes.txt")];
    let (threaded, woken) = started();
    for mut files in [Files::default(), threaded] {
        files.look_into(7, asked.clone());
        let looked = soon(|| files.take_looked());
        assert_eq!(looked.ask, 7);
        let names = looked.files.iter().map(|f| (f.path.strip_prefix(dir.path()).unwrap(), f.details.is_ok()));
        let wanted = [("a.mov", true), ("inner/b.mov", true), ("notes.txt", false)];
        assert_eq!(names.collect::<Vec<_>>(), wanted.map(|(n, ok)| (Path::new(n), ok)));
        assert!(looked.files[0].bytes > 0);
    }
    assert!(woken.load(Ordering::Relaxed) > 0, "the window was not told");
}

#[test]
fn a_file_that_goes_is_missing_until_it_is_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mov");
    std::fs::copy(film("h264_groups.mov"), &path).unwrap();
    let (mut files, _) = started();
    let want = SmallWant { path: path.as_path().into(), frame: Frame(0), longest: 64, profile: "rec709", soft: false };
    files.watch([path.clone()]);
    let small = soon(|| files.small().unwrap().peek(&want)).unwrap();
    assert_eq!(small.size[0].max(small.size[1]), 64);
    std::fs::rename(&path, dir.path().join("b.mov")).unwrap();
    soon(|| files.is_missing(&path).then_some(()));
    let watch = |files: &mut Files<u8>| files.watch([path.clone()]);
    watch(&mut files);
    assert!(soon(|| files.small().unwrap().peek(&want)).is_err(), "the old picture is not shown for a missing file");
    std::fs::rename(dir.path().join("b.mov"), &path).unwrap();
    soon(|| (!files.is_missing(&path)).then_some(()));
    watch(&mut files);
    assert!(soon(|| files.small().unwrap().peek(&want)).is_ok());
}

#[test]
fn a_small_picture_does_not_take_the_room_of_whole_ones() {
    let path: Arc<Path> = film("h264_groups.mov").into();
    let (files, _) = started();
    let want = SmallWant { path: path.clone(), frame: Frame(9), longest: 64, profile: "rec709", soft: false };
    soon(|| files.small().unwrap().peek(&want)).unwrap();
    // One that was decoded on the way, and the one itself.
    for frame in [8, 9] {
        let whole = Want { path: path.clone(), frame: Frame(frame), purpose: Purpose::Watch };
        assert!(files.pool().unwrap().peek(&whole).is_none(), "frame {frame} was kept");
    }
}

#[test]
fn without_threads_it_looks_at_once() {
    let mut files = Files::<()>::default();
    let gone = PathBuf::from("/nowhere/a.mov");
    files.watch([gone.clone(), film("h264_groups.mov")]);
    assert!(files.is_missing(&gone) && !files.is_missing(&film("h264_groups.mov")));
}
