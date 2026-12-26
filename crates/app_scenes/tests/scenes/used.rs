//! Which frames of the scenes a film needs. No 3D program is needed for these.

use app_project::{CompId, LayerKind, MediaKind, Name, Place, ScenePass, Span, Store};
use app_scenes::{SceneFacts, runs};
use app_time::{Fps, Frame};
use std::path::Path;

fn span(start: i64, end: i64) -> Span {
    Span { start: Frame(start), end: Frame(end) }
}

fn shot(first: i64, last: i64, fps: Fps) -> SceneFacts {
    SceneFacts { name: "Shot".into(), cameras: vec![], size: [1920, 1080], fps, first, last, clear: false, agx: false }
}

fn film(
    change: impl FnOnce(&mut app_project::Edit<'_>, CompId) -> Result<(), app_project::EditError>,
) -> (Store, CompId) {
    let mut store = Store::default();
    let comp = store.edit("comp.new", Place::default(), |e| {
        let comp = e.add_comp(Name::own("Film"), [1920, 1080], Fps::FPS_25, Frame(100));
        change(e, comp)?;
        Ok(comp)
    });
    (store, comp.unwrap())
}

#[test]
fn trims_cuts_mutes_and_passes_count() {
    let (store, comp) = film(|e, comp| {
        let add = |pass| shot(1001, 1200, Fps::FPS_25).media(Path::new("a.blend"), None, pass);
        let media = e.add_scenes(vec![add(ScenePass::Picture), add(ScenePass::Depth)], None, 0);
        let track = e.comp(comp)?.tracks[0].id;
        let kind = |i: usize| LayerKind::Video { media: media[i] };
        // 10 frames from the 50th on, 5 from the start, one more pass of the first, and one that is muted.
        let a = e.add_layer(comp, track, span(0, 10), kind(0), Name::Word("test".into()))?;
        e.layer(a)?.source_start = 2.0;
        e.add_layer(comp, track, span(20, 25), kind(0), Name::Word("test".into()))?;
        let depth = e.add_layer(comp, track, span(0, 3), kind(1), Name::Word("test".into()))?;
        e.layer(depth)?.source_start = 2.0;
        let muted = e.add_layer(comp, track, span(30, 90), kind(0), Name::Word("test".into()))?;
        e.layer(muted)?.muted = true;
        Ok(())
    });
    let all = runs(store.project(), comp, span(0, 100));
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].scene(), all[0].camera()), ("Shot", None));
    assert_eq!(all[0].ranges(), [1001..=1005, 1051..=1060]);
    assert_eq!(all[0].passes.iter().map(|p| p.code()).collect::<Vec<_>>(), ["picture", "depth"]);
    assert_eq!(runs(store.project(), comp, span(5, 22))[0].ranges(), [1001..=1002, 1056..=1060]);
}

#[test]
fn a_scene_inside_a_comp_in_another_rate_is_found() {
    let film_rate = Fps::new(24000, 1001).unwrap();
    let (store, comp) = film(|e, comp| {
        let new = shot(1, 48, film_rate).media(Path::new("a.blend"), Some("Low".into()), ScenePass::Picture);
        assert_eq!(new.0.facts.kind, MediaKind::Video);
        let media = e.add_scenes(vec![new], None, 0)[0];
        let inner = e.add_comp(Name::own("Inner"), [640, 360], film_rate, Frame(48));
        let inside = e.comp(inner)?.tracks[0].id;
        e.add_layer(inner, inside, span(0, 48), LayerKind::Video { media }, Name::Word("test".into()))?;
        let track = e.comp(comp)?.tracks[0].id;
        e.add_layer(comp, track, span(0, 25), LayerKind::Comp { comp: inner }, Name::Word("test".into()))?;
        Ok(())
    });
    let all = runs(store.project(), comp, span(0, 100));
    // One second of 25 is one second of 23.976: the frame that begins just after it is not seen.
    assert_eq!((all[0].camera(), all[0].ranges()), (Some("Low"), std::iter::once(1..=24).collect()));
}
