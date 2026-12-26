//! The two rows of a cutout: where he has painted on it and what is worked out from there, and the frames he has put
//! right by hand.

use super::clips::Lit;
use super::rows::Holds;
use super::sight::{Clip, Hit, Sight};
use super::values::{make_active, step_buttons};
use app_commands::App;
use app_commands::value_rows::{RowGroup, ValueRow, is_of_cutout};
use app_project::content::HintWay;
use app_project::{Address, ItemId, Key, Prop, Thing};
use app_time::Frame;
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::paint::{dashed, frame, hairline};
use app_ui_kit::{Desk, Pos2, Rect, Ui, pos2, tokens, vec2};

/// Frames he has put right by hand, from one key to the next.
struct Fix<'a> {
    from: &'a Key,
    /// `None` = to the end of the film.
    to: Option<&'a Key>,
}

fn fixes(prop: &Prop) -> impl Iterator<Item = Fix<'_>> {
    let next = prop.keys.iter().skip(1).map(Some).chain([None]);
    prop.keys.iter().zip(next).filter(|(from, _)| !from.is_blank()).map(|(from, to)| Fix { from, to })
}

impl Fix<'_> {
    fn place(&self, sight: &Sight, clip: &Clip, strip: Rect) -> Rect {
        let right = self.to.map_or(clip.rect.right(), |key| sight.at(key.frame));
        let left = sight.at(self.from.frame);
        let high = tokens::HINT_MARK / 2.0;
        Rect::from_min_max(
            pos2(left, strip.center().y - high),
            pos2(right.max(left + tokens::HAIRLINE), strip.center().y + high),
        )
    }
}

/// Its two ends, or the whole of it.
pub fn hit(sight: &Sight, clip: &Clip, at: &Address, pointer: Pos2) -> Hit {
    let layer = clip.layer.id;
    let Some(prop) = sight.prop(clip, at) else { return Hit::Row(layer) };
    let bar = |fix: &Fix<'_>| fix.place(sight, clip, clip.rect);
    let under = fixes(prop).find(|fix| bar(fix).x_range().contains(pointer.x));
    let near = under.as_ref().map_or(tokens::KEY_SIZE, |fix| tokens::KEY_SIZE.min(bar(fix).width() / 3.0));
    if let Some(key) =
        sight.nearest_key(&prop.keys, pointer.x).filter(|k| (sight.at(k.frame) - pointer.x).abs() <= near)
    {
        return Hit::Key { layer, key: key.id, frame: key.frame };
    }
    under.map_or(Hit::Row(layer), |fix| {
        // The next one may begin where this one ends: then that is not a part of it.
        let end = fix.to.filter(|key| key.is_blank());
        Hit::Fix { layer, keys: [fix.from].into_iter().chain(end).map(|k| k.id).collect(), frame: fix.from.frame }
    })
}

/// On these rows he works on one effect, so that one is picked: the brush goes on in it.
pub fn pick_effect(app: &mut App, sight: &Sight, pointer: Pos2) {
    let row = sight.rows.at(pointer.y - sight.room.top()).map(|row| &row.holds);
    if let Some(Holds::Values { row: ValueRow::Value { at, group: RowGroup::Part(effect), .. }, .. }) = row
        && is_of_cutout(app.store.project(), at)
    {
        app.session.parts = app.same_part(*effect).into_iter().chain([*effect]).collect();
    }
}

/// The mark under the pointer, on the row with the strokes.
pub fn mark_at(app: &App, sight: &Sight, pointer: Pos2) -> Option<Frame> {
    let (_, at, _) = sight.values().find(|(.., strip)| strip.contains(pointer))?;
    let cutout = cutout(at)?;
    let far = |frame: f64| (sight.x(frame) - pointer.x).abs();
    let marks = app.cutout_marks(cutout).into_iter().map(|mark| mark.at);
    marks
        .min_by(|a, b| far(*a).total_cmp(&far(*b)))
        .filter(|at| far(*at) <= tokens::KEY_SIZE)
        .map(|at| Frame(at as i64))
}

/// Whose strokes this row shows. `None` = it is another row.
fn cutout(at: &Address) -> Option<ItemId> {
    match at.owner {
        Thing::Item(id) if at.param.as_str() == "hints" => Some(id),
        _ => None,
    }
}

/// The arrows from one to the next, and on the row with the strokes what works it out again. Gives where they begin.
pub fn buttons(ui: &Ui, desk: &mut Desk, clip: &Clip, (at, effect): (&Address, ItemId), rect: Rect) -> f32 {
    let id = ui.scope_id().with(("cutout_row", at));
    let step = tokens::CONTROL_TINY + tokens::SPACE_1;
    let size = vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY);
    let place =
        |n: f32| Rect::from_center_size(pos2(rect.right() - tokens::SPACE_2 - (n - 0.5) * step, rect.center().y), size);
    let Some(cutout) = cutout(at) else {
        let now = desk.app.session.frame;
        let project = desk.app.store.project();
        let begin = project.prop(at).map_or_else(Vec::new, |p| fixes(p).map(|f| f.from.frame).collect());
        let before = begin.iter().copied().filter(|f| *f < now).max();
        let after = begin.into_iter().filter(|f| *f > now).min();
        let ways = [(before, place(2.0), "timeline.previous_fix"), (after, place(1.0), "timeline.next_fix")];
        step_buttons(ui, desk, id, ways);
        return place(2.0).left();
    };
    let [before, after] = desk.app.marks_around(cutout);
    let ways = [(before, place(4.5), "timeline.previous_stroke"), (after, place(3.5), "timeline.next_stroke")];
    step_buttons(ui, desk, id, ways);
    let runs = [("cutout.render_back", HintWay::Back, 2.0), ("cutout.render_forward", HintWay::Forward, 1.0)];
    for (command, way, n) in runs {
        let why = desk.app.why_not_run(cutout, way);
        let color = if why.is_none() { tokens::TEXT } else { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) };
        let sign = format!("command.{command}");
        let response =
            Button::new(&sign).icon_size(tokens::ICON_SMALL).color(color).show(ui, id.with(command), place(n));
        if response.hovered() && why.is_none() {
            desk.app.session.pointed.run = Some((cutout, way));
        }
        let name = desk.name_of(command);
        let words = match why {
            Some(why) => format!("{name} \u{b7} {}", app_labels::text(&format!("reason.{}", why.0))),
            None => name,
        };
        if tip(response, &words, None).clicked() && why.is_none() && !clip.locked {
            make_active(desk, clip);
            desk.app.session.parts = desk.app.same_part(effect).into_iter().chain([effect]).collect();
            desk.run(command);
        }
    }
    place(4.5).left()
}

/// The right side of the two.
pub fn lane(ui: &Ui, desk: &Desk, sight: &Sight, (clip, at, strip): (&Clip, &Address, Rect), lit: &Lit) {
    let middle = strip.center().y;
    let across = |[from, to]: [f64; 2], high: f32| {
        let (left, right) = (sight.x(from), sight.x(to));
        Rect::from_center_size(
            pos2(f32::midpoint(left, right), middle),
            vec2((right - left).max(tokens::HAIRLINE), high),
        )
    };
    let painter = ui.painter();
    let Some(cutout) = cutout(at) else {
        for fix in sight.prop(clip, at).into_iter().flat_map(fixes) {
            let bar = fix.place(sight, clip, strip);
            let picked = desk.app.session.keys.contains(&fix.from.id);
            let color = if clip.locked { tokens::faded(tokens::FIX, tokens::DISABLED) } else { tokens::FIX };
            painter.rect_filled(bar, tokens::RADIUS_SMALL, color);
            if picked || lit.fix == Some(fix.from.id) {
                frame(painter, bar, tokens::RADIUS_SMALL, tokens::TEXT);
            }
            // The end he would take hold of.
            for key in [Some(fix.from), fix.to].into_iter().flatten().filter(|key| lit.key == Some(key.id)) {
                let x = sight.at(key.frame);
                painter.vline(
                    x,
                    bar.expand(tokens::HAIRLINE * 2.0).y_range(),
                    app_ui_kit::Stroke::new(2.0, tokens::TEXT),
                );
            }
        }
        return;
    };
    let [made, newest] = desk.app.cutout_made(cutout);
    for (all, amount) in [(made, tokens::MADE_LINE), (newest, 1.0)] {
        let color = tokens::mix(tokens::accent(), amount, tokens::surface());
        for part in all {
            painter.rect_filled(across(part, tokens::PART_LINE), tokens::SQUARE, color);
        }
    }
    if let Some((_, way)) = desk.pointed_before.run.filter(|(of, _)| *of == cutout)
        && let Some(reach) = desk.app.cutout_reach(cutout, way)
    {
        dashed(painter, across(reach, strip.height() - 2.0 * tokens::SPACE_1), tokens::accent());
    }
    for mark in desk.app.cutout_marks(cutout) {
        let (place, half) = (pos2(sight.x(mark.at), middle), tokens::HINT_MARK / 2.0);
        painter.circle_filled(place, half + tokens::HAIRLINE, tokens::surface());
        if mark.is_painted {
            painter.circle_filled(place, half, tokens::accent());
        } else {
            painter.circle_stroke(place, half - tokens::HAIRLINE / 2.0, hairline(tokens::accent()));
        }
    }
}
