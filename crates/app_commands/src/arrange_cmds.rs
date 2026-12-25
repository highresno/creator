//! Lining layers up, spreading them, making them fit the comp, and putting clips after each other.

use crate::holding::{Change, Given};
use crate::needs::{Reason, some_value, when};
use crate::places::{Bounds, around, follows};
use crate::room::{Clip, Shift, clips_of, fits, put};
use crate::{ActsOn, App, Command, Need};
use app_geom::Point;
use app_project::{Axis, EditError, Lands, LayerId, Thing};
use app_time::Frame;
use std::collections::BTreeMap;

/// Closer than this it is there already.
const THERE: f64 = 1e-3;

/// How far each layer is from where it should be, in the picture.
type Ways = BTreeMap<LayerId, Point>;

pub fn commands() -> Vec<Command> {
    let go = |id: &'static str, need: fn(&App) -> Result<(), Reason>, ways: fn(&App) -> Ways| {
        let acts_on = ActsOn::Picked("all of them, and those that are where they should be stay");
        Command::new(id, Need::Check(need), acts_on, move |app| move_all(app, id, &ways(app)))
    };
    let size = |id: &'static str, need: fn(&App) -> Result<(), Reason>, covers: bool| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| size_all(app, id, &sized(app, covers)))
    };
    vec![
        go("layer.align_left", |a| can_go(a, left), left),
        go("layer.align_middle_x", |a| can_go(a, middle_x), middle_x),
        go("layer.align_right", |a| can_go(a, right), right),
        go("layer.align_top", |a| can_go(a, top), top),
        go("layer.align_middle_y", |a| can_go(a, middle_y), middle_y),
        go("layer.align_bottom", |a| can_go(a, bottom), bottom),
        go("layer.distribute_x", |a| can_spread(a, spread_x), spread_x),
        go("layer.distribute_y", |a| can_spread(a, spread_y), spread_y),
        size("layer.fit_comp", |a| can_size(a, false), false),
        size("layer.fill_comp", |a| can_size(a, true), true),
        Command::new(
            "layer.in_a_row",
            Need::Check(can_follow),
            ActsOn::Picked("all of them, after the first"),
            in_a_row,
        ),
    ]
}

fn left(app: &App) -> Ways {
    aligned(app, Axis::X, 0.0)
}

fn middle_x(app: &App) -> Ways {
    aligned(app, Axis::X, 0.5)
}

fn right(app: &App) -> Ways {
    aligned(app, Axis::X, 1.0)
}

fn top(app: &App) -> Ways {
    aligned(app, Axis::Y, 0.0)
}

fn middle_y(app: &App) -> Ways {
    aligned(app, Axis::Y, 0.5)
}

fn bottom(app: &App) -> Ways {
    aligned(app, Axis::Y, 1.0)
}

fn spread_x(app: &App) -> Ways {
    spread(app, Axis::X)
}

fn spread_y(app: &App) -> Ways {
    spread(app, Axis::Y)
}

/// The targets that can be moved, and the box around each in the picture.
fn placed(app: &App) -> Vec<(LayerId, Bounds)> {
    let own = app.whole_values("position").into_iter();
    let free = own.filter(|at| app.store.project().prop(at).is_some_and(|p| !follows(p)));
    let layers = free.filter_map(|at| if let Thing::Layer(layer) = at.owner { Some(layer) } else { None });
    layers.filter_map(|l| Some((l, app.layer_outline(l).and_then(around)?))).collect()
}

fn can_place(app: &App) -> Result<(), Reason> {
    some_value(app, "position", |_| true, "not_for_this_layer")?;
    when(app.free_view().is_none(), "in_free_view")?;
    when(!placed(app).is_empty(), "not_for_this_layer")
}

fn is_far([x, y]: &Point) -> bool {
    x.abs().max(y.abs()) > THERE
}

fn can_go(app: &App, ways: fn(&App) -> Ways) -> Result<(), Reason> {
    can_place(app)?;
    when(ways(app).values().any(is_far), "already_there")
}

fn can_spread(app: &App, ways: fn(&App) -> Ways) -> Result<(), Reason> {
    can_place(app)?;
    when(placed(app).len() > 2, "select_three")?;
    can_go(app, ways)
}

/// Where a box begins and ends on an axis.
fn sides([x0, y0, x1, y1]: Bounds, axis: Axis) -> [f64; 2] {
    [axis.of([x0, y0]), axis.of([x1, y1])]
}

fn along(axis: Axis, by: f64) -> Point {
    match axis {
        Axis::X => [by, 0.0],
        Axis::Y => [0.0, by],
    }
}

/// `part` = 0 for the left or top sides, 1 for the others. Several go to the outermost of them, one alone to the comp.
fn aligned(app: &App, axis: Axis, part: f64) -> Ways {
    let (all, Some(comp)) = (placed(app), app.comp()) else { return Ways::new() };
    let inside = |[from, to]: [f64; 2]| from + (to - from) * part;
    let whole = if all.len() == 1 {
        [0.0, f64::from(axis.of(comp.size))]
    } else {
        let sides = all.iter().map(|(_, b)| sides(*b, axis));
        sides.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]).unwrap_or_default()
    };
    all.iter().map(|(l, b)| (*l, along(axis, inside(whole) - inside(sides(*b, axis))))).collect()
}

/// The same room between them all. The first and the last stay.
fn spread(app: &App, axis: Axis) -> Ways {
    let mut all: Vec<_> = placed(app).into_iter().map(|(l, b)| (l, sides(b, axis))).collect();
    all.sort_by(|(_, a), (_, b)| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
    let (Some((_, first)), Some((_, last))) = (all.first().copied(), all.last()) else { return Ways::new() };
    let filled: f64 = all.iter().map(|(_, [from, to])| to - from).sum();
    let room = (last[1] - first[0] - filled) / (all.len().max(2) - 1) as f64;
    let mut at = first[0];
    let step = |(layer, [from, to]): (LayerId, [f64; 2])| {
        let by = at - from;
        at += to - from + room;
        (layer, along(axis, by))
    };
    all.into_iter().map(step).collect()
}

/// One that hangs on another goes along with it, and only the rest of its way by itself.
fn move_all(app: &mut App, step: &'static str, ways: &Ways) -> Result<(), EditError> {
    let (project, count) = (app.store.project(), app.comp().map_or(0, |c| c.layers().count()));
    let carried = |layer: LayerId| {
        let above = std::iter::successors(Some(layer), |l| project.layer(*l)?.parent).skip(1);
        above.take(count).find_map(|l| ways.get(&l)).copied().unwrap_or_default()
    };
    let own = |(layer, [x, y]): (&LayerId, &Point)| {
        let [along_x, along_y] = carried(*layer);
        Some((app.start(*layer, &[])?, [x - along_x, y - along_y]))
    };
    let all: Vec<_> = ways.iter().filter_map(own).filter(|(_, by)| is_far(by)).collect();
    let (frame, auto) = (app.session.frame, app.session.auto_key);
    app.store.edit(step, app.place(), |e| {
        all.iter().try_for_each(|(start, by)| start.put(e, Change::Move(*by, Given::Number), frame, auto))
    })
}

/// A layer, how many times larger it gets, and then how far it goes.
type Size = (LayerId, f64, Point);

fn can_size(app: &App, covers: bool) -> Result<(), Reason> {
    can_place(app)?;
    some_value(app, "scale", |_| true, "not_for_this_layer")?;
    when(!sized(app, covers).is_empty(), "already_there")
}

/// In the middle of the comp, all of it seen or all of the comp covered. What hangs on another of them goes along.
fn sized(app: &App, covers: bool) -> Vec<Size> {
    let Some(comp) = app.comp() else { return Vec::new() };
    let (all, targets) = (placed(app), app.targets());
    let [w, h] = comp.size.map(f64::from);
    let one = |(layer, seen): (LayerId, Bounds)| {
        let own = app.store.project().layer(layer)?;
        if own.parent.is_some_and(|p| comp.hangs_on(p, &targets)) {
            return None;
        }
        let middle = |[x0, y0, x1, y1]: Bounds| [f64::midpoint(x0, x1), f64::midpoint(y0, y1)];
        let ([x, y], matrix, bounds) = (middle(seen), app.seen_matrix(layer)?, app.layer_box(layer)?);
        let size = if covers {
            // The corners of the comp as the layer sees them: turned, it must be larger to reach them all.
            let (back, [mx, my]) = (matrix.inverse()?, middle(bounds));
            let half = [bounds[2] - mx, bounds[3] - my];
            let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|[cx, cy]| {
                let [ox, oy] = back.point([cx - w / 2.0 + x, cy - h / 2.0 + y]);
                ((ox - mx) / half[0]).abs().max(((oy - my) / half[1]).abs())
            });
            corners.into_iter().fold(0.0, f64::max)
        } else {
            (w / (seen[2] - seen[0])).min(h / (seen[3] - seen[1]))
        };
        let [px, py] = matrix.point(app.start(layer, &[])?.anchor());
        let by = [w / 2.0 - (px + (x - px) * size), h / 2.0 - (py + (y - py) * size)];
        let is_there = (size - 1.0).abs() < 1e-6 && !is_far(&by);
        (size.is_finite() && size > 0.0 && !is_there).then_some((layer, size, by))
    };
    all.into_iter().filter_map(one).collect()
}

fn size_all(app: &mut App, step: &'static str, all: &[Size]) -> Result<(), EditError> {
    let (frame, auto) = (app.session.frame, app.session.auto_key);
    let all: Vec<_> = all.iter().filter_map(|(l, size, by)| Some((app.start(*l, &[])?, *size, *by))).collect();
    app.store
        .edit(step, app.place(), |e| all.iter().try_for_each(|(start, size, by)| start.fit(e, *size, *by, frame, auto)))
}

/// Each picked clip begins where the one before ends, the topmost first of those that begin together. It stays on its
/// track, or goes to the nearest above with room.
fn after_each_other(app: &App) -> Vec<(Clip, Shift)> {
    let Some(comp) = app.comp() else { return Vec::new() };
    let targets = app.targets();
    let mut clips = clips_of(comp, &targets);
    clips.sort_by_key(|c| (c.span.start, -c.row));
    let mut at = clips.first().map_or(Frame(0), |c| c.span.start);
    let mut out = Vec::new();
    for clip in clips {
        let by = at - clip.span.start;
        at = at + (clip.span.end - clip.span.start);
        let ups = 0..=i64::try_from(comp.tracks.len()).unwrap_or(0);
        out.extend(
            ups.map(|up| Shift { by, up }).find(|s| fits(comp, &[clip], *s, &targets, &|_| false)).map(|s| (clip, s)),
        );
    }
    out
}

fn can_follow(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(app.targets().len() > 1, "select_several")?;
    when(after_each_other(app).iter().any(|(_, s)| *s != Shift::default()), "already_there")
}

/// The comp gets longer when the last one goes past its end.
fn in_a_row(app: &mut App) -> Result<(), EditError> {
    let (all, Some(comp)) = (after_each_other(app), app.comp().map(|c| c.id)) else { return Ok(()) };
    let end = all.iter().map(|(clip, shift)| clip.span.moved(shift.by).end).max();
    let frame = app.session.frame;
    app.store.edit("layer.in_a_row", app.place(), |e| {
        all.iter().try_for_each(|(clip, shift)| put(e, comp, &[*clip], *shift, &|_| Lands::Beside, frame))?;
        let range = &mut e.comp(comp)?.range;
        range.end = range.end.max(end.unwrap_or(range.end));
        Ok(())
    })
}
