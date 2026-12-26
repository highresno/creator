//! From what he paints to the finished frames, through the helper as in the app. The helper is this program, started
//! again. The parts with the real models run where they are: see `src/model/tests.rs`.

#![cfg(test)]

use app_cutout::{CUTOUT, CutoutFault, CutoutLink, CutoutSetup, CutoutState, WithCutouts};
use app_media::MediaError;
use app_project::content::{HintStroke, HintWay, Hints};
use app_project::{
    Address, CompId, Family, ItemId, LayerKind, MediaFacts, MediaKind, Name, Place, Span, Store, Thing, Value,
};
use app_render::{Cover, CoverAsk, MediaPictures, NoMedia};
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    if app_cutout::help() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    a_film_that_is_gone(folder.path());
    println!("a film that is gone: ok");
    let Some(test) = std::env::var_os("CUTOUT_TEST").map(PathBuf::from) else {
        println!("no CUTOUT_TEST: not tested with the real models");
        return;
    };
    from_paint_to_frames(folder.path(), &test);
    println!("from paint to frames: ok");
}

struct Bench {
    store: Store,
    comp: CompId,
    part: ItemId,
    link: Arc<CutoutLink>,
}

impl Bench {
    fn new(setup: CutoutSetup, film: &Path, [first, last]: [i64; 2]) -> Self {
        let mut store = Store::default();
        let facts = MediaFacts {
            kind: MediaKind::Video,
            size: [960, 540],
            fps: Some(Fps::FPS_25),
            seconds: 2.0,
            has_sound: false,
        };
        let made = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [960, 540], Fps::FPS_25, Frame(50));
            let media = e.add_media("film", &film.to_string_lossy(), facts);
            let track = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(last + 1) };
            let layer = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
            e.trim_start(layer, Frame(first))?;
            let mask = e.add_mask(comp, Name::own("Mask"), Some(layer))?;
            let part = e.add_item(Thing::Mask(mask), Family::Shape, CUTOUT)?;
            let at = Address::new(Thing::Item(part), "layer");
            e.change_value(&at, Frame(0), &Value::Ref(Some(Thing::Layer(layer))), false)?;
            Ok((comp, part))
        });
        let (comp, part) = made.unwrap();
        Self { store, comp, part, link: Arc::new(CutoutLink::start(setup).unwrap()) }
    }

    fn set(&mut self, param: &str, value: &Value) {
        let at = Address::new(Thing::Item(self.part), param);
        self.store.edit("test", Place::default(), |e| e.change_value(&at, Frame(0), value, false)).unwrap();
        self.link.follow(self.store.project(), Some((self.comp, Frame(20))), false, 0);
    }

    fn hints(&self) -> Arc<Hints> {
        match &self.store.project().prop(&Address::new(Thing::Item(self.part), "hints")).unwrap().base {
            Value::Hints(hints) => hints.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn paint(&mut self, frame: i64, out: bool, points: &[[f64; 2]]) {
        let mut hints = Hints::clone(&self.hints());
        hints.paint(HintStroke { frame, out, size: 30.0, points: points.to_vec() }, vec![]);
        self.set("hints", &Value::Hints(hints.into()));
    }

    fn wait(&self) -> CutoutState {
        let began = Instant::now();
        loop {
            match self.link.state(self.part) {
                Some(state @ (CutoutState::Ready | CutoutState::Failed(_))) => return state,
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
            assert!(began.elapsed() < Duration::from_secs(900), "it never ends");
        }
    }

    fn cover(&self, frame: i64, edge: &str, waits: bool) -> Option<Result<Arc<Cover>, MediaError>> {
        let files: Arc<dyn MediaPictures> = if waits { Arc::new(Strict) } else { Arc::new(NoMedia) };
        let item = self.store.project().media().next().unwrap().clone();
        let ask = CoverAsk { item: &item, hints: &self.hints(), edge, frame: Frame(frame) };
        WithCutouts::new(files, self.link.clone()).cover(&ask)
    }
}

struct Strict;

impl MediaPictures for Strict {
    fn picture(&self, _: &app_project::MediaItem, _: Frame) -> Option<Result<Arc<app_media::Picture>, MediaError>> {
        None
    }
    fn is_strict(&self) -> bool {
        true
    }
}

fn setup(folder: PathBuf) -> CutoutSetup {
    CutoutSetup::new(folder, 1 << 30, std::env::current_exe().ok())
}

fn a_film_that_is_gone(folder: &Path) {
    let mut bench = Bench::new(setup(folder.join("gone")), &folder.join("no film"), [0, 9]);
    assert_eq!(bench.link.state(bench.part), None, "he has not painted yet");
    assert!(bench.cover(3, "hair", false).is_none());
    bench.paint(3, false, &[[100.0, 100.0]]);
    assert!(matches!(bench.wait(), CutoutState::Failed(CutoutFault::Film(_))));
    let Some(Err(MediaError::NotMade { code, .. })) = bench.cover(3, "hair", true) else { panic!("it is not told") };
    assert_eq!(code, "error.cutout.film");
}

fn from_paint_to_frames(folder: &Path, test: &Path) {
    let setup = CutoutSetup {
        runtime: Some(test.join("runtime")),
        models: Some(test.join("models")),
        longest: Some(960),
        ..setup(folder.join("frames"))
    };
    let mut bench = Bench::new(setup, &test.join("film.mp4"), [8, 16]);
    let began = Instant::now();
    bench.paint(12, false, &[[342.0, 150.0], [340.0, 235.0]]);
    let first = bench.cover(9, "hair", true).unwrap().unwrap();
    assert_eq!(first.size, [960, 544]);
    assert_eq!(bench.wait(), CutoutState::Ready);
    println!("nine frames with hair: {:?}", began.elapsed());
    let all = |bench: &Bench, edge: &str| -> Vec<_> {
        (8..=16).map(|frame| bench.cover(frame, edge, false).unwrap().unwrap()).collect()
    };
    let before = all(&bench, "hair");
    picture(test, "hair", &before);

    // A correction changes what comes after it and nothing else.
    bench.paint(15, true, &[[232.0, 368.0], [262.0, 360.0]]);
    assert_eq!(bench.wait(), CutoutState::Ready);
    let after = all(&bench, "hair");
    assert_eq!(before[..7], after[..7]);
    assert_ne!(before[7], after[7]);
    picture(test, "corrected", &after);

    // Worked out again from there towards the first stroke, with a piece put right by hand: what is past the two is left.
    let mut hints = Hints::clone(&bench.hints());
    let fixed = HintStroke { frame: 15, out: true, size: 60.0, points: vec![[340.0, 150.0], [340.0, 235.0]] };
    assert!(hints.run(15, HintWay::Back, vec![Arc::new(fixed)]));
    bench.set("hints", &Value::Hints(hints.into()));
    assert_eq!(bench.wait(), CutoutState::Ready);
    let again = all(&bench, "hair");
    assert_eq!((&after[..=4], &after[8]), (&again[..=4], &again[8]));
    assert!((5..8).all(|n| after[n] != again[n]));
    picture(test, "again", &again);
    // And a stroke in it is the start of its own.
    bench.paint(14, false, &[[342.0, 150.0], [340.0, 235.0]]);
    assert_eq!(bench.wait(), CutoutState::Ready);
    let painted = all(&bench, "hair");
    let same = [0, 1, 2, 3, 4, 5, 7, 8].into_iter().all(|n| painted[n] == again[n]);
    assert!(same && painted[6] != again[6]);
    picture(test, "painted", &painted);

    for edge in ["soft", "sharp"] {
        bench.set("cutout_edge", &Value::Choice(edge.into()));
        assert_eq!(bench.wait(), CutoutState::Ready);
        picture(test, edge, &all(&bench, edge));
    }
    println!("all of it: {:?}", began.elapsed());
}

/// To look at: the covers under each other.
fn picture(folder: &Path, name: &str, covers: &[Arc<Cover>]) {
    let [width, height] = covers[0].size;
    let mut out = format!("P5 {width} {} 255\n", height as usize * covers.len()).into_bytes();
    covers.iter().for_each(|c| out.extend(&c.alpha));
    std::fs::write(folder.join(format!("{name}.pgm")), out).unwrap();
}
