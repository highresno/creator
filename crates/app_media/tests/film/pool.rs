//! Light copies and the pool that everybody asks.

use crate::common::{film, middle_fault, number, settled, shuffled, soon, want};
use app_media::{
    Chroma, CopyState, Layout, LightCopies, MediaError, MediaPool, PictureReader, Purpose, Want, look_into, to_rgba,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

#[test]
fn a_copy_has_the_same_picture_at_every_frame() {
    let dir = tempfile::tempdir().unwrap();
    let copies = LightCopies::new(dir.path(), u64::MAX).unwrap();
    for (name, count) in [("hevc_groups.mp4", 80), ("uneven.mp4", 60), ("late_pictures.ts", 80), ("film_rate.mp4", 60)]
    {
        copies.want_always(&film(name));
        let CopyState::Ready(copy) = settled(&copies, &film(name)) else { panic!("{name}") };
        let [old, new] = [look_into(&film(name)).unwrap(), look_into(&copy).unwrap()];
        assert_eq!((old.facts.fps, old.facts.size), (new.facts.fps, new.facts.size), "{name}");
        assert_eq!(new.picture.unwrap().frames, count, "{name}");
        let fps = old.facts.fps.unwrap();
        let [mut old, mut new] = [film(name), copy].map(|p| PictureReader::open(&p, fps).unwrap());
        for n in shuffled(count) {
            let [old, new] = [&mut old, &mut new].map(|r| number(&r.picture(Frame(n)).unwrap()));
            assert_eq!(old, new, "{name}: frame {n}");
        }
    }
}

#[test]
fn the_viewer_gets_the_copy_and_the_export_the_original() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["h264_groups.mov", "upright_phone.mp4", "full_range.mov"] {
        let copies = Arc::new(LightCopies::new(dir.path(), u64::MAX).unwrap());
        copies.want_always(&film(name));
        assert!(matches!(settled(&copies, &film(name)), CopyState::Ready(_)));
        let pool = MediaPool::new(1 << 28, Some(copies)).unwrap();
        let watched = pool.get(&want(name, 7, Purpose::Watch)).unwrap();
        let exported = pool.get(&want(name, 7, Purpose::Export)).unwrap();
        // The copy is ProRes, so it has other bits than an 8-bit film, or other pixels.
        assert!(matches!(watched.layout(), Layout::Yuv { chroma: Chroma::Half, bits: 10, .. }));
        let direct = PictureReader::open(&film(name), Fps::FPS_25).unwrap().picture(Frame(7)).unwrap();
        assert_eq!(to_rgba(&exported), to_rgba(&direct), "{name}: the export must have the original");
        assert_ne!(to_rgba(&watched), to_rgba(&direct), "{name}: the viewer should have the copy");
        // And the colours are read the same way.
        assert_eq!(watched.coding(), direct.coding(), "{name}");
        let fault = middle_fault(&to_rgba(&watched), &to_rgba(&direct));
        assert!(fault < 900.0, "{name}: the copy has other colours: {fault}");
    }
}

#[test]
fn a_copy_is_found_again_and_a_changed_film_gets_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let [folder, films] = ["copies", "films"].map(|n| dir.path().join(n));
    std::fs::create_dir(&films).unwrap();
    let path = films.join("a.mov");
    std::fs::copy(film("h264_groups.mov"), &path).unwrap();
    let make = |path: &std::path::Path| {
        let copies = LightCopies::new(&folder, u64::MAX).unwrap();
        copies.want_always(path);
        settled(&copies, path)
    };
    let first = make(&path);
    assert!(matches!(first, CopyState::Ready(_)));
    let moved = films.join("b.mov");
    std::fs::rename(&path, &moved).unwrap();
    assert_eq!(make(&moved), first);
    std::fs::copy(film("hevc_groups.mp4"), &moved).unwrap();
    let second = make(&moved);
    assert!(matches!(second, CopyState::Ready(_)) && second != first);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);

    // Only what is in use stays when room is needed.
    let copies = LightCopies::new(&folder, u64::MAX).unwrap();
    copies.want(&moved);
    assert_eq!(settled(&copies, &moved), second);
    copies.tidy(0).unwrap();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn a_small_film_needs_no_copy_and_a_missing_one_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let copies = LightCopies::new(dir.path(), u64::MAX).unwrap();
    let gone = dir.path().join("gone.mov");
    copies.want(&gone);
    assert!(matches!(settled(&copies, &gone), CopyState::Failed(MediaError::Missing(_))));
    assert_eq!(copies.state(&film("film_rate.mp4")), CopyState::Unknown);
}

#[test]
fn a_copy_that_is_asked_for_comes_even_when_the_film_was_thought_light_enough() {
    let dir = tempfile::tempdir().unwrap();
    let copies = LightCopies::new(dir.path(), u64::MAX).unwrap();
    copies.want(&film("film_rate.mp4"));
    copies.want_always(&film("film_rate.mp4"));
    assert!(matches!(settled(&copies, &film("film_rate.mp4")), CopyState::Ready(_)));
}

#[test]
fn a_copy_waits_while_he_plays_and_stops_when_the_app_closes() {
    let dir = tempfile::tempdir().unwrap();
    let copies = LightCopies::new(dir.path(), u64::MAX).unwrap();
    copies.pause(true);
    copies.want_always(&film("h264_groups.mov"));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(copies.state(&film("h264_groups.mov")), CopyState::Waiting);
    // Closing must not wait for work that is standing still.
    drop(copies);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn the_pool_gives_the_right_picture_to_many_at_once() {
    let pool = MediaPool::new(1 << 24, None).unwrap();
    std::thread::scope(|scope| {
        for thread in 0..4 {
            let pool = &pool;
            scope.spawn(move || {
                for n in shuffled(80) {
                    let frame = (n + thread * 17) % 80;
                    let name = ["h264_groups.mov", "hevc_groups.mp4"][(n % 2) as usize];
                    if n % 5 == 0 {
                        pool.prepare(Purpose::Watch, (frame..frame + 6).map(|f| want(name, f, Purpose::Watch)));
                    }
                    let picture = pool.get(&want(name, frame, Purpose::Watch)).unwrap();
                    assert_eq!(number(&picture), frame, "{name}");
                }
            });
        }
    });
}

#[test]
fn a_peek_never_waits_and_the_picture_comes() {
    let pool = MediaPool::new(1 << 24, None).unwrap();
    let wanted = want("h264_groups.mov", 30, Purpose::Watch);
    assert!(pool.peek(&wanted).is_none());
    let picture = soon(|| pool.peek(&wanted)).unwrap();
    assert_eq!(number(&picture), 30);
}

#[test]
fn a_file_that_comes_back_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("film.mov");
    let pool = MediaPool::new(1 << 24, None).unwrap();
    let wanted = Want { path: path.as_path().into(), frame: Frame(3), purpose: Purpose::Watch };
    assert!(matches!(pool.get(&wanted), Err(MediaError::Missing(_))));
    std::fs::copy(film("h264_groups.mov"), &path).unwrap();
    assert!(pool.get(&wanted).is_err(), "the answer stays until somebody says it may have changed");
    pool.forget(&path);
    assert_eq!(number(&pool.get(&wanted).unwrap()), 3);
}

#[test]
fn still_pictures_come_from_the_pool_too() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logo.png");
    let pixels = image::RgbaImage::from_fn(20, 10, |x, y| image::Rgba([x as u8, y as u8, 9, 128]));
    pixels.save(&path).unwrap();
    let pool = MediaPool::new(1 << 24, None).unwrap();
    let wanted = Want { path: path.as_path().into(), frame: Frame(0), purpose: Purpose::Export };
    let picture = to_rgba(&pool.get(&wanted).unwrap());
    assert_eq!(picture.size, [20, 10]);
    assert_eq!(picture.pixels[3 * 20 + 7], [7 * 257, 3 * 257, 9 * 257, 128 * 257]);
}

#[test]
fn a_list_keeps_only_the_picture_it_shows() {
    let pool = MediaPool::new(1 << 28, None).unwrap();
    let [before, shown] = [8, 9].map(|n| want("h264_groups.mov", n, Purpose::Watch));
    let picture = soon(|| pool.peek_one(&shown)).unwrap();
    assert_eq!(number(&picture), 9);
    assert!(pool.peek(&shown).is_some());
    assert!(pool.peek(&before).is_none(), "one that was decoded on the way was kept");
}

#[test]
fn copies_are_tidied_after_each_new_one_and_never_one_in_use() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("0000.mov");
    std::fs::write(&old, "an old copy that nobody uses").unwrap();
    let copies = LightCopies::new(dir.path(), 1).unwrap();
    copies.want_always(&film("film_rate.mp4"));
    let CopyState::Ready(new) = settled(&copies, &film("film_rate.mp4")) else { panic!("no copy") };
    let began = std::time::Instant::now();
    while old.exists() && began.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!old.exists() && new.exists());
}

#[test]
fn a_file_that_was_held_for_a_moment_is_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mov");
    std::fs::write(&path, "half of it").unwrap();
    let pool = MediaPool::new(1 << 26, None).unwrap();
    let wanted = Want { path: path.as_path().into(), frame: Frame(5), purpose: Purpose::Watch };
    assert!(pool.get(&wanted).is_err());
    std::fs::copy(film("film_rate.mp4"), &path).unwrap();
    assert!(pool.get(&wanted).is_err(), "not at once: a film that is broken is asked for in every frame");
    std::thread::sleep(std::time::Duration::from_millis(5100));
    assert!(pool.get(&wanted).is_ok());
}
