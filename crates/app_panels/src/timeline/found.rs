//! What a tool or a box he draws takes.

use super::sight::Sight;
use super::view::nearest;
use super::volume;
use super::ways::Ways;
use app_commands::cuts::End;
use app_commands::{App, best_snap};
use app_project::{Key, KeyId, LayerId, Span};
use app_time::Frame;
use app_ui_kit::{Context, Pos2, Rect, keys, pos2, tokens};

/// The end an edit tool takes.
pub fn nearer_end(sight: &Sight, span: Span, x: f32) -> End {
    let at = sight.frame(x);
    if at - (span.start.0 as f64) < span.end.0 as f64 - at { End::Start } else { End::Finish }
}

/// Where the razor cuts, and which clips: all of the picked ones when it is one of them, with Shift every clip there.
pub fn razor(ctx: &Context, app: &App, sight: &Sight, at: Pos2) -> Option<(Frame, Vec<LayerId>)> {
    let mut frame = nearest(sight.frame(at.x));
    if keys::in_steps(ctx)
        && let Some((_, to)) = best_snap(&[frame], &app.snap_targets(|_| true), sight.frames(tokens::SNAP))
    {
        frame = to;
    }
    let clip = sight.clip_at(at).map(|c| c.layer.id);
    let wanted = |id: LayerId| match clip {
        _ if keys::fine(ctx) => true,
        Some(clip) if app.session.picked.contains(&clip) => app.session.picked.contains(&id),
        clip => clip == Some(id),
    };
    let inside = |c: &&super::sight::Clip| c.layer.span.has_inside(frame);
    let cut: Vec<_> = sight.layers.iter().filter(|c| !c.locked && wanted(c.layer.id)).filter(inside).collect();
    let hit = keys::fine(ctx) || cut.iter().any(|c| Some(c.layer.id) == clip);
    (hit && !cut.is_empty()).then(|| (frame, cut.iter().map(|c| c.layer.id).collect()))
}

/// The clips a box touches, and the keys in it: on the rows of values, and the drawings on paint clips.
pub fn in_box(sight: &Sight, drawn: Rect) -> (Vec<LayerId>, Vec<(LayerId, KeyId)>) {
    let clips = sight.layers.iter().filter(|c| !c.locked && c.rect.intersects(drawn)).map(|c| c.layer.id);
    let flat = sight.values().filter(|(clip, at, strip)| {
        !clip.locked && strip.intersects(drawn) && !sight.lines().any(|(_, line, _)| line == *at)
    });
    let rows = flat.flat_map(|(clip, at, strip)| {
        let ways = sight.prop(clip, at).filter(|_| !sight.project.is_fixes(at)).and_then(|p| Ways::of(sight, p));
        // Along a low row he need not aim.
        let is_low = strip.height() < tokens::LEVEL_LEAST;
        let place = move |n, key: &Key| {
            let y = if is_low { strip.center().y } else { Ways::stand(ways.as_ref(), strip, n) };
            pos2(sight.at(key.frame), y)
        };
        let all = sight.keys(clip, at).iter().enumerate();
        all.filter(move |(n, k)| drawn.contains(place(*n, k))).map(|(_, k)| (clip.layer.id, k.id))
    });
    let on_lines = sight.lines().filter(|(clip, ..)| !clip.locked).flat_map(|(clip, at, strip)| {
        let inside = move |k: &&Key| drawn.contains(volume::place(sight, k, strip));
        sight.keys(clip, at).iter().filter(inside).map(|k| (clip.layer.id, k.id))
    });
    let own = sight.layers.iter().filter(|c| c.rect.intersects(drawn)).map(|c| (c, sight.drawings(&c.layer)));
    let inside = |k: &&Key| drawn.x_range().contains(sight.at(k.frame));
    let keys = own.filter(|(clip, _)| !clip.locked);
    let keys = keys.flat_map(|(clip, all)| all.iter().filter(inside).map(|k| (clip.layer.id, k.id)));
    (clips.collect(), keys.chain(rows).chain(on_lines).collect())
}
