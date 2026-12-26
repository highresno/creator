//! What is heard, sample by sample.

use crate::common::{Files, SECONDS, Scene, content, missing, span};
use app_audio::{BLOCK, MixInput, Mixer, Rate, Stereo};
use app_project::{Address, ClipTime, Driver, End, Eval, Expression, Expressions, LayerKind, Name, Value};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;
use std::sync::Arc;

const FPS: Fps = Fps::FPS_25;
/// Sample moments in a frame.
const F: i64 = 1920;

fn mix_at(input: &MixInput, rate: Rate, from: i64, count: usize) -> Vec<f32> {
    let mut out: Vec<Stereo> = vec![[9.0; 2]; count];
    let faults = Mixer::new(Arc::new(Files::default()), rate).mix(input, from, &mut out);
    assert!(faults.is_empty(), "{faults:?}");
    assert!(out.iter().all(|s| s[0] == s[1]), "the files here are mono");
    out.iter().map(|s| s[0]).collect()
}

fn mix(input: &MixInput, from: i64, count: usize) -> Vec<f32> {
    mix_at(input, Rate::HZ_48000, from, count)
}

fn close(a: f32, b: f64) -> bool {
    (f64::from(a) - b).abs() < 1e-4
}

#[test]
fn a_clip_begins_and_ends_on_its_very_sample() {
    let mut s = Scene::new(FPS, 250);
    let clip = s.sound("48000 count", span(10, 20));
    s.edit(|e| {
        e.layer(clip)?.source_start = 2.0;
        Ok(())
    });
    let sound = mix(&s.input(), 9 * F, 12 * F as usize);
    for (i, sample) in sound.iter().enumerate() {
        let at = i as i64 + 9 * F;
        let inside = (10 * F..20 * F).contains(&at);
        let wanted = if inside { content("x count", 48_000, (at - 10 * F + 96_000) as u64) } else { 0.0 };
        assert_eq!(*sample, wanted, "at {at}");
    }
}

#[test]
fn any_piece_sounds_the_same_as_in_the_whole() {
    let mut s = Scene::new(Fps::new(30_000, 1001).unwrap(), 250);
    let clip = s.sound("44100 tone", span(3, 40));
    let at = Address::layer(clip, "volume");
    s.edit(|e| {
        for (frame, value) in [(5, 0.0), (20, -30.0), (30, 6.0)] {
            e.add_key(&at, Frame(frame))?;
            e.set_key(&at, Frame(frame), &Value::Number(value))?;
        }
        Ok(())
    });
    let input = s.input();
    let whole = mix(&input, 0, 70_000);
    assert!(whole.iter().any(|x| x.abs() > 0.4));
    for (from, count) in [(1, 1), (5000, 333), (1023, 2), (30_001, 5000), (1024, BLOCK)] {
        assert_eq!(mix(&input, from, count), whole[from as usize..from as usize + count], "{count} from {from}");
    }
}

#[test]
fn a_cut_can_not_be_heard() {
    // A rate that needs working out, and a comp rate whose frames begin between two samples.
    let fps = Fps::new(30_000, 1001).unwrap();
    let whole = {
        let mut s = Scene::new(fps, 250);
        s.sound("44100 tone", span(0, 60));
        mix(&s.input(), 0, 60_000)
    };
    let mut s = Scene::new(fps, 250);
    s.sound("44100 tone", span(0, 17));
    let second = s.sound("44100 tone", span(17, 60));
    s.edit(|e| {
        e.layer(second)?.source_start = fps.seconds(Frame(17));
        Ok(())
    });
    let cut = mix(&s.input(), 0, 60_000);
    let worst = whole.iter().zip(&cut).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
}

#[test]
fn volume_is_in_decibel_and_the_lowest_is_silence() {
    let mut s = Scene::new(FPS, 250);
    let clip = s.sound("48000 one", span(0, 250));
    for (decibel, wanted) in [(0.0, 1.0), (-6.0206, 0.5), (6.0206, 2.0), (-60.0, 0.0), (-59.0, 0.001_122)] {
        s.volume(clip, decibel);
        assert!(mix(&s.input(), 0, 100).iter().all(|x| close(*x, wanted)), "{decibel}");
    }
}

#[test]
fn volume_follows_its_keys_evenly() {
    let mut s = Scene::new(FPS, 250);
    let clip = s.sound("48000 one", span(0, 250));
    let at = Address::layer(clip, "volume");
    s.edit(|e| {
        for (frame, value) in [(10, 0.0), (20, -20.0)] {
            e.add_key(&at, Frame(frame))?;
            e.set_key(&at, Frame(frame), &Value::Number(value))?;
        }
        Ok(())
    });
    let sound = mix(&s.input(), 0, 30 * F as usize);
    let at = |frame: f64| sound[(frame * F as f64) as usize];
    assert!(close(at(5.0), 1.0) && close(at(25.0), 0.1));
    assert!(close(at(15.0), 10_f64.powf(-0.5)), "halfway in decibel");
    let jump = sound.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f32::max);
    assert!(jump < 3e-4, "steps would be heard as a rattle: {jump}");
}

#[test]
fn a_volume_that_follows_or_is_worked_out_by_code_is_heard() {
    struct Half;
    impl Expressions for Half {
        fn run(
            &self,
            _: &Eval<'_>,
            _: &Address,
            _: &Expression,
            _: &Value,
            _: f64,
        ) -> Result<Value, app_project::Fault> {
            Ok(Value::Number(-6.0206))
        }
    }
    let mut s = Scene::new(FPS, 250);
    let (source, clip) = (s.sound("48000 one", span(0, 5)), s.sound("48000 one", span(5, 10)));
    s.volume(source, -20.0);
    let (from, to) = (Address::layer(source, "volume"), Address::layer(clip, "volume"));
    s.edit(|e| {
        let layer = e.layer(clip)?;
        let prop = layer.params.get_mut(to.param.as_str()).unwrap();
        prop.drivers.push(Driver { component: None, source: from, source_component: None });
        Ok(())
    });
    assert!(close(mix(&s.input(), 6 * F, 1)[0], 0.1));
    s.edit(|e| {
        let layer = e.layer(clip)?;
        let prop = layer.params.get_mut(to.param.as_str()).unwrap();
        prop.expression = Some(Expression { source: "x".into(), refs: Vec::new(), enabled: true, seed: None });
        Ok(())
    });
    let input = MixInput { expressions: Some(Arc::new(Half)), ..s.input() };
    assert!(close(mix(&input, 6 * F, 1)[0], 0.5));
}

#[test]
fn mute_sound_off_track_mute_and_solo_are_heard() {
    let mut s = Scene::new(FPS, 250);
    let (a, b) = (s.sound("48000 one", span(0, 250)), s.sound("48000 one", span(0, 250)));
    s.volume(b, -6.0206);
    let heard = |s: &Scene| f64::from(mix(&s.input(), 5000, 1)[0]);
    assert!((heard(&s) - 1.5).abs() < 1e-4, "both together, also above full");
    s.edit(|e| {
        e.layer(a)?.muted = true;
        Ok(())
    });
    assert!((heard(&s) - 0.5).abs() < 1e-4);
    s.edit(|e| {
        (e.layer(a)?.muted, e.layer(a)?.sound_off) = (false, true);
        Ok(())
    });
    assert!((heard(&s) - 0.5).abs() < 1e-4);
    s.edit(|e| {
        e.layer(a)?.sound_off = false;
        Ok(())
    });
    let solo = MixInput { solo: Some(BTreeSet::from([a])), ..s.input() };
    assert!(close(mix(&solo, 5000, 1)[0], 1.0));
    let none = MixInput { solo: Some(BTreeSet::new()), ..s.input() };
    assert!(close(mix(&none, 5000, 1)[0], 0.0));
    let track = s.track(s.comp);
    s.edit(|e| e.track(track).map(|t| t.muted = true));
    assert!(heard(&s).abs() < 1e-9);
}

#[test]
fn a_comp_in_a_comp_is_heard_at_its_own_time_and_volume() {
    let mut s = Scene::new(FPS, 250);
    let inner = s.edit(|e| Ok(e.add_comp(Name::own("Inner"), [64, 64], Fps::new(50, 1).unwrap(), Frame(100))));
    s.edit(|e| {
        e.comp(inner)?.range = span(20, 60);
        Ok(())
    });
    let media = s.file("48000 count");
    // In the inner comp from frame 30: 10 frames of 50 = 0.2 s after its range begins.
    let clip = s.layer(inner, LayerKind::Audio { media }, span(30, 100));
    let layer = s.layer(s.comp, LayerKind::Comp { comp: inner }, span(5, 100));
    s.volume(layer, -6.0206);
    s.volume(clip, 6.0206);
    let sound = mix(&s.input(), 0, 60 * F as usize);
    let (first, end) = ((5 * F + 9600) as usize, (5 * F) as usize + 38_400);
    for (i, sample) in sound.iter().enumerate() {
        let inside = (first..end).contains(&i);
        let wanted = if inside { content("x count", 48_000, (i - first) as u64) } else { 0.0 };
        assert!(close(*sample, f64::from(wanted)), "at {i}: {sample}, not {wanted}");
    }
    // Solo out here says nothing about the layers in there.
    let solo = MixInput { solo: Some(BTreeSet::from([layer])), ..s.input() };
    assert_eq!(mix(&solo, 0, 60 * F as usize), sound);
}

#[test]
fn it_stays_in_step_with_the_picture_for_hours() {
    for (num, den) in [(24_000, 1001), (30_000, 1001), (25, 1)] {
        let fps = Fps::new(num, den).unwrap();
        let mut s = Scene::new(fps, 2_000_000);
        s.sound("48000 clicks", span(0, 2_000_000));
        for hz in [48_000, 44_100, 96_000] {
            let rate = Rate::new(hz).unwrap();
            for second in [0_i64, 1, 3600, 35_999] {
                // The click at this second of the file must be heard at this second, on the frame that is shown then.
                let at = second * i64::from(hz);
                let from = (at - 200).max(0);
                let sound = mix_at(&s.input(), rate, from, 400);
                let loudest = (0..400).max_by(|a, b| sound[*a].total_cmp(&sound[*b])).unwrap();
                assert_eq!(from + loudest as i64, at, "{fps:?}, {hz}, second {second}");
                assert_eq!(rate.frame_at(at, fps), fps.frame_at(second as f64));
            }
        }
    }
}

#[test]
fn a_file_that_can_not_be_read_is_told_and_the_rest_is_heard() {
    let mut s = Scene::new(FPS, 250);
    let gone = s.file("gone");
    s.layer(s.comp, LayerKind::Audio { media: gone }, span(0, 250));
    s.sound("48000 one", span(0, 250));
    let mut out = vec![[0.0; 2]; 10];
    let faults = Mixer::new(Arc::new(Files::default()), Rate::HZ_48000).mix(&s.input(), 0, &mut out);
    assert_eq!(faults.into_iter().collect::<Vec<_>>(), [(gone, missing())]);
    assert!(out.iter().all(|x| *x == [1.0; 2]));
}

#[test]
fn before_the_beginning_and_after_the_end_of_a_file_is_silence() {
    let mut s = Scene::new(FPS, 250);
    let clip = s.sound("48000 one", span(0, 250));
    let mut start = |seconds| {
        s.edit(|e| {
            e.layer(clip)?.source_start = seconds;
            Ok(())
        });
        mix(&s.input(), 0, 200)
    };
    let before = start(-100.0 / 48_000.0);
    assert!(before[..100].iter().all(|x| *x == 0.0) && before[100..].iter().all(|x| *x == 1.0));
    let after = start(SECONDS as f64 - 100.0 / 48_000.0);
    assert!(after[..100].iter().all(|x| *x == 1.0) && after[100..].iter().all(|x| *x == 0.0));
    assert!(start(1e300).iter().all(|x| *x == 0.0), "far away is not a crash");
}

#[test]
fn a_damaged_file_costs_only_its_own_sound() {
    let mut s = Scene::new(FPS, 250);
    let broken = s.file("48000 panic");
    s.layer(s.comp, LayerKind::Audio { media: broken }, span(0, 5));
    s.sound("48000 one", span(0, 5));
    for path in ["48000 damaged", "48000 damaged_down"] {
        let clip = s.sound(path, span(5, 10));
        s.volume(clip, 12.0);
    }
    let mut out = vec![[0.0; 2]; 10 * F as usize];
    let faults = Mixer::new(Arc::new(Files::default()), Rate::HZ_48000).mix(&s.input(), 0, &mut out);
    assert_eq!(faults.into_keys().collect::<Vec<_>>(), [broken]);
    assert!(out[..5 * F as usize].iter().all(|x| *x == [1.0; 2]));
    assert!(out.iter().flatten().all(|x| x.is_finite()), "it would stay in the sound card for ever");
}

/// Magnus's machine is far faster than this one; here it must still be many times quicker than playing.
#[test]
fn forty_clips_that_need_another_rate_are_mixed_faster_than_they_play() {
    let mut s = Scene::new(FPS, 250);
    for _ in 0..40 {
        s.sound("44100 one", span(0, 250));
    }
    // The best of some: other work on the machine only ever makes it slower.
    let once = || {
        let start = std::time::Instant::now();
        mix(&s.input(), 0, 48_000);
        start.elapsed()
    };
    let took = (0..6).map(|_| once()).min().unwrap();
    println!("1 s of 40 clips took {took:?}");
    assert!(took.as_millis() < 700, "{took:?}");
}

/// A tone that lasts five seconds, with this time.
fn timed(path: &str, points: &[[f64; 3]]) -> Vec<f32> {
    let mut s = Scene::new(FPS, 250);
    let clip = s.sound(path, span(0, 125));
    let time = ClipTime::through(points).unwrap();
    s.edit(|e| e.set_clip_time(clip, &time, None));
    mix(&s.input(), 0, 240_000)
}

#[test]
fn another_speed_is_heard_as_another_pitch_and_backwards_from_the_end() {
    let crossings = |sound: &[f32]| sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as i64;
    for (speed, wanted) in [(0.5, 220), (2.0, 880), (-1.0, 440)] {
        let from = if speed < 0.0 { 10.0 } else { 0.0 };
        let sound = timed("48000 tone", &[[0.0, from, 0.0], [5.0, from + 5.0 * speed, 0.0]]);
        let heard = crossings(&sound[48_000..96_000]);
        assert!((heard - wanted).abs() < 3, "{speed}: {heard}");
    }
    let back = timed("48000 clicks", &[[0.0, 2.5, 0.0], [5.0, 0.0, 0.0]]);
    let loudest = (24_000..72_000).max_by(|a, b| back[*a].total_cmp(&back[*b])).unwrap();
    assert!((loudest as i64 - 48_000).abs() < 4, "second 2 at half speed from 2.5: {loudest}");
}

#[test]
fn a_freeze_is_silent_and_neither_that_nor_a_jump_clicks() {
    let sound = timed(
        "48000 tone",
        &[[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 1.0, 0.0], [3.0, 2.0, 0.0], [3.0, 7.3003, 0.0], [5.0, 9.3003, 0.0]],
    );
    let is_heard = |from: usize| sound[from..from + 4800].iter().any(|s| s.abs() > 0.4);
    assert!(is_heard(40_000) && is_heard(110_000) && is_heard(150_000));
    assert!(sound[50_000..94_000].iter().all(|s| s.abs() < 1e-4), "it stands still");
    // The tone itself goes up to 0.029 from one sample to the next.
    let most = sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(most < 0.06, "{most}");
}

#[test]
fn sound_fades_with_the_clip_and_goes_over_into_the_next() {
    let mut s = Scene::new(FPS, 250);
    let clip = s.sound("48000 one", span(0, 100));
    s.edit(|e| {
        e.set_fade(clip, End::Start, Frame(10))?;
        e.set_fade(clip, End::Finish, Frame(20))
    });
    let input = s.input();
    let plain = f64::from(mix(&input, 50 * F, 1)[0]);
    assert!(plain.abs() > 0.1);
    let at = |frame: i64| f64::from(mix(&input, frame * F, 1)[0]) / plain;
    for (frame, loud) in [(0, 0.0), (5, 0.5), (10, 1.0), (80, 1.0), (90, 0.5), (99, 0.05)] {
        assert!((at(frame) - loud).abs() < 1e-3, "{frame}: {}", at(frame));
    }

    let mut s = Scene::new(FPS, 250);
    let [first, second] = [span(0, 50), span(50, 100)].map(|on| s.sound("48000 one", on));
    s.edit(|e| {
        let track = e.layer(first)?.track;
        e.to_track(second, track)?;
        e.layer(second)?.source_start = 1.0;
        e.set_cross(first, second, Frame(20))
    });
    let middle = f64::from(mix(&s.input(), 50 * F, 1)[0]) / plain;
    assert!((middle - 2.0 * 0.5_f64.sqrt()).abs() < 1e-3, "both are there with half the power: {middle}");
}
