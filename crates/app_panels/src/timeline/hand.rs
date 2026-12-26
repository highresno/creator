//! What he is doing with the pointer among the clips: from the press, or from a command, until it is kept or dropped.
//! Everything is counted from where it began, so nothing is lost on the way.

use super::rows::Rows;
use super::sight::{Hit, Sight};
use super::view::nearest;
use super::{cutout_rows, time_row, volume};
use app_commands::cuts::{Becomes, Cut, End, at_source_end, plan};
use app_commands::{App, Clip, OnTime, Picked, PickedKey, Shift, Snap, TimelineTool, best_snap};
use app_project::{Address, Axis, Key, KeyId, LayerId, MarkerId, Span, Thing};
use app_time::Frame;
use app_ui_kit::modal::{Modal, Step};
use app_ui_kit::{Context, Desk, PointerButton, Pos2, Rect, carry, keys, tokens};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
pub enum Doing {
    /// `was` = where the clips stood, with the track counted from the lowest.
    Move {
        layers: Vec<LayerId>,
        was: Vec<(Span, usize)>,
        last: Shift,
    },
    /// The clips stay, copies come.
    Copy {
        layers: Vec<LayerId>,
        was: Vec<(Span, usize)>,
        last: Shift,
    },
    Keys(Vec<PickedKey>),
    /// Points on the line of a volume: in time, and up and down.
    Points {
        keys: Vec<PickedKey>,
        grip: Grip,
    },
    /// The line itself, between two points. The time is where he took it, also between two frames.
    Line {
        frame: f64,
        grip: Grip,
    },
    /// Something in the row with the time of a clip.
    Time(time_row::Grip),
    /// `far` = pixels from the playhead to where he began.
    Scale {
        keys: Vec<PickedKey>,
        far: f32,
    },
    Markers(Vec<MarkerId>),
    /// Their length.
    Stretch(Vec<MarkerId>),
    /// The clips are drawn as they will be and change when he lets go.
    Cut {
        layers: Vec<LayerId>,
        cut: Cut,
        plan: Vec<Becomes>,
        /// The clip he took hold of.
        held: LayerId,
        /// The ends that stand still because their source has no more.
        stopped: Vec<(LayerId, End, Frame)>,
    },
    /// Everything inside is picked, and what was picked before when he adds to it.
    Box {
        was: Picked,
        adds: bool,
        to: (f64, f32),
    },
}

/// Where on a line he took hold, and the number there.
#[derive(Debug, Clone, PartialEq)]
pub struct Grip {
    pub at: Address,
    /// The point, when it is one.
    pub key: Option<KeyId>,
    pub was: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct Going {
    doing: Doing,
    /// Where it began: the time, the track, the height counted from the lowest track, and what he took hold of.
    frame: f64,
    number: usize,
    height: f32,
    /// The rows as they were then: a layer that leaves an open track takes its row away, and those under the pointer
    /// must not change because of it.
    rows: Rows,
    held: Option<Span>,
    /// Set when no button is held: it goes on until a click.
    modal: Option<Modal>,
    /// The time something has snapped to.
    snapped: Option<Frame>,
    /// What keeps it from going where the pointer is.
    stops: BTreeSet<Thing>,
    /// How far it has come, in words.
    info: String,
    /// The clip he took hold of and what was picked before, when a field on screen could take the clip.
    may_go: Option<(LayerId, Picked)>,
    /// Where the playhead was, while the viewer shows what he pulls.
    looked: Option<Frame>,
}

/// A press that is not a drag yet.
#[derive(Debug, Clone, PartialEq)]
struct Press {
    at: Pos2,
    hit: Hit,
    /// It was picked already, so letting go decides.
    was_picked: bool,
    /// With Ctrl it is not picked yet: a click adds it, a drag takes it alone.
    late: bool,
    more: bool,
    /// What was picked before it.
    before: Picked,
    /// There was a field on screen that points at a layer.
    may_go: bool,
    doing: Option<Doing>,
}

/// What a click was, once he has let go.
#[derive(Debug, Clone, PartialEq)]
pub struct Click {
    pub hit: Hit,
    pub at: Pos2,
    /// The second of two, and what was picked before the first.
    pub twice: Option<Picked>,
}

#[derive(Debug, Default)]
pub struct Hand {
    going: Option<Going>,
    press: Option<Press>,
    /// The last click, when it was, and what was picked before it.
    before: Option<(Hit, f64, Picked)>,
}

impl Hand {
    pub fn doing(&self) -> Option<&Doing> {
        self.going.as_ref().map(|g| &g.doing)
    }

    /// The clips and tracks that are in the way.
    pub fn stops(&self) -> impl Iterator<Item = Thing> {
        self.going.iter().flat_map(|g| g.stops.iter().copied())
    }

    /// Something is held, also before it has moved.
    pub fn is_busy(&self) -> bool {
        self.going.is_some() || self.press.is_some()
    }

    /// The clips as they will be.
    pub fn cut(&self) -> Option<(Cut, &[Becomes])> {
        match self.doing() {
            Some(Doing::Cut { plan, cut, .. }) => Some((*cut, plan)),
            _ => None,
        }
    }

    /// He looks at another part of the tracks while he holds something.
    pub fn looks(&mut self, by: f32) {
        let rows = self.going.iter_mut().flat_map(|g| &mut g.rows.all);
        rows.for_each(|r| r.top += by);
    }

    pub fn is_modal(&self) -> bool {
        self.going.as_ref().is_some_and(|g| g.modal.is_some())
    }

    pub fn snapped(&self) -> Option<Frame> {
        self.going.as_ref().and_then(|g| g.snapped)
    }

    /// The box he draws, in the window.
    pub fn drawn_box(&self, sight: &Sight) -> Option<Rect> {
        let going = self.going.as_ref()?;
        let Doing::Box { to, .. } = &going.doing else { return None };
        let at = |frame, height| Pos2::new(sight.x(frame), sight.room.top() + sight.view.base - height);
        Some(Rect::from_two_pos(at(going.frame, going.height), at(to.0, to.1)))
    }

    /// What stands in place of the timecode while it goes on: the letter of what he does, and how far.
    pub fn info(&self) -> Option<(&'static str, &str)> {
        let going = self.going.as_ref()?;
        let sign = match going.doing {
            Doing::Scale { .. } => "timeline.scaling",
            Doing::Cut { cut, .. } => cut.sign(),
            _ => "timeline.moving",
        };
        (!going.info.is_empty()).then_some((sign, going.info.as_str()))
    }

    /// From a command: it follows the pointer from where that is now.
    pub fn start(&mut self, ctx: &Context, desk: &Desk, sight: &Sight, what: Wish) {
        let at = ctx.pointer_latest_pos().unwrap_or(sight.room.center());
        let app = &desk.app;
        let doing = match what {
            Wish::Move if !app.picked_keys().is_empty() => Doing::Keys(app.picked_keys()),
            Wish::Move if !app.picked_markers().is_empty() => {
                Doing::Markers(app.picked_markers().iter().map(|m| m.id).collect())
            }
            Wish::Move => moving(sight, app.targets(), false),
            Wish::Copy => moving(sight, app.targets(), true),
            Wish::Scale => {
                let far = at.x - sight.at(app.session.frame);
                Doing::Scale { keys: app.picked_keys(), far: far.abs().max(LEAST).copysign(far) }
            }
        };
        let held = match &doing {
            Doing::Move { layers, .. } | Doing::Copy { layers, .. } => {
                let active = app.session.active.filter(|a| layers.contains(a));
                active.or(layers.first().copied()).and_then(|l| sight.clip(l)).map(|c| c.layer.span)
            }
            Doing::Keys(keys) => keys.first().map(|k| point(k.frame)),
            Doing::Markers(ids) => ids.first().and_then(|m| marker_span(app, *m)),
            _ => None,
        };
        self.press = None;
        self.going = Some(Going::new(doing, sight, at, held, Some(Modal::default())));
    }

    /// A clip pulled out of the panel is on its way to a field that points at a layer. The clip stays where it was, and
    /// what was picked is picked again, or the field would be gone.
    fn goes_elsewhere(&mut self, ctx: &Context, desk: &mut Desk, panel: Rect) -> bool {
        let is_outside = ctx.pointer_latest_pos().is_some_and(|at| !panel.contains(at));
        let can = |g: &mut Going| is_outside && g.may_go.is_some() && matches!(g.doing, Doing::Move { .. });
        let Some(mut going) = self.going.take_if(can) else { return false };
        let Some((layer, before)) = going.may_go.take() else { return false };
        going.end(desk, false);
        desk.app.pick_again(&before);
        let project = desk.app.store.project();
        let kind = project.layer(layer).map_or("", |l| l.kind.code());
        let name = app_labels::thing(project, Thing::Layer(layer));
        carry::send(ctx, vec![Thing::Layer(layer)], format!("command.media.{kind}"), name);
        true
    }

    /// A press beside the panel is meant for something else. What follows the pointer without a button goes back, copies
    /// lie by what they are of, and the press counts where it is.
    fn let_lie(&mut self, ctx: &Context, desk: &mut Desk, panel: Rect) -> bool {
        let is_pressed = ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary));
        let is_outside = ctx.pointer_latest_pos().is_some_and(|at| !panel.contains(at));
        let Some(going) = self.going.take_if(|g| g.modal.is_some() && is_pressed && is_outside) else {
            return false;
        };
        let is_copy = matches!(going.doing, Doing::Copy { .. });
        going.end(desk, false);
        if is_copy {
            let done = desk.app.duplicate_clips();
            desk.check(done);
        }
        true
    }

    /// Once for each picture. `free` = a press now is meant for the clips and markers, not for something on top of them.
    pub fn follow(
        &mut self,
        ctx: &Context,
        desk: &mut Desk,
        sight: &Sight,
        (panel, free): (Rect, bool),
    ) -> Option<Click> {
        if self.goes_elsewhere(ctx, desk, panel) {
            return None;
        }
        if self.let_lie(ctx, desk, panel) {
            return None;
        }
        if let Some(going) = &mut self.going {
            let step = match &mut going.modal {
                Some(modal) => modal.listen(ctx),
                None if keys::cancelled(ctx) => Step::Drop,
                None if !ctx.input(|i| i.pointer.primary_down()) => Step::Keep,
                None => Step::Going,
            };
            if step != Step::Drop {
                going.go(ctx, desk, sight);
            }
            if step != Step::Going
                && let Some(going) = self.going.take()
            {
                going.end(desk, step == Step::Keep);
            }
            return None;
        }
        let (pressed, down, now) =
            ctx.input(|i| (i.pointer.button_pressed(PointerButton::Primary), i.pointer.primary_down(), i.time));
        let at = ctx.pointer_latest_pos()?;
        if pressed && free {
            self.press = press(ctx, desk, sight, at);
        }
        let press = self.press.as_ref()?;
        if keys::cancelled(ctx) {
            self.press = None;
            return None;
        }
        if down {
            if press.at.distance(at) >= tokens::GRAB
                && let Some(Press { at, hit, late, before, may_go, doing: Some(doing), .. }) = self.press.take()
            {
                if late && !matches!(doing, Doing::Box { .. }) {
                    pick(&mut desk.app, &hit, false);
                }
                let held = match &hit {
                    Hit::Clip(l) | Hit::End(l, _) => sight.clip(*l).map(|c| c.layer.span),
                    Hit::Key { frame, .. } | Hit::Fix { frame, .. } => Some(point(*frame)),
                    Hit::Marker(m) | Hit::MarkerEnd(m) => marker_span(&desk.app, *m),
                    _ => None,
                };
                let mut going = Going::new(doing, sight, at, held, None);
                going.may_go = if let Hit::Clip(layer) = hit { may_go.then_some((layer, before)) } else { None };
                going.go(ctx, desk, sight);
                self.going = Some(going);
            }
            return None;
        }
        let press = self.press.take()?;
        release(desk, &press);
        if matches!(press.hit, Hit::Row(_)) && time_row::rows(sight).any(|(_, strip)| strip.contains(press.at)) {
            // Beside the line he looks at that time.
            desk.app.go_to(app_time::Frame(sight.frame(press.at.x).round() as i64));
        }
        cutout_rows::pick_effect(&mut desk.app, sight, press.at);
        if let (Hit::Row(_), Some(mark)) = (&press.hit, cutout_rows::mark_at(&desk.app, sight, press.at)) {
            desk.app.session.playing = false;
            desk.app.go_to(mark);
        }
        let same = |(hit, then, _): &(Hit, f64, Picked)| *hit == press.hit && now - then < tokens::DOUBLE_CLICK;
        let twice = self.before.take().filter(same).map(|(.., picked)| picked);
        if twice.is_none() {
            self.before = Some((press.hit.clone(), now, press.before));
        }
        Some(Click { hit: press.hit, at: press.at, twice })
    }
}

/// What a command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Move,
    Copy,
    Scale,
}

/// Nearer the playhead than this, a scaling would jump.
const LEAST: f32 = 8.0;

fn point(frame: Frame) -> Span {
    Span { start: frame, end: frame }
}

fn marker_span(app: &App, marker: MarkerId) -> Option<Span> {
    let (marker, _) = app.store.project().marker(marker)?;
    Some(Span { start: marker.frame, end: marker.end() })
}

fn moving(sight: &Sight, layers: Vec<LayerId>, copies: bool) -> Doing {
    let place = |l: &LayerId| {
        let layer = sight.comp.layer(*l)?;
        Some((layer.span, sight.comp.tracks.iter().position(|t| t.id == layer.track)?))
    };
    let (was, last) = (layers.iter().filter_map(place).collect(), Shift::default());
    if copies { Doing::Copy { layers, was, last } } else { Doing::Move { layers, was, last } }
}

/// Picks what he presses, and says what a drag from here will be.
fn press(ctx: &Context, desk: &mut Desk, sight: &Sight, at: Pos2) -> Option<Press> {
    let more = keys::adds_to_pick(ctx);
    let hit = sight.hit(&desk.app, at);
    if desk.app.session.eased.picking {
        if let Some((value, [from, _])) = sight.way_at(at) {
            let done = desk.app.take_ease_from(value, from);
            desk.check(done);
        }
        return None;
    }
    let tool = desk.app.session.timeline.tool;
    // What he does with the time of a clip is the same with every tool: Ripple moves what comes after.
    let in_time = time_row::rows(sight).any(|(_, strip)| strip.contains(at));
    if tool != TimelineTool::Select && !in_time && !sight.ruler.contains(at) {
        return tool_press(ctx, desk, sight, at, tool);
    }
    let app = &mut desk.app;
    let before = app.all_picked();
    let was_picked = match &hit {
        Hit::Clip(l) | Hit::End(l, _) => app.session.picked.contains(l),
        Hit::Key { key, .. } => app.session.keys.contains(key),
        Hit::Marker(m) | Hit::MarkerEnd(m) => app.session.timeline.markers.contains(m),
        Hit::Way { keys, .. } => keys.iter().all(|k| app.session.keys.contains(k)),
        Hit::Fix { keys, .. } => keys.iter().all(|k| app.session.keys.contains(k)),
        Hit::Time(l, OnTime::Point(id)) => app.session.timeline.times.contains(&(*l, *id)),
        Hit::Line { .. }
        | Hit::Time(..)
        | Hit::Soft(..)
        | Hit::Pile(_)
        | Hit::Row(_)
        | Hit::Gap(_)
        | Hit::Locked
        | Hit::Nothing => false,
    };
    if hit == Hit::Locked {
        return None;
    }
    if let Hit::Pile(track) = hit {
        app.open_tracks(&[track], true);
        return None;
    }
    // With Ctrl a drag draws a box, so a press has not picked anything yet. From an end or a marker it snaps.
    let (ctrl, beside) =
        (keys::in_steps(ctx), matches!(hit, Hit::Way { .. } | Hit::Row(_) | Hit::Gap(_) | Hit::Nothing));
    let boxes = beside || ctrl && !matches!(hit, Hit::End(..) | Hit::Marker(_) | Hit::MarkerEnd(_));
    if !was_picked && !boxes && !ctrl {
        pick(app, &hit, more);
        cutout_rows::pick_effect(app, sight, at);
    }
    let doing = match &hit {
        _ if boxes => Doing::Box { was: before.clone(), adds: more, to: (0.0, 0.0) },
        Hit::Clip(_) => moving(sight, app.targets(), keys::copies(ctx)),
        Hit::End(layer, end) => {
            let layers = if app.session.picked.contains(layer) { app.targets() } else { vec![*layer] };
            Doing::Cut { layers, cut: Cut::Trim(*end), plan: Vec::new(), held: *layer, stopped: Vec::new() }
        }
        Hit::Key { key, .. } => match volume::point(app, sight, at, *key) {
            Some(grip) => Doing::Points { keys: app.picked_keys(), grip },
            None => Doing::Keys(app.picked_keys()),
        },
        Hit::Fix { .. } => Doing::Keys(app.picked_keys()),
        Hit::Line { at: value, .. } => {
            let frame = sight.frame(at.x);
            Doing::Line { frame, grip: volume::line(app, value, frame)? }
        }
        Hit::Time(..) | Hit::Soft(..) => Doing::Time(time_row::grip(app, sight, &hit)?),
        Hit::Marker(m) => Doing::Markers(app.markers_with(*m)),
        Hit::MarkerEnd(m) => Doing::Stretch(app.markers_with(*m)),
        Hit::Way { .. } | Hit::Pile(_) | Hit::Row(_) | Hit::Gap(_) | Hit::Locked | Hit::Nothing => return None,
    };
    Some(Press {
        at,
        hit,
        was_picked,
        late: ctrl && !was_picked && !beside,
        more,
        before,
        may_go: carry::has_place_for_layers(ctx),
        doing: Some(doing),
    })
}

fn pick(app: &mut App, hit: &Hit, more: bool) {
    match hit {
        Hit::Clip(l) | Hit::End(l, _) => app.pick_one(Some(*l), more),
        Hit::Key { layer, key, .. } => app.pick_key(*layer, *key, more),
        Hit::Fix { layer, keys, .. } => {
            for (n, key) in keys.iter().enumerate() {
                app.pick_key(*layer, *key, more || n > 0);
            }
        }
        Hit::Marker(m) | Hit::MarkerEnd(m) => app.pick_marker(*m, more),
        Hit::Time(layer, OnTime::Point(id)) => app.pick_time(*layer, *id, more),
        Hit::Way { layer, at, keys } => app.pick_way(*layer, at, *keys, more),
        Hit::Row(layer) if !more => app.pick_row(*layer),
        Hit::Gap(gap) => app.pick_gap(*gap, more),
        Hit::Nothing if !more => app.pick([]),
        Hit::Line { .. } | Hit::Time(..) | Hit::Soft(..) | Hit::Row(_) | Hit::Pile(_) | Hit::Nothing | Hit::Locked => {}
    }
}

/// He let go without a drag: one of several is now alone, or taken out, and a click beside everything lets go of all.
fn release(desk: &mut Desk, press: &Press) {
    if let Hit::Line { at, frame, .. } = &press.hit {
        let done = desk.app.add_points(at, *frame);
        desk.check(done);
        return;
    }
    if let Hit::Time(layer, OnTime::Line { at, .. }) = press.hit {
        let done = desk.app.add_times(layer, at, None);
        desk.check(done);
        return;
    }
    let in_time = matches!(press.hit, Hit::Time(..) | Hit::Row(_));
    let beside = matches!(press.hit, Hit::Way { .. } | Hit::Row(_) | Hit::Gap(_) | Hit::Nothing);
    if (in_time || desk.app.session.timeline.tool == TimelineTool::Select) && (press.was_picked || press.late || beside)
    {
        pick(&mut desk.app, &press.hit, press.more);
    }
}

/// With another tool than the selection.
fn tool_press(ctx: &Context, desk: &mut Desk, sight: &Sight, at: Pos2, tool: TimelineTool) -> Option<Press> {
    let clip = sight.clip_at(at).filter(|c| !c.locked);
    let hit = clip.map_or(Hit::Nothing, |c| Hit::Clip(c.layer.id));
    let app = &mut desk.app;
    let before = app.all_picked();
    let made = |doing| {
        Some(Press {
            at,
            hit: hit.clone(),
            was_picked: false,
            late: false,
            more: false,
            before: before.clone(),
            may_go: false,
            doing,
        })
    };
    match tool {
        TimelineTool::Razor => {
            let (frame, layers) = razor(ctx, app, sight, at)?;
            let done = app.razor(&layers, frame);
            desk.check(done);
            return None;
        }
        TimelineTool::Track => {
            let (from, number) = (sight.frame(at.x), sight.number_at(at.y));
            let own = number.and_then(|n| sight.comp.tracks.get(n)).map(|t| t.id);
            let after = |c: &&super::sight::Clip| {
                let on = keys::fine(ctx) || Some(c.layer.track) == own;
                !c.locked && on && c.layer.span.end.0 as f64 > from
            };
            let mut found: BTreeSet<_> = sight.layers.iter().filter(after).map(|c| c.layer.id).collect();
            if keys::in_steps(ctx) {
                found.extend(app.session.picked.iter().copied());
            }
            let first = clip.map(|c| c.layer.id).filter(|l| found.contains(l));
            app.pick(found);
            app.session.active = first.or(app.session.active);
            let layers = app.targets();
            return made((!layers.is_empty()).then(|| moving(sight, layers, false)));
        }
        _ => {}
    }
    let clip = clip?;
    if !app.session.picked.contains(&clip.layer.id) {
        app.pick_one(Some(clip.layer.id), keys::adds_to_pick(ctx));
    }
    let end = nearer_end(sight, clip.layer.span, at.x);
    let cut = match tool {
        TimelineTool::Ripple => Cut::Ripple(end),
        TimelineTool::Roll => Cut::Roll(end),
        TimelineTool::Slip => Cut::Slip,
        _ => Cut::Slide,
    };
    made(Some(Doing::Cut { layers: app.targets(), cut, plan: Vec::new(), held: clip.layer.id, stopped: Vec::new() }))
}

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

impl Going {
    fn new(doing: Doing, sight: &Sight, at: Pos2, held: Option<Span>, modal: Option<Modal>) -> Self {
        let (frame, number) = (sight.frame(at.x), sight.number_at(at.y).unwrap_or(0));
        let height = sight.room.top() + sight.view.base - at.y;
        Self {
            doing,
            frame,
            number,
            height,
            rows: sight.rows.clone(),
            held,
            modal,
            snapped: None,
            stops: BTreeSet::new(),
            info: String::new(),
            may_go: None,
            looked: None,
        }
    }

    fn go(&mut self, ctx: &Context, desk: &mut Desk, sight: &Sight) {
        let Some(at) = ctx.pointer_latest_pos() else { return };
        let app = &mut desk.app;
        let far = sight.frame(at.x) - self.frame;
        let typed = self.modal.as_ref().and_then(Modal::number);
        let mut by = nearest(typed.unwrap_or(far));
        self.snapped = None;
        if keys::in_steps(ctx) && typed.is_none() {
            let still = |s: Snap| self.is_still(s);
            let within = sight.frames(tokens::SNAP);
            let ends: Vec<_> = self.snapping_ends().iter().map(|f| *f + by).collect();
            if let Some((more, to)) = best_snap(&ends, &app.snap_targets(still), within) {
                by = by + more;
                self.snapped = Some(to);
            }
        }
        let row = self.rows.at((at.y - sight.room.top()).max(0.0));
        let number = row.map_or(0, |r| r.holds.number());
        let mut up = i64::try_from(number).unwrap_or(0) - i64::try_from(self.number).unwrap_or(0);
        match (self.modal.as_ref().and_then(|m| m.axis), typed) {
            // A number is for frames, with Y for tracks.
            (Some(Axis::Y), Some(typed)) => (by, up) = (Frame(0), typed.round() as i64),
            (Some(Axis::Y), None) => by = Frame(0),
            (Some(Axis::X), _) | (None, Some(_)) => up = 0,
            _ if keys::fine(ctx) => {
                let down = (sight.room.top() + sight.view.base - self.height - at.y).abs();
                if (at.x - sight.x(self.frame)).abs() >= down { up = 0 } else { by = Frame(0) }
            }
            _ => {}
        }
        let began = sight.room.top() + sight.view.base - self.height;
        let done = match &mut self.doing {
            Doing::Move { layers, last, .. } => app.move_clips(layers, Shift { by, up }, *last).map(|now| *last = now),
            Doing::Copy { layers, last, .. } => {
                *last = app.room_for_copies(layers, Shift { by, up }, *last);
                Ok(())
            }
            Doing::Keys(picked) => app.move_keys(picked, by),
            Doing::Points { keys: picked, grip } => {
                let (across, down) = (at.x - sight.x(self.frame), at.y - began);
                let stays = keys::fine(ctx) && across.abs() >= down.abs();
                let louder = if stays { 0.0 } else { volume::pulled(app, sight, grip, down, keys::in_steps(ctx)) };
                app.move_points(picked, &grip.at, by, louder)
            }
            Doing::Line { frame, grip } => {
                let louder = volume::pulled(app, sight, grip, at.y - began, keys::in_steps(ctx));
                app.pull_line(&grip.at, Frame(frame.floor() as i64), louder)
            }
            Doing::Time(grip) => {
                self.looked.get_or_insert(app.session.frame);
                grip.pull(ctx, app, sight, at, [at.x - sight.x(self.frame), at.y - began])
            }
            Doing::Scale { keys: picked, far } => {
                let now = (at.x - sight.at(app.session.frame)) / *far;
                let steps = if keys::in_steps(ctx) { 10.0 } else { 100.0 };
                let factor = typed.unwrap_or((f64::from(now) * steps).round() / steps);
                self.info = format!("\u{d7}{factor}");
                app.scale_keys(picked, app.session.frame, factor)
            }
            Doing::Markers(ids) => app.move_markers(ids, by),
            Doing::Stretch(ids) => app.stretch_markers(ids, by),
            Doing::Cut { layers, cut, plan: now, stopped, .. } => {
                if let Some(comp) = app.comp() {
                    let (project, cut) = (app.store.project(), (*cut, by));
                    *now = plan(project, comp, layers, cut, &|t| app.is_open(t));
                    *stopped = at_source_end(project, comp, layers, cut, &|t| app.is_open(t));
                }
                Ok(())
            }
            Doing::Box { was, adds, to } => {
                *to = (sight.frame(at.x), sight.room.top() + sight.view.base - at.y);
                let drawn = Rect::from_two_pos(
                    Pos2::new(sight.x(self.frame), sight.room.top() + sight.view.base - self.height),
                    at,
                );
                let (inside, found) = in_box(sight, drawn);
                let kept = if *adds { was.clone() } else { Picked::default() };
                let times = time_row::in_box(app, sight, drawn);
                let on_keys =
                    inside.iter().chain(found.iter().map(|(l, _)| l)).chain(times.iter().map(|(l, _)| l)).copied();
                app.pick(on_keys.chain(kept.layers).collect::<BTreeSet<_>>());
                app.session.keys = found.iter().map(|(_, k)| *k).chain(kept.keys).collect();
                app.session.timeline.times = times.into_iter().chain(kept.times).collect();
                Ok(())
            }
        };
        self.stops = self.what_stops(app, Shift { by, up });
        if !matches!(self.doing, Doing::Scale { .. } | Doing::Line { .. } | Doing::Time(_) | Doing::Box { .. }) {
            self.info = self.words(by);
        }
        desk.check(done);
    }

    fn what_stops(&self, app: &App, to: Shift) -> BTreeSet<Thing> {
        let (Doing::Move { layers, was, last } | Doing::Copy { layers, was, last }) = &self.doing else {
            return BTreeSet::new();
        };
        if *last == to {
            return BTreeSet::new();
        }
        let clip = |(layer, (span, row)): (&LayerId, &(Span, usize))| Clip {
            layer: *layer,
            row: i64::try_from(*row).unwrap_or(0),
            span: *span,
        };
        let clips: Vec<_> = layers.iter().zip(was).map(clip).collect();
        app.stops(&clips, to)
    }

    /// `+5f · T+1 · X`, and what he types as he types it.
    fn words(&self, by: Frame) -> String {
        let sign = |n: i64| if n < 0 { format!("\u{2212}{}", -n) } else { format!("+{n}") };
        let shift = match &self.doing {
            Doing::Move { last, .. } | Doing::Copy { last, .. } => *last,
            Doing::Cut { cut, plan, held, .. } => {
                let held = plan.iter().find(|b| b.layer == *held);
                Shift { by: held.map_or(Frame(0), |b| b.far(*cut)), up: 0 }
            }
            _ => Shift { by, up: 0 },
        };
        let mut parts = vec![format!("{}{}", sign(shift.by.0), app_labels::text("unit.frames"))];
        if shift.up != 0 {
            parts.push(format!("{}{}", app_labels::text("name.track"), sign(shift.up)));
        }
        if let Some(modal) = &self.modal {
            let axis = |a| if a == Axis::X { "timeline.axis_x" } else { "timeline.axis_y" };
            parts.extend(modal.axis.map(|a| app_labels::text(axis(a)).to_owned()));
            parts.extend((!modal.typed.is_empty()).then(|| modal.typed.clone()));
        }
        parts.join(" \u{b7} ")
    }

    /// What may land on something else, as it stood when it began.
    fn snapping_ends(&self) -> Vec<Frame> {
        let Some(held) = self.held else { return Vec::new() };
        let all = |spans: &[(Span, usize)]| spans.iter().flat_map(|(s, _)| [s.start, s.end]).collect();
        match &self.doing {
            Doing::Move { was, .. } | Doing::Copy { was, .. } => all(was),
            Doing::Keys(keys) | Doing::Points { keys, .. } => keys.iter().map(|k| k.frame).collect(),
            Doing::Markers(_) => vec![held.start, held.end],
            Doing::Stretch(_) => vec![held.end],
            Doing::Cut { cut, .. } => match cut {
                Cut::Trim(End::Start) | Cut::Ripple(End::Start) | Cut::Roll(End::Start) => vec![held.start],
                Cut::Trim(End::Finish) | Cut::Ripple(End::Finish) | Cut::Roll(End::Finish) => vec![held.end],
                Cut::Slide => vec![held.start, held.end],
                Cut::Slip => Vec::new(),
            },
            Doing::Scale { .. } | Doing::Line { .. } | Doing::Time(_) | Doing::Box { .. } => Vec::new(),
        }
    }

    /// Nothing snaps to what moves with it.
    fn is_still(&self, other: Snap) -> bool {
        match (&self.doing, other) {
            (Doing::Move { layers, .. } | Doing::Copy { layers, .. }, Snap::Clip(l)) => !layers.contains(&l),
            (Doing::Cut { layers, plan, .. }, Snap::Clip(l)) => {
                !layers.contains(&l) && !plan.iter().any(|b| b.layer == l)
            }
            (Doing::Keys(keys) | Doing::Points { keys, .. }, Snap::Key(key)) => !keys.iter().any(|k| k.key == key),
            (Doing::Markers(ids) | Doing::Stretch(ids), Snap::Marker(m)) => !ids.contains(&m),
            _ => true,
        }
    }

    fn end(self, desk: &mut Desk, keep: bool) {
        let app = &mut desk.app;
        if let Some(frame) = self.looked.filter(|_| !app.session.playing) {
            app.session.frame = frame;
        }
        let done = match &self.doing {
            Doing::Cut { plan, cut, .. } if keep && !plan.is_empty() => app.cut_clips(*cut, plan),
            Doing::Copy { layers, last, .. } if keep => app.copy_clips(layers, *last),
            Doing::Box { was, .. } if !keep => {
                app.pick_again(was);
                Ok(())
            }
            _ if !app.store.is_dragging() => Ok(()),
            _ if keep => app.store.end_drag(),
            _ => app.store.cancel_drag(),
        };
        desk.check(done);
    }
}

/// The clips a box touches, and the keys in it: on the rows of values, and the drawings on paint clips.
fn in_box(sight: &Sight, drawn: Rect) -> (Vec<LayerId>, Vec<(LayerId, KeyId)>) {
    let clips = sight.layers.iter().filter(|c| !c.locked && c.rect.intersects(drawn)).map(|c| c.layer.id);
    let flat = sight.values().filter(|(_, at, strip)| {
        drawn.y_range().contains(strip.center().y) && !sight.lines().any(|(_, line, _)| line == *at)
    });
    let rows = flat.map(|(clip, at, _)| (clip, sight.keys(clip, at)));
    let on_lines = sight.lines().filter(|(clip, ..)| !clip.locked).flat_map(|(clip, at, strip)| {
        let inside = move |k: &&Key| drawn.contains(volume::place(sight, k, strip));
        sight.keys(clip, at).iter().filter(inside).map(|k| (clip.layer.id, k.id))
    });
    let own = sight.layers.iter().filter(|c| c.rect.intersects(drawn)).map(|c| (c, sight.drawings(&c.layer)));
    let inside = |k: &&Key| drawn.x_range().contains(sight.at(k.frame));
    let keys = rows.chain(own).filter(|(clip, _)| !clip.locked);
    let keys = keys.flat_map(|(clip, all)| all.iter().filter(inside).map(|k| (clip.layer.id, k.id)));
    (clips.collect(), keys.chain(on_lines).collect())
}
