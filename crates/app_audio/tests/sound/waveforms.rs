//! Waveforms: right at every zoom, made in the background, made again only when the sound is another one.

use crate::common::{Files, Scene, missing, span};
use app_audio::{MixInput, Rate, Stereo, Wave, WaveState, Waves};
use app_media::MediaError;
use app_project::{Address, Driver, Expression, LayerKind, Name, Place, Value};
use app_time::{Fps, Frame};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn done(waves: &mut Waves, input: &MixInput, kind: &LayerKind) -> WaveState {
    let start = Instant::now();
    loop {
        let state = waves.of_layer(input, kind);
        if !state.working {
            return state;
        }
        assert!(start.elapsed() < Duration::from_secs(50), "never done");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Silence, but for one sample.
fn one_click(at: i64, length: u64) -> Wave {
    let read = |from: i64, out: &mut [Stereo]| {
        for (to, i) in out.iter_mut().zip(from..) {
            *to = if i == at { [0.0, -0.75] } else { [0.0; 2] };
        }
        Ok::<_, MediaError>(())
    };
    Wave::build(Rate::HZ_48000, length, read).unwrap()
}

#[test]
fn the_smallest_click_is_seen_at_every_zoom_and_only_where_it_is() {
    let wave = one_click(1_000_000, 4_800_000);
    let at = 1_000_000.0 / 48_000.0;
    let mut width = 0.0005;
    while width < 200.0 {
        assert!((wave.peak(at - width / 2.0, at + width / 2.0).height() - 0.75).abs() < 1e-3, "{width}");
        let near = at + width / 8.0 + 0.003;
        assert_eq!(wave.peak(near, near + width).height(), 0.0, "{width}: not in the next column");
        width *= 1.7;
    }
    assert_eq!(wave.peak(-5.0, -1.0).height(), 0.0);
    assert_eq!(one_click(0, 48_000).peak(-1.0, 0.0).height(), 0.0, "ends where the sound begins");
    assert_eq!(wave.peak(100.0, 105.0).height(), 0.0);
    assert_eq!(wave.peak(f64::NAN, 1.0).height(), 0.0);
}

#[test]
fn the_columns_of_a_clip_show_its_own_part_of_the_file() {
    let mut s = Scene::new(Fps::FPS_25, 250);
    let clip = s.sound("48000 clicks", span(50, 100));
    s.edit(|e| {
        e.layer(clip)?.source_start = 10.6;
        Ok(())
    });
    // The click at second 11 is heard 0.4 s = 10 frames into the clip.
    let project = s.store.project();
    let columns = one_click(11 * 48_000, 960_000).columns(project.layer(clip).unwrap(), Fps::FPS_25, 40.0, 1.0, 80);
    let seen: Vec<_> = (0..80).filter(|i| columns[*i].height() > 0.0).collect();
    assert_eq!(seen, [20], "frame 60");
}

#[test]
fn a_file_is_gone_through_once_and_a_missing_one_is_told() {
    let mut s = Scene::new(Fps::FPS_25, 250);
    let (one, gone) = (s.file("1000 one"), s.file("gone"));
    let mut waves = Waves::new(Arc::new(Files::default()));
    let first = done(&mut waves, &s.input(), &LayerKind::Audio { media: one }).wave.unwrap();
    assert_eq!(first.peak(5.0, 6.0).height(), 1.0);
    let again = waves.of_layer(&s.input(), &LayerKind::Audio { media: one });
    assert!(Arc::ptr_eq(&first, &again.wave.unwrap()));
    assert!(done(&mut waves, &s.input(), &LayerKind::Audio { media: gone }).fault.is_some());
    assert_eq!(waves.of_layer(&s.input(), &LayerKind::Solid), WaveState::default());
}

#[test]
fn a_comp_gets_a_new_wave_when_its_sound_changes_and_not_when_a_picture_moves() {
    let mut s = Scene::new(Fps::FPS_25, 250);
    let inner = s.edit(|e| Ok(e.add_comp(Name::own("Inner"), [64, 64], Fps::FPS_25, Frame(100))));
    s.edit(|e| {
        e.comp(inner)?.range = span(25, 75);
        Ok(())
    });
    let media = s.file("48000 one");
    let clip = s.layer(inner, LayerKind::Audio { media }, span(50, 60));
    let solid = s.layer(inner, LayerKind::Solid, span(0, 100));
    let kind = LayerKind::Comp { comp: inner };
    let mut waves = Waves::new(Arc::new(Files::default()));

    let first = done(&mut waves, &s.input(), &kind).wave.unwrap();
    // The wave begins where the range does: frame 50 is one second in.
    assert_eq!(first.peak(0.1, 0.9).height(), 0.0);
    assert_eq!(first.peak(1.05, 1.35).height(), 1.0);

    s.edit(|e| e.change_value(&Address::layer(solid, "opacity"), Frame(0), &Value::Number(5.0), false));
    let same = waves.of_layer(&s.input(), &kind);
    assert!(!same.working && Arc::ptr_eq(&first, &same.wave.unwrap()));

    s.volume(clip, -6.0206);
    let meanwhile = waves.of_layer(&s.input(), &kind);
    assert!(meanwhile.working && meanwhile.wave.is_some(), "the old one is shown until the new one is there");
    let second = done(&mut waves, &s.input(), &kind).wave.unwrap();
    assert!((second.peak(1.05, 1.35).height() - 0.5).abs() < 1e-3);
}

#[test]
fn everything_that_is_heard_makes_a_new_wave_and_nothing_else_does() {
    let mut s = Scene::new(Fps::FPS_25, 250);
    let inner = s.edit(|e| Ok(e.add_comp(Name::own("Inner"), [64, 64], Fps::FPS_25, Frame(20))));
    let media = s.file("1000 one");
    let clip = s.layer(inner, LayerKind::Audio { media }, span(0, 10));
    let (source, other) = (s.sound("1000 one", span(0, 5)), s.sound("1000 one", span(5, 9)));
    let kind = LayerKind::Comp { comp: inner };
    let mut waves = Waves::new(Arc::new(Files::default()));
    let mut is_new = |s: &Scene| {
        let working = waves.of_layer(&s.input(), &kind).working;
        done(&mut waves, &s.input(), &kind);
        working
    };
    assert!(is_new(&s));
    s.edit(|e| {
        e.layer(clip)?.source_start = 1.0;
        Ok(())
    });
    assert!(is_new(&s), "another part of the file");
    s.edit(|e| {
        let prop = e.layer(clip)?.params.get_mut("volume").unwrap();
        let source = Address::layer(source, "volume");
        prop.drivers.push(Driver { component: None, source, source_component: None });
        Ok(())
    });
    assert!(is_new(&s), "it follows something");
    s.volume(source, -10.0);
    assert!(is_new(&s), "what it follows changed");
    s.volume(other, -10.0);
    assert!(!is_new(&s), "nobody follows that one");
    s.edit(|e| {
        let prop = e.layer(source)?.params.get_mut("volume").unwrap();
        prop.expression = Some(Expression { source: "x".into(), refs: Vec::new(), enabled: true, seed: None });
        Ok(())
    });
    assert!(is_new(&s), "code");
    s.volume(other, -20.0);
    assert!(is_new(&s), "code can ask for anything");
}

#[test]
fn a_file_that_comes_back_is_seen_in_the_comps_too() {
    let mut s = Scene::new(Fps::FPS_25, 250);
    let inner = s.edit(|e| Ok(e.add_comp(Name::own("Inner"), [64, 64], Fps::FPS_25, Frame(20))));
    let media = s.file("1000 one");
    s.layer(inner, LayerKind::Audio { media }, span(0, 20));
    let kind = LayerKind::Comp { comp: inner };
    let files = Arc::new(Files::default());
    files.away.store(true, Ordering::Relaxed);
    let mut waves = Waves::new(files.clone());
    let state = done(&mut waves, &s.input(), &kind);
    assert_eq!((state.fault, state.wave.unwrap().peak(0.1, 0.5).height()), (Some(missing()), 0.0));
    files.away.store(false, Ordering::Relaxed);
    waves.look_again(s.store.project().media_item(media).unwrap());
    let state = done(&mut waves, &s.input(), &kind);
    assert_eq!((state.fault, state.wave.unwrap().peak(0.1, 0.5).height()), (None, 1.0));
}

#[test]
fn a_length_that_can_not_be_true_is_a_fault_and_not_a_crash() {
    let wave = Wave::build(Rate::HZ_48000, u64::MAX, |_, _| Ok::<_, MediaError>(()));
    assert!(matches!(wave, Err(MediaError::Damaged(_))));
    let mut s = Scene::new(Fps::FPS_25, 250);
    let comp = s.comp;
    let long = s.store.edit("range", Place::default(), |e| {
        e.comp(comp)?.range = span(0, 1_000_000_000_000);
        Ok(())
    });
    assert!(long.is_err());
}
