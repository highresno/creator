//! Projects with films, sounds, scenes and cutouts in them.

use app_commands::{App, OnTime, Pointer, Pressed, Registry, ViewTool};
use app_cutout::{CutoutLink, CutoutSetup};
use app_path::{Form, NewShape, add_shape};
use app_project::content::{FoundPose, Path, Trace};
use app_project::schema::TRACED;
use app_project::{
    Address, ClipTime, FileAbout, LayerKind, MediaFacts, MediaKind, Name, NewMedia, ScenePass, SceneSource, Span,
    Thing, Value,
};
use app_scenes::{SceneLink, SceneProgram, SceneSetup};
use app_time::Frame;
use std::sync::Arc;

/// Clips with only sound, one after the other from frame 100, on the first track of the open comp.
pub fn add_sounds(app: &mut App, count: i64) {
    let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
    let facts = MediaFacts { kind: MediaKind::Audio, size: [0, 0], fps: None, seconds: 9.0, has_sound: true };
    let place = app.place();
    app.store
        .edit("add", place, |e| {
            let kind = LayerKind::Audio { media: e.add_media("a.wav", "a.wav", facts) };
            (0..count).try_for_each(|i| {
                let span = Span { start: Frame(100 + 20 * i), end: Frame(110 + 20 * i) };
                e.add_layer(comp, track, span, kind.clone(), Name::Source).map(|_| ())
            })
        })
        .unwrap();
}

/// A film, a still picture and a sound in the Media panel.
pub fn add_files(app: &mut App) -> Vec<Thing> {
    add_these(app, &[("sea.mov", MediaKind::Video), ("sea.png", MediaKind::Image), ("sea.wav", MediaKind::Audio)])
}

pub fn add_these(app: &mut App, files: &[(&str, MediaKind)]) -> Vec<Thing> {
    let file = |&(path, kind): &(&str, MediaKind)| {
        let size = if kind == MediaKind::Audio { [0, 0] } else { [1920, 1080] };
        let facts = MediaFacts { kind, size, fps: None, seconds: 3.0, has_sound: kind != MediaKind::Image };
        NewMedia { path: path.into(), facts, about: FileAbout::default(), color_profile: None }
    };
    let files = files.iter().map(file).collect();
    let made = app.store.edit("add", app.place(), |e| Ok(e.add_files(files, None, 0))).unwrap();
    made.into_iter().map(Thing::Media).collect()
}

/// A film that is not on the disk.
pub fn add_film(app: &mut App) {
    add_films(app, 1);
}

/// So many clips of it, one after the other, all picked.
pub fn add_films(app: &mut App, count: i64) {
    let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
    let facts = MediaFacts {
        kind: MediaKind::Video,
        size: [64, 36],
        fps: Some(app_time::Fps::FPS_25),
        seconds: 2.0,
        has_sound: false,
    };
    let made = app.store.edit("add", app.place(), |e| {
        let media = e.add_media("gone", "/nowhere/gone.mov", facts);
        let span = |n: i64| Span { start: Frame(20 * n), end: Frame(20 * n + 10) };
        let clip = |n| e.add_layer(comp, track, span(n), LayerKind::Video { media }, Name::Source);
        (0..count).map(clip).collect::<Result<Vec<_>, _>>()
    });
    app.pick(made.unwrap());
}

/// So many clips of it over each other, which begin at half speed, and all are picked. The playhead is on them.
pub fn add_timed(app: &mut App, count: i64) {
    let time = ClipTime::through(&[[0.0, 0.0, 0.0], [1.0, 0.5, 0.0], [2.0, 2.5, 0.0], [3.0, 1.0, 0.0]]).unwrap();
    add_over(app, count, None, Some(&time));
    let per_second = app.comp().unwrap().fps.per_second();
    app.go_to(Frame((per_second * 1.5).round() as i64));
}

pub fn add_over(app: &mut App, count: i64, fps: Option<app_time::Fps>, time: Option<&ClipTime>) {
    let comp = app.comp().unwrap().id;
    let facts = MediaFacts { kind: MediaKind::Video, size: [64, 36], fps, seconds: 9.0, has_sound: false };
    let made = app.store.edit("add", app.place(), |e| {
        let media = e.add_media("gone", "/nowhere/gone.mov", facts);
        let clips = (0..count).map(|_| {
            let track = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(10) };
            let clip = e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)?;
            time.map_or(Ok(()), |time| e.set_clip_time(clip, time, None))?;
            Ok(clip)
        });
        clips.collect::<Result<Vec<_>, _>>()
    });
    app.pick(made.unwrap());
}

fn paint_a_cutout(app: &mut App) {
    app.session.view_tool = ViewTool::Cutout;
    let at = Pointer { at: [960.0, 540.0], pixel: 1.0, pressure: 1.0, held: Default::default() };
    let Pressed::Drag(drag) = app.tool_press(at, None).unwrap() else { panic!("he can not paint") };
    drag.end(app).unwrap();
    app.session.view_tool = ViewTool::Select;
}

/// So many films over each other, all picked, each with a cutout he began in its frame 5. The playhead is on frame 8.
pub fn add_cutouts(app: &mut App, count: i64) {
    let fps = app.comp().unwrap().fps;
    add_over(app, count, Some(fps), None);
    let all: Vec<_> = app.selected().iter().map(|l| l.id).collect();
    app.go_to(Frame(5));
    for layer in &all {
        app.pick([*layer]);
        paint_a_cutout(app);
    }
    app.pick(all);
    app.go_to(Frame(8));
}

/// The second point of the first picked clip, or of all of them.
pub fn pick_time_points(app: &mut App, all: bool) {
    let layers: Vec<_> = app.selected().iter().map(|l| l.id).collect();
    for layer in layers.into_iter().take(if all { usize::MAX } else { 1 }) {
        app.pick_time(layer, 1, true);
    }
}

/// The pointer is on what the first picked clip skips.
pub fn point_at_the_jump(app: &mut App) {
    let layer = app.selected()[0].id;
    app.session.pointed.time = Some((layer, OnTime::Line { stretch: 1, at: 1.0 }));
}

pub fn add_cutout(app: &mut App) {
    add_film(app);
    let folder = std::env::temp_dir().join(format!("every_command_cutouts_{}", std::process::id()));
    let link = Arc::new(CutoutLink::start(CutoutSetup::new(folder, 0, None)).unwrap());
    app.cutouts.start(link.clone());
    paint_a_cutout(app);
    app.look_after_files();
    while !link.has_failed() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    app.look_after_files();
}

/// Two layers that show 3D scenes, and a way to a 3D program that is not there.
pub fn add_scenes(app: &mut App) {
    let folder = std::env::temp_dir().join(format!("every_command_{}", std::process::id()));
    let program = Some(SceneProgram::at(folder.join("none")));
    let link = SceneLink::start(SceneSetup { folder, signs: None, program, most_bytes: 0 }).unwrap();
    app.scenes.start(Arc::new(link), Arc::new(|| {}));
    let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
    let facts = MediaFacts { kind: MediaKind::Video, size: [64, 36], fps: None, seconds: 2.0, has_sound: false };
    let file = NewMedia { path: "a.blend".into(), facts, about: FileAbout::default(), color_profile: None };
    let source = |scene: &str| SceneSource { scene: scene.into(), camera: None, pass: ScenePass::Picture, first: 1 };
    let new = ["One", "Two"].map(|s| (file.clone(), source(s))).to_vec();
    let made = app.store.edit("add", app.place(), |e| {
        let media = e.add_scenes(new, None, 0);
        let layers = media.into_iter().zip([0, 20]).map(|(media, start)| {
            let span = Span { start: Frame(start), end: Frame(start + 10) };
            e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)
        });
        layers.collect::<Result<Vec<_>, _>>()
    });
    app.pick(made.unwrap());
}

pub fn handed_out(app: &mut App) {
    let installed = Some((app_update::Channel::Experimental, "a1".into()));
    app.updates = app_update::Updates::only_showing(app_update::Look { installed, ..Default::default() });
}

pub fn lock_first(app: &mut App) {
    let track = app.comp().unwrap().tracks[0].id;
    app.store.edit("lock", app.place(), |e| e.track(track).map(|t| t.locked = true)).unwrap();
}

/// A film with so many tracks on it, all picked, each with a shape he drew in its frame 5. `is_followed` = they are known
/// in all of it, and put right in frame 9. The playhead is on frame 7.
pub fn add_traces(app: &mut App, count: i64, is_followed: bool) {
    let fps = app.comp().unwrap().fps;
    add_over(app, 1, Some(fps), None);
    let film = app.selected()[0].id;
    let mut all = Vec::new();
    app.go_to(Frame(5));
    for _ in 0..count {
        app.pick([film]);
        Registry::default().run("trace.new", app).unwrap();
        let trace = app.session.active.unwrap();
        let new = NewShape {
            form: Form::Ellipse,
            position: [30.0, 20.0],
            path: Path::default(),
            size: [40.0, 30.0],
            look: Vec::new(),
        };
        let still = app_geom::Mat3::IDENTITY.into();
        let found = (0..10).filter(|f| is_followed && ![5, 9].contains(f));
        let known = Trace {
            base: Some(5),
            anchors: (9..10).filter(|_| is_followed).map(|f| (f, still)).collect(),
            found: found.map(|f| (f, FoundPose { at: still, sure: 1.0 })).collect(),
            surface: None,
        };
        let at = Address::layer(trace, TRACED);
        app.store
            .edit("draw", app.place(), |e| {
                add_shape(e, Thing::Layer(trace), new)?;
                e.change_value(&at, Frame(0), &Value::Trace(known.into()), false)
            })
            .unwrap();
        all.push(trace);
    }
    app.pick(all);
    app.session.view_tool = ViewTool::Select;
    app.go_to(Frame(7));
}

/// The last he did was to move a corner of a track with the keys.
pub fn add_nudged_corner(app: &mut App) {
    add_traces(app, 1, true);
    app.session.trace_corner = Some(1);
    Registry::default().run("nudge.left", app).unwrap();
}

pub fn add_locked_cutouts(app: &mut App) {
    add_cutouts(app, 2);
    Registry::default().run("cutout.lock", app).unwrap();
}

/// He stands before where he painted.
pub fn add_cutouts_ahead(app: &mut App) {
    add_cutouts(app, 2);
    app.go_to(Frame(2));
}
