//! What an expression makes of a value over time: a thin curve on its row, red where the code does not work.

use super::sight::Sight;
use app_project::{Address, Layer, Moment, Prop, StoreId};
use app_time::Frame;
use app_ui_kit::{Desk, Id, Pos2, Rect, Shape, Stroke, Ui, pos2, tokens, vec2};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// At most so long in one picture. The rest comes in the next ones, and the old curve stays until then.
const PATIENCE: Duration = Duration::from_millis(4);
/// Rows whose curves are kept.
const MOST_ROWS: usize = 200;

/// The numbers on a frame. `None` = the code does not work there.
type Made = BTreeMap<i64, Option<[f64; 2]>>;

#[derive(Default)]
struct Curve {
    /// Of which project, and how many frames lie between.
    of: Option<(StoreId, u64, i64)>,
    made: Made,
    /// What was there before he changed something.
    before: Made,
}

#[derive(Clone, Default)]
struct Curves(Arc<Mutex<HashMap<Address, Curve>>>);

/// How long this picture has worked on curves, all rows together.
#[derive(Clone, Copy, Default)]
struct Spent {
    picture: u64,
    time: Duration,
}

/// How high in the window a number stands.
pub type Scale<'a> = Option<&'a dyn Fn(f64) -> f32>;

/// `scale` = where the numbers stand when the row has a scale of its own. Then what follows another value is shown too.
pub fn draw(ui: &Ui, desk: &Desk, sight: &Sight, layer: &Layer, at: &Address, (strip, scale): (Rect, Scale<'_>)) {
    let project = desk.app.store.project();
    let has_code = |p: &Prop| p.expression.as_ref().is_some_and(|e| e.enabled);
    let is_curve = |p: &&Prop| has_code(p) || scale.is_some() && !p.drivers.is_empty();
    let Some(prop) = project.prop(at).filter(is_curve) else { return };
    let parts = prop.base.numbers().len();
    if parts > 2 {
        return;
    }
    let step = (sight.frames(tokens::CURVE_STEP).ceil() as i64).max(1);
    let seen = strip.intersect(ui.clip_rect());
    let first = layer.span.start.0.max(sight.frame(seen.left()).floor() as i64 - step);
    let last = (layer.span.end.0 - 1).min(sight.frame(seen.right()).ceil() as i64 + step);
    if last < first {
        return;
    }
    let ctx = ui.ctx();
    let kept = ctx.data_mut(|d| d.get_temp_mut_or_default::<Curves>(Id::unique("curves_of_code")).clone());
    let Ok(mut kept) = kept.0.lock() else { return };
    if kept.len() > MOST_ROWS {
        kept.clear();
    }
    let curve = kept.entry(at.clone()).or_default();
    let of = (desk.app.store.id(), desk.app.store.revision(), step);
    if curve.of != Some(of) {
        // One that was not finished is no better than the one before it.
        let made = std::mem::take(&mut curve.made);
        if made.len() >= curve.before.len() || curve.of.is_some_and(|(id, ..)| id != of.0) {
            curve.before = made;
        }
        curve.of = Some(of);
    }
    // Always the same frames, so the curve does not tremble when he pans.
    let wanted = || {
        let inside = (first.div_euclid(step) + 1..=last.div_euclid(step)).map(|n| n * step);
        std::iter::once(first).chain(inside.filter(|f| *f > first && *f < last)).chain([last])
    };
    let done = work_out(ui, desk, sight, at, parts, curve, wanted());
    if done {
        curve.before.clear();
    }
    let shown = if done || curve.before.is_empty() { &curve.made } else { &curve.before };
    let here = shown.range(first..=last).map(|(f, v)| (sight.at(Frame(*f)), *v)).collect::<Vec<_>>();
    let on_clip = Rect::from_x_y_ranges(sight.at(layer.span.start)..=sight.at(layer.span.end), strip.y_range());
    paint(ui, &here, parts, on_clip.shrink2(vec2(0.0, 3.0)), scale);
}

/// `false` = there was no time for all of them.
fn work_out(
    ui: &Ui,
    desk: &Desk,
    sight: &Sight,
    at: &Address,
    parts: usize,
    curve: &mut Curve,
    wanted: impl Iterator<Item = i64>,
) -> bool {
    let (ctx, slot) = (ui.ctx(), Id::unique("time_on_curves"));
    let picture = ctx.cumulative_frame_nr();
    let spent = ctx.data(|d| d.get_temp::<Spent>(slot)).filter(|s| s.picture == picture).unwrap_or_default().time;
    let (began, eval) = (Instant::now(), desk.app.eval());
    let mut done = true;
    for frame in wanted {
        if curve.made.contains_key(&frame) {
            continue;
        }
        if spent + began.elapsed() > PATIENCE {
            done = false;
            break;
        }
        let moment = Moment::new(sight.comp.id, Frame(frame));
        let value = eval.value(at, moment).filter(|_| eval.fault(at, moment).is_none());
        let made = value.and_then(|v| {
            let numbers = v.numbers();
            Some([*numbers.first()?, numbers.get(1).copied().unwrap_or(0.0)])
        });
        // A text or a switch has nothing to draw, but it can be wrong.
        curve.made.insert(frame, if parts == 0 && eval.fault(at, moment).is_none() { Some([0.0; 2]) } else { made });
    }
    ctx.data_mut(|d| d.insert_temp(slot, Spent { picture, time: spent + began.elapsed() }));
    if !done {
        ctx.request_repaint();
    }
    done
}

fn paint(ui: &Ui, made: &[(f32, Option<[f64; 2]>)], parts: usize, room: Rect, scale: Scale<'_>) {
    let painter = ui.painter().with_clip_rect(room.expand(1.0).intersect(ui.clip_rect()));
    let line = |points: Vec<Pos2>, color| {
        painter.add(Shape::line(points, Stroke::new(tokens::HAIRLINE, color)));
    };
    for part in 0..parts {
        let of = |v: &[f64; 2]| v.get(part).copied().unwrap_or(0.0);
        let all = || made.iter().filter_map(|(_, v)| v.as_ref().map(of)).filter(|n| n.is_finite());
        let (low, high) = (all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max));
        let y = |n: f64| match high - low {
            _ if scale.is_some() => scale.map_or(0.0, |y| y(n)),
            much if much > 1e-9 => room.bottom() - ((n - low) / much) as f32 * room.height(),
            _ => room.center().y,
        };
        let color = if part == 0 { tokens::accent() } else { tokens::faded(tokens::accent(), tokens::CURVE_SECOND) };
        for run in made.split(|(_, v)| v.is_none()) {
            line(run.iter().filter_map(|(x, v)| Some(pos2(*x, y(of(v.as_ref()?))))).collect(), color);
        }
    }
    // On a whole pixel, or it is only half as strong.
    let middle = room.center().y.floor() + 0.5;
    for run in made.split(|(_, v)| v.is_some()).filter(|run| !run.is_empty()) {
        let wrong = run.iter().map(|(x, _)| pos2(*x, middle));
        // One frame alone is still seen.
        let last = run.last().map(|(x, _)| pos2(x + tokens::CURVE_STEP, middle));
        line(wrong.chain(last).collect(), tokens::DANGER);
    }
}
