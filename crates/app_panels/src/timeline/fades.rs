//! Fades on the clips: a dark corner over a line, a round handle in each upper corner for how long, a small one on the
//! line for how it bends, and a diamond at a cut for how long two clips go over into each other.

use super::clips::Lit;
use super::hand::{Doing, Hand};
use super::sight::{Clip, Sight};
use super::volume::beside_pointer;
use app_commands::fade_cmds::can_fade;
use app_commands::{App, OnFade, TimelineTool};
use app_project::{EditError, End, Fade, LayerId};
use app_time::Frame;
use app_ui_kit::paint::{above, diamond};
use app_ui_kit::{Color32, Desk, Painter, Pos2, Rect, Shape, Stroke, Ui, numbers, pos2, tokens};

/// Nearer to straight than this it is straight.
const STRAIGHT: f64 = 0.06;

struct Handle {
    on: OnFade,
    at: Pos2,
    /// Which way makes it longer.
    way: i64,
}

/// What he has taken hold of.
#[derive(Debug, Clone, PartialEq)]
pub struct Grip {
    on: OnFade,
    layers: Vec<LayerId>,
    way: i64,
    /// How long it was.
    was: Frame,
    /// Where the line may stand: the bottom and the top of the clip.
    room: [f32; 2],
    /// Where the handle stood, for what can snap.
    pub held: Option<Frame>,
    /// It can not be as long as he wants.
    stuck: bool,
}

/// The clips a handle is about.
pub fn layers(on: OnFade) -> impl Iterator<Item = LayerId> {
    let [first, second] = match on {
        OnFade::Long(layer, _) | OnFade::Bend(layer, _) => [Some(layer), None],
        OnFade::Cross([from, to]) => [Some(from), Some(to)],
    };
    first.into_iter().chain(second)
}

/// All handles on the clips that can be seen.
fn all(app: &App, sight: &Sight) -> Vec<Handle> {
    let mut out = Vec::new();
    let has_room = |c: &&Clip| {
        let [wide, high] = tokens::FADE_LEAST;
        !c.locked && c.rect.width() >= wide && c.rect.height() - c.low >= high && can_fade(app, &c.layer)
    };
    for clip in sight.clips.iter().filter(has_room).filter(|c| c.rect.intersects(sight.room)) {
        let (rect, layer) = (clip.rect.with_max_y(clip.rect.bottom() - clip.low), &clip.layer);
        let low = rect.bottom() - tokens::FADE_INSET;
        if let Some(cross) = sight.comp.cross_into(layer).filter(|_| clip.ends[0]) {
            for (frame, way) in [(cross.span.start, -1), (cross.span.end, 1)] {
                let at = pos2(sight.at(frame) - way as f32 * tokens::FADE_BEND, low);
                out.push(Handle { on: OnFade::Cross([cross.from, layer.id]), at, way });
            }
        }
        let (fades, crossed) = (layer.fades_now(), [sight.comp.cross_into(layer), sight.comp.cross_out_of(layer)]);
        for (end, way) in [(End::Start, 1), (End::Finish, -1)] {
            let i = usize::from(end == End::Finish);
            if !clip.ends.get(i).is_some_and(|e| *e) || crossed.get(i).is_some_and(Option::is_some) {
                continue;
            }
            let (fade, edge) = (fades.at(end), if end == End::Start { rect.left() } else { rect.right() });
            let wide = (fade.long.0 as f64 * sight.view.scale) as f32;
            // In the corner it stands beside the end, so that the end can still be taken under it.
            let at = pos2(edge + way as f32 * wide.max(tokens::FADE_INSET), rect.top() + tokens::FADE_INSET);
            out.push(Handle { on: OnFade::Long(layer.id, end), at, way });
            if wide >= tokens::FADE_BENDS {
                let at = pos2(edge + way as f32 * wide / 2.0, height(rect, fade.shape(0.5)));
                out.push(Handle { on: OnFade::Bend(layer.id, end), at, way });
            }
        }
        // The clip that begins right where this one ends, in the same row.
        let next = |c: &&Clip| {
            c.layer.track == layer.track
                && c.layer.span.start == layer.span.end
                && c.rect.y_range() == clip.rect.y_range()
                && c.ends[0]
        };
        if let Some(next) = sight.clips.iter().filter(|_| clip.ends[1]).find(next).filter(has_room) {
            out.push(Handle { on: OnFade::Cross([layer.id, next.layer.id]), at: pos2(rect.right(), low), way: 0 });
        }
    }
    out
}

fn nearest(app: &App, sight: &Sight, to: Pos2) -> Option<Handle> {
    let far = |h: &Handle| h.at.distance(to);
    let is_seen = app.session.timeline.tool == TimelineTool::Select && sight.room.contains(to);
    let handles = if is_seen { all(app, sight) } else { Vec::new() };
    handles.into_iter().filter(|h| far(h) <= tokens::FADE_HIT).min_by(|a, b| far(a).total_cmp(&far(b)))
}

pub fn hit(app: &App, sight: &Sight, to: Pos2) -> Option<OnFade> {
    nearest(app, sight, to).map(|h| h.on)
}

pub fn take(app: &App, sight: &Sight, on: OnFade, to: Pos2) -> Option<Grip> {
    let handle = nearest(app, sight, to).filter(|h| h.on == on)?;
    let layer = sight.comp.layer(layers(on).last()?)?;
    let rect = sight.clips.iter().find(|c| c.layer.id == layer.id)?.rect;
    let (layers, was, held) = match on {
        OnFade::Long(id, end) => {
            let long = layer.fades_now().at(end).long;
            let at = if end == End::Start { layer.span.start + long } else { layer.span.end - long };
            (app.faded_with(id), long, Some(at))
        }
        OnFade::Bend(id, _) => (app.faded_with(id), Frame(0), None),
        OnFade::Cross([from, to]) => {
            let span = sight.comp.cross_into(layer).map(|c| c.span);
            let at = span.map_or(layer.span.start, |s| if handle.way > 0 { s.end } else { s.start });
            (vec![from, to], span.map_or(Frame(0), |s| s.end - s.start), Some(at))
        }
    };
    Some(Grip { on, layers, way: handle.way, was, room: [rect.bottom(), rect.top()], held, stuck: false })
}

impl Grip {
    pub fn pull(&mut self, app: &mut App, sight: &Sight, to: Pos2, by: Frame) -> Result<(), EditError> {
        match self.on {
            OnFade::Long(_, end) => app.pull_fades(&self.layers, end, Frame(self.way * by.0)),
            OnFade::Bend(_, end) => {
                let [bottom, top] = self.room;
                let bend = Fade::bend_at(f64::from((bottom - to.y) / (bottom - top)));
                app.bend_fades(&self.layers, end, if bend.abs() < STRAIGHT { 0.0 } else { bend })
            }
            OnFade::Cross(two) => {
                // From a plain cut it is the same which way he goes.
                let far = if self.way == 0 { by.0.abs() } else { self.way * by.0 };
                if far == 0 && !app.store.is_dragging() {
                    return Ok(());
                }
                let wanted = Frame((self.was.0 + 2 * far).max(0));
                app.pull_cross(two, wanted)?;
                self.stuck = self.long(app).is_some_and(|long| wanted > long + Frame(sight.frames(1.0) as i64));
                Ok(())
            }
        }
    }

    fn long(&self, app: &App) -> Option<Frame> {
        let comp = app.comp()?;
        match self.on {
            OnFade::Long(layer, end) => Some(comp.layer(layer)?.fades_now().at(end).long),
            OnFade::Bend(..) => None,
            OnFade::Cross([_, to]) => {
                Some(comp.cross_into(comp.layer(to)?).map_or(Frame(0), |c| c.span.end - c.span.start))
            }
        }
    }

    /// `1.04 s · 26 f`
    pub fn words(&self, app: &App) -> String {
        let (Some(long), Some(comp)) = (self.long(app), app.comp()) else { return String::new() };
        let seconds = numbers::shown(comp.fps.seconds(long), 2);
        let [s, f] = ["unit.seconds", "unit.frames"].map(app_labels::text);
        format!("{seconds} {s} \u{b7} {} {f}", long.0)
    }
}

/// So much is there, so high up on the clip.
fn height(rect: Rect, share: f64) -> f32 {
    rect.bottom() - tokens::HAIRLINE - share as f32 * (rect.height() - 2.0 * tokens::HAIRLINE)
}

/// The line of a fade from one side to the other. `up` = it goes up to the right.
fn line(rect: Rect, fade: Fade, up: bool) -> Vec<Pos2> {
    let steps = (rect.width() / tokens::CURVE_STEP).ceil().clamp(1.0, 200.0);
    let at = |i: i32| {
        let along = i as f32 / steps;
        let share = fade.shape(f64::from(if up { along } else { 1.0 - along }));
        pos2(rect.left() + rect.width() * along, height(rect, share))
    };
    (0..=steps as i32).map(at).collect()
}

/// The fades themselves, under the name.
pub fn on_clip(painter: &Painter, sight: &Sight, clip: &Clip) {
    let (rect, layer) = (clip.rect.with_max_y(clip.rect.bottom() - clip.low), &clip.layer);
    let stroke = Stroke::new(tokens::LEVEL_LINE, tokens::TEXT);
    let slope = |part: Rect, fade: Fade, up: bool| {
        let line = line(part, fade, up);
        painter.add(above(&line, part.top(), tokens::faded(tokens::bg(), tokens::FADE_SHADE)));
        painter.add(Shape::line(line, stroke));
    };
    let (fades, [start, end]) = (layer.fades_now(), [layer.span.start, layer.span.end].map(|f| sight.at(f)));
    let wide = |fade: Fade| (fade.long.0 as f64 * sight.view.scale) as f32;
    let cross = sight.comp.cross_into(layer).filter(|_| clip.ends[0]);
    if let Some(cross) = cross {
        let part = rect.with_max_x(sight.at(cross.span.end));
        painter.rect_filled(part, tokens::SQUARE, tokens::faded(tokens::bg(), tokens::CROSS_SHADE));
        painter.add(Shape::line(line(part, fades.start, true), stroke));
        // What goes is what the other leaves.
        let goes = line(part, fades.start, true).into_iter().map(|p| pos2(p.x, rect.top() + rect.bottom() - p.y));
        painter.add(Shape::line(goes.collect(), stroke));
    } else if fades.start.long > Frame(0) {
        slope(rect.with_min_x(start).with_max_x(start + wide(fades.start)), fades.start, true);
    }
    if fades.finish.long > Frame(0) {
        slope(rect.with_min_x(end - wide(fades.finish)).with_max_x(end), fades.finish, false);
    }
}

/// On picked clips, on the one the pointer is on, and what he holds.
pub fn handles(ui: &Ui, app: &App, sight: &Sight, hand: &Hand, lit: &Lit) {
    let held = match hand.doing() {
        Some(Doing::Fade(grip)) => Some(grip),
        None if app.session.timeline.tool == TimelineTool::Select => None,
        _ => return,
    };
    let painter = ui.painter();
    for handle in all(app, sight) {
        let is_held = held.is_some_and(|g| g.on == handle.on && (g.way == handle.way || g.way == 0));
        let near = |l: LayerId| lit.over == Some(l) || sight.clip(l).is_some_and(|c| c.picked);
        let is_lit = is_held || lit.fade == Some(handle.on);
        if !is_lit && (held.is_some() && !held.is_some_and(|g| g.on == handle.on) || !layers(handle.on).any(near)) {
            continue;
        }
        let stuck = is_held && held.is_some_and(|g| g.stuck);
        let fill = match () {
            () if stuck => tokens::DANGER,
            () if is_lit => tokens::accent(),
            () => tokens::TEXT,
        };
        draw(painter, &handle, fill, if is_lit { 2.0 * tokens::HAIRLINE } else { 0.0 });
    }
}

fn draw(painter: &Painter, handle: &Handle, fill: Color32, more: f32) {
    let edge = Stroke::new(tokens::LEVEL_LINE, tokens::bg());
    match handle.on {
        OnFade::Cross(_) => diamond(painter, handle.at, tokens::FADE_HANDLE + more, fill, edge),
        OnFade::Long(..) => {
            painter.circle(handle.at, (tokens::FADE_HANDLE + more) / 2.0, fill, edge);
        }
        OnFade::Bend(..) => {
            painter.circle(handle.at, (tokens::FADE_BEND + more) / 2.0, fill, edge);
        }
    }
}

/// How long it is, beside the pointer while he drags.
pub fn says(ui: &Ui, desk: &Desk, hand: &Hand) {
    if let Some(Doing::Fade(grip)) = hand.doing() {
        let words = grip.words(&desk.app);
        if !words.is_empty() {
            beside_pointer(ui, &words);
        }
    }
}
