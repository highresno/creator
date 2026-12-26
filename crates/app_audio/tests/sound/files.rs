//! Real files, all the way into a mix.

use crate::common::{Scene, span};
use app_audio::{FileSounds, Mixer, Rate, SoundSource, Stereo};
use app_media::{MediaError, SoundReader};
use app_project::{LayerKind, MediaItem};
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A 16-bit stereo WAV: left counts up, right counts down.
fn write_wav(path: &Path, moments: u32) {
    let sizes = [36 + moments * 4, 16, 48_000, 192_000, moments * 4].map(u32::to_le_bytes);
    let [riff, fmt, rate, bytes, data] = &sizes;
    let kind = [1_u16, 2].map(u16::to_le_bytes).concat();
    let depth = [4_u16, 16].map(u16::to_le_bytes).concat();
    let mut file = [b"RIFF", &riff[..], b"WAVEfmt ", fmt, &kind, rate, bytes, &depth, b"data", data].concat();
    for i in 0..moments {
        let value = count(i64::from(i));
        file.extend([value, -value].map(i16::to_le_bytes).concat());
    }
    std::fs::write(path, file).unwrap();
}

fn count(at: i64) -> i16 {
    (at % 32_749) as i16
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("app_audio-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_file_is_heard_sample_for_sample_also_from_many_places_at_once() {
    let folder = folder("places");
    let path = folder.join("count.wav");
    write_wav(&path, 480_000);
    let mut s = Scene::new(Fps::FPS_25, 250);
    // Twelve clips of the same file, each from another place: more than there are files kept open.
    let starts: Vec<i64> = (0..12).map(|i| i * 17).collect();
    for start in &starts {
        let clip = s.sound(path.to_str().unwrap(), span(0, 20));
        s.edit(|e| {
            e.layer(clip)?.source_start = Fps::FPS_25.seconds(Frame(*start));
            Ok(())
        });
        s.volume(clip, -40.0);
    }
    let mut out: Vec<Stereo> = vec![[0.0; 2]; 20 * 1920];
    let faults = Mixer::new(Arc::new(FileSounds::default()), Rate::HZ_48000).mix(&s.input(), 0, &mut out);
    assert!(faults.is_empty(), "{faults:?}");
    for (i, [left, right]) in out.iter().enumerate() {
        let sum: f64 = starts.iter().map(|s| f64::from(count(s * 1920 + i as i64)) / 32_768.0 / 100.0).sum();
        assert!((f64::from(*left) - sum).abs() < 1e-5 && (left + right).abs() < 1e-5, "at {i}: {left}, not {sum}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn packed_sound_of_a_film_is_the_same_in_the_mix_as_in_the_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app_media/tests/files/h264_groups.mov");
    let mut reader = SoundReader::open(&path).unwrap();
    let (hz, width) = (reader.facts().rate, reader.facts().channels.len());
    let mut whole = vec![0.0; width * hz as usize / 2];
    reader.read(0, &mut whole).unwrap();
    assert!(whole.iter().any(|x| x.abs() > 0.01), "there is something to hear");
    let mut s = Scene::new(Fps::FPS_25, 250);
    s.sound(path.to_str().unwrap(), span(0, 250));
    let mut out: Vec<Stereo> = vec![[0.0; 2]; hz as usize / 2];
    let mut mixer = Mixer::new(Arc::new(FileSounds::default()), Rate::new(hz).unwrap());
    // Backwards, piece by piece: every one of them is a jump.
    for (i, piece) in out.chunks_mut(5000).enumerate().collect::<Vec<_>>().into_iter().rev() {
        assert!(mixer.mix(&s.input(), i as i64 * 5000, piece).is_empty());
    }
    let end = usize::try_from(reader.facts().moments).unwrap().min(out.len());
    for (i, (heard, there)) in out.iter().zip(whole.chunks(width)).take(end).enumerate() {
        assert!((heard[0] - there[0]).abs() < 1e-4, "at {i}: {heard:?}, not {there:?}");
    }
}

#[test]
fn a_missing_file_is_asked_for_once_until_it_is_looked_at_again() {
    let folder = folder("missing");
    let path = folder.join("late.wav");
    let mut s = Scene::new(Fps::FPS_25, 250);
    let media = s.file(path.to_str().unwrap());
    let item: Arc<MediaItem> = Arc::clone(s.store.project().media_item(media).unwrap());
    let files = FileSounds::default();
    assert!(matches!(files.facts(&item), Err(MediaError::Missing(_))));
    write_wav(&path, 4800);
    assert!(files.facts(&item).is_err(), "it does not ask the disk for every piece");
    files.forget(&item);
    assert_eq!(files.facts(&item).unwrap().moments, 4800);
    assert!(s.store.project().has_sound(&LayerKind::Audio { media }));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_folder_with_a_sound_that_was_heard_can_be_moved() {
    let folder = folder("moved");
    let (from, to) = (folder.join("a"), folder.join("b"));
    std::fs::create_dir(&from).unwrap();
    let path = from.join("count.wav");
    write_wav(&path, 4800);
    let mut s = Scene::new(Fps::FPS_25, 250);
    let media = s.file(path.to_str().unwrap());
    let item: Arc<MediaItem> = Arc::clone(s.store.project().media_item(media).unwrap());
    let files = FileSounds::default();
    let mut out = [0.0; 200];
    files.read(&item, 0, &mut out).unwrap();
    files.hold(std::slice::from_ref(&from));
    files.read(&item, 100, &mut out).unwrap();
    // Windows says no here when anything in it is open.
    std::fs::rename(&from, &to).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}
