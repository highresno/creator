//! A film that comes out holds the comp: each frame, its alpha and its sound.

use crate::common::{Painter, SIZE, Scene, distance, export, heard, painted, span, start, waiting};
use app_export::ExportState;
use app_media::{FilmKind, PictureReader, SoundReader, look_into, to_rgba};
use app_project::LayerKind;
use app_time::{Fps, Frame};
use std::path::Path;

fn samples(path: &Path) -> Vec<f32> {
    let mut reader = SoundReader::open(path).unwrap();
    assert_eq!((reader.facts().rate, reader.facts().channels.len()), (48_000, 2));
    let mut sound = vec![0.0; reader.facts().moments as usize * 2];
    reader.read(0, &mut sound).unwrap();
    sound
}

#[test]
fn a_comp_comes_back_frame_for_frame_with_alpha_and_sound() {
    let mut scene = Scene::new(Fps::FPS_25, 60);
    scene.sound("a.wav", span(0, 60));
    let painter = Painter::default();
    let most = painter.most_begun.clone();
    let path = start(scene.plan(), painter).unwrap().wait().unwrap();
    assert_eq!(path, scene.path("film.mov"));
    assert_eq!(most.load(std::sync::atomic::Ordering::Relaxed), 2, "one is drawn while the last is fetched");

    let details = look_into(&path).unwrap();
    let facts = details.picture.unwrap();
    assert_eq!((details.facts.size, facts.frames, facts.alpha), (SIZE, 60, true));
    let mut reader = PictureReader::open_strict(&path, Fps::FPS_25, 60).unwrap();
    for n in 0..60 {
        let back = to_rgba(&reader.picture(Frame(n)).unwrap());
        let near = distance(&back, &painted(n));
        assert!(near < 600.0, "frame {n} is off by {near}");
        for other in [n - 1, n + 1] {
            let far = distance(&back, &painted(other));
            assert!(far > near * 5.0, "frame {n} is also like {other}: {near} and {far}");
        }
        let original = painted(n);
        let faults = back.pixels.iter().zip(&original.pixels).map(|(b, o)| b[3].abs_diff(o[3]));
        // Alpha goes in with 10 bits: a step is 64.
        assert!(faults.max() < Some(64), "frame {n}: another alpha");
    }

    let sound = samples(&path);
    assert_eq!(sound.len(), 60 * 1920 * 2);
    for (moment, pair) in sound.chunks(2).enumerate() {
        assert_eq!(pair, [heard(moment as i64); 2], "sample moment {moment}");
    }
}

#[test]
fn a_part_of_a_comp_begins_at_the_right_frame_and_sample() {
    let film_rate = Fps::new(24_000, 1001).unwrap();
    let mut scene = Scene::new(film_rate, 500);
    scene.sound("a.wav", span(0, 500));
    let mut plan = scene.plan();
    plan.range = Some(span(101, 151));
    let path = export(plan).unwrap();

    let mut reader = PictureReader::open_strict(&path, film_rate, 50).unwrap();
    assert_eq!(look_into(&path).unwrap().picture.unwrap().frames, 50);
    for n in [0, 1, 25, 49] {
        let back = to_rgba(&reader.picture(Frame(n)).unwrap());
        assert!(distance(&back, &painted(101 + n)) < 600.0, "frame {n}");
    }
    // 2002 sample moments to a frame: the film has those of its own frames, no more and no less.
    let sound = samples(&path);
    assert_eq!(sound.len(), 50 * 2002 * 2);
    for (moment, pair) in sound.chunks(2).enumerate() {
        assert_eq!(pair, [heard(101 * 2002 + moment as i64); 2], "sample moment {moment}");
    }
}

#[test]
fn the_range_of_the_comp_is_used_and_silence_is_no_sound_track() {
    let mut scene = Scene::new(Fps::FPS_25, 100);
    let comp = scene.comp;
    scene.edit(|e| {
        e.comp(comp)?.range = span(10, 15);
        Ok(())
    });
    scene.layer(comp, LayerKind::Solid, span(0, 100));
    let mut plan = scene.plan();
    (plan.kind, plan.alpha) = (FilmKind::Prores422Hq, false);
    let details = look_into(&export(plan).unwrap()).unwrap();
    let facts = details.picture.unwrap();
    assert_eq!((facts.frames, facts.alpha, details.facts.has_sound), (5, false, false));
}

#[test]
fn it_says_how_far_it_is_and_works_on_the_project_as_it_was() {
    let mut scene = Scene::new(Fps::FPS_25, 30);
    scene.sound("a.wav", span(0, 30));
    let (painter, is_here, go) = waiting(20);
    let export = start(scene.plan(), painter).unwrap();
    is_here.recv().unwrap();
    let ExportState::Working { done, all } = export.state() else { panic!("{:?}", export.state()) };
    assert!(all == 30 && (0..=20).contains(&done), "{done} of {all}");
    // He takes the layer away meanwhile. The film has it.
    let comp = scene.comp;
    scene.edit(|e| {
        e.comp(comp)?.range = span(0, 2);
        Ok(())
    });
    go.send(()).unwrap();
    let path = export.wait().unwrap();
    assert_eq!(look_into(&path).unwrap().picture.unwrap().frames, 30);
}
