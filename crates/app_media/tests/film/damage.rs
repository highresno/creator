//! Films that are cut off or damaged. The viewer shows what it can. The export must not take it for the film.

use crate::common::{film, number, settled, want};
use app_media::{
    CopyState, FilmColor, FilmKind, FilmSpec, FilmWriter, LightCopies, MediaError, MediaPool, PictureReader, Purpose,
    RgbaImage, SoundReader, look_into, read_still, to_rgba,
};
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const FILMS: [&str; 8] = [
    "film_rate.mp4",
    "h264_groups.mov",
    "h264_intra.mxf",
    "hevc_groups.mp4",
    "late_pictures.ts",
    "milliseconds.mkv",
    "uneven.mp4",
    "long_sound.mkv",
];

fn strict(path: &Path) -> (PictureReader, i64) {
    let facts = look_into(path).unwrap();
    let frames = facts.picture.unwrap().frames;
    (PictureReader::open_strict(path, facts.facts.fps.unwrap(), frames).unwrap(), frames)
}

/// All of the sound, a piece at a time.
fn listen(path: &Path) -> Result<(), MediaError> {
    let mut reader = SoundReader::open_strict(path)?;
    let mut piece = vec![0.0; 4096 * reader.facts().channels.len()];
    (0..=reader.facts().moments / 4096).try_for_each(|n| reader.read(n * 4096, &mut piece))
}

#[test]
fn whole_films_are_good_enough_for_an_export() {
    for name in FILMS {
        let (mut reader, frames) = strict(&film(name));
        for frame in (0..frames).chain((0..frames).map(|n| n * 37 % frames)) {
            let got = reader.picture(Frame(frame));
            assert!(got.is_ok(), "{name}: frame {frame}: {got:?}");
        }
        if name != "film_rate.mp4" && name != "uneven.mp4" {
            listen(&film(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
    listen(&film("voice.ogg")).unwrap();
}

#[test]
fn a_film_that_is_cut_off_is_no_film_for_an_export() {
    let dir = tempfile::tempdir().unwrap();
    // These can be opened without their end: a card that was pulled out while copying.
    for name in ["milliseconds.mkv", "h264_intra.mxf"] {
        let bytes = std::fs::read(film(name)).unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        let facts = look_into(&path).unwrap();
        assert_eq!(facts.picture.unwrap().frames, 80, "{name} still says how long it should be");
        let read = |n| PictureReader::open_strict(&path, Fps::FPS_25, 80)?.picture(Frame(n)).map(|_| ());
        let gone = |n| matches!(read(n), Err(MediaError::Damaged(_)));
        assert!((45..80).all(gone), "{name}: the second half is not there");
        assert!(listen(&path).is_err(), "{name}: half of the sound is not there");
        // He can still look at what there is.
        let mut reader = PictureReader::open(&path, Fps::FPS_25).unwrap();
        assert!(reader.picture(Frame(20)).is_ok(), "{name}");
        assert!(reader.picture(Frame(79)).is_ok(), "{name}");
    }
}

#[test]
fn an_export_does_not_take_a_damaged_picture_for_the_right_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut caught = 0;
    for name in ["h264_groups.mov", "hevc_groups.mp4", "h264_intra.mxf", "milliseconds.mkv", "film_rate.mp4"] {
        let whole = std::fs::read(film(name)).unwrap();
        let (mut good, _) = strict(&film(name));
        for hole in 1..12 {
            let mut bytes = whole.clone();
            // 200 bytes of nothing somewhere. In some films that is only sound.
            let at = whole.len() * hole / 14;
            bytes[at..at + 200].fill(0);
            let path = dir.path().join(format!("{hole} {name}"));
            std::fs::write(&path, bytes).unwrap();
            if look_into(&path).is_err() {
                continue;
            }
            let (mut reader, frames) = strict(&path);
            for n in (0..frames).map(Frame) {
                let Ok(picture) = reader.picture(n) else {
                    caught += 1;
                    break;
                };
                let same = to_rgba(&picture) == to_rgba(&good.picture(n).unwrap());
                assert!(same, "{name}, hole {hole}: frame {n:?} is wrong and nothing was said");
            }
        }
    }
    assert!(caught > 12, "only {caught} films were found out");
}

#[test]
fn a_picture_that_claims_to_be_enormous_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("huge.bmp");
    let mut head = b"BM".to_vec();
    head.extend([0; 8]);
    for number in [54_u32, 40, 200_000, 200_000, 1 | 24 << 16, 0, 0, 0, 0, 0, 0] {
        head.extend(number.to_le_bytes());
    }
    head.extend([0; 64]);
    std::fs::write(&path, head).unwrap();
    assert!(matches!(read_still(&path), Err(MediaError::Damaged(_))));
}

#[test]
fn a_film_named_as_a_picture_is_still_a_film() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("film.png");
    std::fs::copy(film("film_rate.mp4"), &path).unwrap();
    assert_eq!(look_into(&path).unwrap().picture.unwrap().format, "h264");
}

fn spec(fps: Fps) -> FilmSpec {
    let (kind, color) = (FilmKind::Prores422Proxy, FilmColor::Rec709);
    FilmSpec { size: [32, 32], fps, kind, alpha: false, color, sound: None, squeeze: Default::default(), deep: true }
}

fn write(film: &mut FilmWriter, count: usize) {
    (0..count).for_each(|_| film.push(&RgbaImage::new([32, 32])).unwrap());
}

fn frames(path: &Path) -> i64 {
    look_into(path).unwrap().picture.unwrap().frames
}

#[test]
fn two_films_for_one_place_do_not_touch_each_other_or_what_was_there() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mov");
    let own = dir.path().join("a.mov.part");
    std::fs::write(&own, "his own file").unwrap();
    let [mut first, mut second] = [30, 5].map(|count| {
        let mut film = FilmWriter::create(&path, &spec(Fps::FPS_25), false).unwrap();
        write(&mut film, count);
        film
    });
    write(&mut first, 1);
    write(&mut second, 1);
    let first = first.finish().unwrap();
    // The first came there while the second was being written, and nobody said that it may go.
    let second = second.finish().unwrap();
    assert_eq!((&first, &second), (&path, &dir.path().join("a 2.mov")));
    assert_eq!((frames(&first), frames(&second)), (31, 6));
    assert_eq!(std::fs::read(own).unwrap(), b"his own file");
}

#[test]
fn a_long_film_in_a_strange_rate_is_not_refused_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    for (num, den) in [(241, 10), (2398, 100), (12, 1), (2997, 125)] {
        let mut film = FilmWriter::create(&dir.path().join("a.mov"), &spec(Fps::new(num, den).unwrap()), true).unwrap();
        write(&mut film, 6500);
        let done = film.finish();
        assert!(done.is_ok(), "{num}/{den}: {done:?}");
    }
}

fn pool_with(folder: &Path) -> (Arc<LightCopies>, MediaPool) {
    let copies = Arc::new(LightCopies::new(folder, u64::MAX).unwrap());
    (copies.clone(), MediaPool::new(1 << 26, Some(copies)).unwrap())
}

#[test]
fn a_film_does_not_suffer_when_its_light_copy_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let (copies, pool) = pool_with(dir.path());
    let name = "h264_groups.mov";
    copies.want_always(&film(name));
    let CopyState::Ready(copy) = settled(&copies, &film(name)) else { panic!("no copy") };
    std::fs::remove_file(copy).unwrap();
    for n in [5, 6, 40] {
        assert_eq!(number(&pool.get(&want(name, n, Purpose::Watch)).unwrap()), n);
    }
}

#[test]
fn a_film_that_changes_while_its_copy_is_made_gets_a_copy_of_the_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let copies = LightCopies::new(&dir.path().join("copies"), u64::MAX).unwrap();
    let path: PathBuf = dir.path().join("a.mov");
    std::fs::copy(film("h264_groups.mov"), &path).unwrap();
    copies.want_always(&path);
    while !matches!(copies.state(&path), CopyState::Making(_)) {
        std::thread::yield_now();
    }
    copies.pause(true);
    // Beside it first: the old one may be open.
    let new = dir.path().join("new.mov");
    std::fs::copy(film("film_rate.mp4"), &new).unwrap();
    std::fs::rename(&new, &path).unwrap();
    copies.forget(&path);
    copies.want_always(&path);
    copies.pause(false);
    let CopyState::Ready(copy) = settled(&copies, &path) else { panic!("{:?}", copies.state(&path)) };
    assert_eq!(frames(&copy), 60);
}
