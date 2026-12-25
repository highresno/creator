//! The clips and what is on them.

use super::markers;
use super::ruler::ticks;
use super::sight::{Clip, Sight, drawings};
use super::waves;
use crate::thumb::thumb;
use app_commands::cuts::End;
use app_project::{Key, KeyId, Layer, LayerKind, Project, Span, Thing};
use app_time::{Fps, Frame};
use app_ui_kit::icons::icon;
use app_ui_kit::paint::{across, diamond, hairline, hatch, standing_line};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Color32, Context, Desk, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, rename, small_pictures, vec2,
};
use std::collections::BTreeSet;
use std::path::Path;

/// What the pointer does to how clips look.
#[derive(Debug, Default)]
pub struct Lit {
    pub over: Option<app_project::LayerId>,
    /// The end a press would take.
    pub end: Option<(app_project::LayerId, End)>,
    /// The keyframe under the pointer.
    pub key: Option<KeyId>,
    /// These show the time of their own source and not their name.
    pub ruled: BTreeSet<app_project::LayerId>,
}

pub fn draw(ui: &mut Ui, desk: &mut Desk, sight: &Sight, clip: &Clip, lit: &Lit) {
    let (rect, layer) = (clip.rect, &clip.layer);
    if !rect.intersects(ui.clip_rect()) {
        return;
    }
    let shade = |c: Color32| if clip.muted { tokens::faded(c, tokens::DISABLED) } else { c };
    let seen = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let over = lit.over == Some(layer.id);
    let label = layer.color.as_deref().and_then(tokens::label).or_else(|| own_color(ui.ctx(), desk, layer));
    ground(ui.painter(), clip, label, over, shade);
    without_source(&seen, desk, sight, clip);
    if matches!(layer.kind, LayerKind::Audio { .. } | LayerKind::Video { .. }) {
        waves::draw(ui, desk, sight, layer, rect.shrink(tokens::HAIRLINE), true);
    }
    if lit.ruled.contains(&layer.id) {
        source_ruler(&seen, sight, layer, rect);
    } else {
        contents(ui, desk, sight, clip, shade);
    }
    sum_keys(&seen, desk, sight, clip);
    let on_clip = drawings(layer).iter().filter(|k| layer.span.contains(k.frame));
    for key in on_clip {
        drawing(&seen, desk, key, sight.at(key.frame), rect, lit.key == Some(key.id));
    }
    for marker in layer.shown_markers() {
        // One on its first frame has half of its sign before it.
        let room = rect.with_min_x(rect.left() - tokens::MARKER / 2.0);
        app_ui_kit::panel::inside(ui, room, "markers", |ui| {
            markers::draw(ui, desk, marker, sight.marker(marker, rect), true);
        });
    }
    if let Some((_, end)) = lit.end.filter(|(l, _)| *l == layer.id) {
        trim_light(&seen, rect, end);
    }
}

/// The colour of a clip he has given none: of its picture, or of what it is. That of a film is the colour of the whole
/// film, so it stays the same when he trims or slips it.
fn own_color(ctx: &Context, desk: &Desk, layer: &Layer) -> Option<Color32> {
    let kind = match layer.kind {
        LayerKind::Image { .. } | LayerKind::Video { .. } | LayerKind::Audio { .. } | LayerKind::Comp { .. } => {
            tokens::kind(layer.kind.code())
        }
        _ => return None,
    };
    let picture = || matches!(layer.kind, LayerKind::Image { .. } | LayerKind::Video { .. }).then_some(layer.id);
    let of_film = || match layer.kind {
        LayerKind::Video { media } => {
            small_pictures::film_color(ctx, desk, desk.app.store.project().media_item(media)?)
        }
        _ => None,
    };
    let main = || of_film().or_else(|| desk.thumbs.get(picture()?)?.main);
    desk.app.preferences.auto_layer_colors.then(|| main().unwrap_or(kind))
}

fn ground(painter: &Painter, clip: &Clip, label: Option<Color32>, over: bool, shade: impl Fn(Color32) -> Color32) {
    let raised = tokens::surface_raised();
    let fill = match (label, clip.picked, over) {
        (Some(label), true, _) => tokens::mix(label, tokens::LABEL_PICKED, raised),
        (Some(label), false, _) => tokens::mix(label, tokens::LABEL_FILL, raised),
        (None, true, _) => tokens::mix(tokens::ACCENT, tokens::CLIP_SELECTED_FILL, raised),
        (None, false, true) => tokens::surface_overlay(),
        (None, false, false) => raised,
    };
    let edge = match (clip.picked, clip.active, label) {
        (true, true, _) => Stroke::new(2.0, tokens::TEXT),
        (true, false, _) => Stroke::new(2.0, tokens::ACCENT),
        (_, _, Some(label)) => hairline(tokens::mix(label, tokens::LABEL_EDGE, raised)),
        _ => hairline(tokens::BORDER_CONTROL),
    };
    painter.rect_filled(clip.rect, tokens::SQUARE, shade(fill));
    let edge = Stroke::new(edge.width, shade(edge.color));
    painter.rect_stroke(clip.rect, tokens::SQUARE, edge, StrokeKind::Inside);
}

/// What of the clip lies before its source begins or after it ends: nothing new is seen or heard there.
fn beyond_source(project: &Project, fps: Fps, layer: &Layer) -> [Option<Span>; 2] {
    let Some(long) = project.source_seconds(layer) else { return [None; 2] };
    let span = layer.span;
    // As a frame that is partly there still shows something.
    let at = |seconds: f64| {
        let frames = (seconds - layer.source_start) * fps.per_second();
        (span.start + Frame((frames - 1e-3).ceil() as i64)).clamp(span.start, span.end)
    };
    let (begins, ends) = (at(0.0), at(long));
    let part = |start: Frame, end: Frame| (start < end).then_some(Span { start, end });
    [part(span.start, begins), part(ends, span.end)]
}

fn without_source(painter: &Painter, desk: &Desk, sight: &Sight, clip: &Clip) {
    let inside = clip.rect.shrink(tokens::HAIRLINE);
    for part in beyond_source(desk.app.store.project(), sight.comp.fps, &clip.layer).into_iter().flatten() {
        let place = Rect::from_x_y_ranges(sight.at(part.start)..=sight.at(part.end), inside.y_range());
        hatch(painter, place.intersect(inside));
    }
}

/// From the left edge to the first sign.
const SIGNS: f32 = tokens::SPACE_1 + tokens::HAIRLINE;

/// Where its small picture is. Text has none: letters could not be read this small. Nor has a
/// sound: its waveform is on the clip.
pub fn thumb_place(clip: &Clip, row: f32) -> Option<Rect> {
    let signs = if clip.layer.parent.is_some() { 2.0 } else { 1.0 };
    let left = clip.rect.left() + SIGNS + signs * (tokens::ICON_SMALL + tokens::SPACE_2);
    let side = tokens::CONTROL * row / tokens::TRACK;
    let place = Rect::from_min_size(pos2(left, clip.rect.center().y - side / 2.0), vec2(side, side));
    (!matches!(clip.layer.kind, LayerKind::Text | LayerKind::Audio { .. })).then_some(place)
}

fn file_of<'a>(desk: &'a Desk, layer: &Layer) -> Option<&'a Path> {
    let (LayerKind::Image { media } | LayerKind::Video { media } | LayerKind::Audio { media }) = layer.kind else {
        return None;
    };
    desk.app.store.project().media_item(media).map(|m| Path::new(&*m.path))
}

/// What kind it is, whether it follows another layer, a small picture, whether its file is gone, and the name.
fn contents(ui: &mut Ui, desk: &mut Desk, sight: &Sight, clip: &Clip, shade: impl Fn(Color32) -> Color32) {
    let (rect, layer) = (clip.rect, &clip.layer);
    let middle = rect.center().y;
    let kind = format!("command.media.{}", layer.kind.code());
    let mut left = rect.left() + SIGNS;
    app_ui_kit::panel::inside(ui, rect, "contents", |ui| {
        for sign in [Some(kind.as_str()), layer.parent.map(|_| "command.layer.parent")].into_iter().flatten() {
            let at = pos2(left + tokens::ICON_SMALL / 2.0, middle);
            icon(ui.painter(), sign, at, tokens::ICON_SMALL, shade(tokens::TEXT_MUTED));
            left += tokens::ICON_SMALL + tokens::SPACE_2;
        }
        if let Some(small) = thumb_place(clip, sight.view.row) {
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(if clip.muted { tokens::DISABLED } else { 1.0 });
            thumb(&painter, desk, layer, small, false);
            left = small.right() + tokens::SPACE_2;
        }
        let is_missing = file_of(desk, layer).is_some_and(|path| desk.app.files.is_missing(path));
        if is_missing {
            icon(
                ui.painter(),
                "warning",
                pos2(left + tokens::ICON_SMALL / 2.0, middle),
                tokens::ICON_SMALL,
                tokens::DANGER,
            );
            left += tokens::ICON_SMALL + tokens::SPACE_2;
        }
        let color = if is_missing { tokens::DANGER } else { tokens::TEXT };
        let words = rect.with_min_x(left).with_max_x(rect.right() - tokens::SPACE_1);
        rename::name(ui, desk, Thing::Layer(layer.id), words, Type::Small, shade(color));
    });
}

/// Where a layer has keys, whatever they are for: along the bottom, over the name and the small picture. Only to look at: open its rows to move them.
fn sum_keys(painter: &Painter, desk: &Desk, sight: &Sight, clip: &Clip) {
    let layer = &clip.layer;
    let own: BTreeSet<_> = drawings(layer).iter().map(|k| k.id).collect();
    let props = layer.param_sets().flat_map(|set| set.iter()).flat_map(|(_, prop)| &prop.keys);
    let frames: BTreeSet<Frame> = props.filter(|k| !own.contains(&k.id)).map(|k| k.frame).collect();
    let low = clip.rect.bottom() - tokens::KEY_SIZE_SUM / 2.0 - 2.0 * tokens::HAIRLINE;
    for frame in frames.into_iter().filter(|f| *f >= layer.span.start && *f <= layer.span.end) {
        let at = pos2(sight.at(frame), low.max(clip.rect.center().y));
        let fill = tokens::faded(tokens::TEXT, tokens::KEY_SUM_FILL);
        diamond(painter, at, tokens::KEY_SIZE_SUM, fill, Stroke::NONE);
        if frame == desk.app.session.frame {
            now_line(painter, at, tokens::KEY_SIZE_SUM);
        }
    }
}

fn now_line(painter: &Painter, at: Pos2, size: f32) {
    diamond(painter, at, size + 3.0 * tokens::HAIRLINE, Color32::TRANSPARENT, hairline(tokens::TEXT));
}

/// A key he can take hold of. `inside` = within its clip, where it does something.
pub fn draw_key(painter: &Painter, desk: &Desk, key: &Key, at: Pos2, over: bool, inside: bool) {
    let size = tokens::KEY_SIZE_ROW;
    let picked = desk.app.session.keys.contains(&key.id);
    let (color, quiet) =
        if inside { (tokens::KEY, tokens::KEY_QUIET) } else { (tokens::KEY_OUT, tokens::KEY_OUT_QUIET) };
    let fill = match (picked, over) {
        (true, _) => color,
        (_, true) => tokens::TEXT,
        _ => tokens::mix(color, quiet, tokens::surface_raised()),
    };
    diamond(painter, at, size, fill, hairline(tokens::surface()));
    if key.frame == desk.app.session.frame {
        now_line(painter, at, size);
    }
}

/// A drawing of a paint layer: a mark on the clip that reaches down to its edge.
fn drawing(painter: &Painter, desk: &Desk, key: &Key, x: f32, rect: Rect, over: bool) {
    let half = tokens::KEY_SIZE * tokens::DRAWING_WIDTH / 2.0;
    let top = rect.top() + rect.height() * tokens::DRAWING_TOP;
    let mark = Rect::from_min_max(pos2(x - half, top), pos2(x + half, rect.bottom() - tokens::HAIRLINE));
    let fill = match (desk.app.session.keys.contains(&key.id), over) {
        (true, _) => tokens::KEY,
        (_, true) => tokens::TEXT,
        _ => tokens::mix(tokens::TEXT, tokens::DRAWING_QUIET, tokens::surface_raised()),
    };
    painter.rect_filled(mark, tokens::RADIUS_SMALL, fill);
}

/// The end lights up, so he sees that a drag here cuts and does not move.
fn trim_light(painter: &Painter, rect: Rect, end: End) {
    let (lit, off) = (tokens::faded(tokens::ACCENT, tokens::CLIP_SELECTED_FILL), Color32::TRANSPARENT);
    let (bar, glow) = (tokens::TRIM_BAR, tokens::TRIM_GLOW);
    let bar = match end {
        End::Start => {
            painter.add(across(rect.with_max_x(rect.left() + glow), &[lit, off]));
            rect.with_max_x(rect.left() + bar)
        }
        End::Finish => {
            painter.add(across(rect.with_min_x(rect.right() - glow), &[off, lit]));
            rect.with_min_x(rect.right() - bar)
        }
    };
    painter.rect_filled(bar, tokens::SQUARE, tokens::ACCENT);
}

/// The time in its own source. A still counts from its own beginning.
pub fn source_ruler(painter: &Painter, sight: &Sight, layer: &Layer, rect: Rect) {
    let fps = sight.comp.fps;
    let has_time = matches!(layer.kind, LayerKind::Video { .. } | LayerKind::Audio { .. } | LayerKind::Comp { .. });
    let first = if has_time { layer.source_start * fps.per_second() } else { 0.0 };
    let seen = rect.intersect(sight.room);
    if seen.width() < 1.0 {
        return;
    }
    let from = first + sight.frame(seen.left()) - layer.span.start.0 as f64;
    ticks(painter, seen, (from, sight.view.scale), fps.timecode_base(), tokens::TEXT, rect.center().y);
}

/// Where the razor would cut.
pub fn razor_line(painter: &Painter, x: f32, rect: Rect) {
    standing_line(painter, x, rect.top(), rect.bottom(), tokens::TEXT);
}
