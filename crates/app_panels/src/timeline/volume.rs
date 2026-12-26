//! The volume as a line over the waveform, in a row that is high enough: even steps in loudness, with 0 dB in the
//! middle and silence at the bottom. Its points are the keyframes of the volume.

use super::clips::{Lit, draw_key};
use super::curves;
use super::hand::{Doing, Grip, Hand};
use super::sight::{Clip, Hit, Sight};
use super::view::nearest;
use app_commands::value_rows::is_volume;
use app_commands::{App, OnLine};
use app_project::{Address, Key, KeyId, Prop};
use app_time::Frame;
use app_ui_kit::paint::{dashes, diamond, hairline, tag, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Pos2, Rect, Shape, Stroke, Ui, numbers, pos2, vec2};

/// Silence, and the loudest there is.
const RANGE: [f64; 2] = [-60.0, 12.0];
/// Twice as high for each so many dB. It puts 0 in the middle.
const LAW: f64 = 40.0;
/// What stands beside a row, and beside one with more room.
const FEW: [f64; 4] = [12.0, 0.0, -12.0, -60.0];
const MANY: [f64; 6] = [12.0, 0.0, -6.0, -12.0, -24.0, -60.0];
/// Rows as high as this have room for the many.
const HIGH: f32 = 120.0;

/// A row with a line: whose it is, the value, and where it is.
type Line<'a> = (&'a Clip, &'a Address, Rect);

/// How far up a volume stands: 0 at the bottom, 1 at the top. A call of its own: worked out inside `draw`, the compiler
/// (Rust 1.97.0) crashes on it when it makes the program for Windows.
#[inline(never)]
fn share(decibel: f64) -> f64 {
    let [low, high] = RANGE.map(|n| 10_f64.powf(n / LAW));
    (10_f64.powf(decibel.clamp(RANGE[0], RANGE[1]) / LAW) - low) / (high - low)
}

/// The volume so far up.
fn volume_at(share: f64) -> f64 {
    let [low, high] = RANGE.map(|n| 10_f64.powf(n / LAW));
    (LAW * (low + share.clamp(0.0, 1.0) * (high - low)).log10()).clamp(RANGE[0], RANGE[1])
}

fn room(strip: Rect) -> [f32; 2] {
    let [over, under] = tokens::LEVEL_ROOM;
    [strip.top() + over, strip.bottom() - under]
}

fn height(strip: Rect, decibel: f64) -> f32 {
    let [top, bottom] = room(strip);
    bottom - share(decibel) as f32 * (bottom - top)
}

/// Where a point stands in the window.
pub fn place(sight: &Sight, key: &Key, strip: Rect) -> Pos2 {
    pos2(sight.at(key.frame), height(strip, key.value.number().unwrap_or(0.0)))
}

fn nearest_point(sight: &Sight, (clip, at, strip): Line<'_>, to: Pos2, within: f32) -> Option<Key> {
    let far = |k: &&Key| place(sight, k, strip).distance(to);
    let nearest = sight.keys(clip, at).iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    nearest.filter(|k| far(k) <= within).cloned()
}

/// What is under the pointer in a row with a line.
pub fn hit(app: &App, sight: &Sight, line: Line<'_>, to: Pos2) -> Hit {
    let (clip, at, strip) = line;
    let layer = clip.layer.id;
    if let Some(key) = nearest_point(sight, line, to, tokens::POINT_HIT) {
        return Hit::Key { layer, key: key.id, frame: key.frame };
    }
    let (span, exact) = (clip.layer.span, sight.frame(to.x));
    let is_inside = exact >= span.start.0 as f64 && exact < span.end.0 as f64;
    let here = sight.prop(clip, at).filter(|_| is_inside && app.is_free_to_draw(at)).and_then(|p| volume(p, exact));
    if here.is_some_and(|v| (height(strip, v) - to.y).abs() <= tokens::LEVEL_HIT) {
        let frame = nearest(exact).max(span.start).min(span.end + Frame(-1));
        return Hit::Line { layer, at: at.clone(), frame };
    }
    Hit::Row(layer)
}

fn volume(prop: &Prop, frame: f64) -> Option<f64> {
    prop.keyed_value(frame).number()
}

/// What Backspace is about when the pointer is over a row with a line, but not on its field. `rect` = the row.
pub fn beside(app: &App, at: &Address, rect: Rect) -> Option<OnLine> {
    let is_line = rect.height() >= tokens::LEVEL_LEAST && is_volume(app.store.project(), at);
    (is_line && app.is_free_to_draw(at)).then_some(OnLine::Beside)
}

/// Keys and commands about one value work on the volume when the pointer is anywhere in its row.
pub fn point_at(app: &mut App, sight: &Sight, to: Pos2) {
    let Some(line) = sight.lines().find(|(.., strip)| strip.contains(to)) else { return };
    let near = nearest_point(sight, line, to, tokens::POINT_NEAR).map(|k| OnLine::Point(k.id));
    let on = beside(app, line.1, line.2).map(|beside| near.unwrap_or(beside));
    let pointed = &mut app.session.pointed;
    (pointed.value, pointed.component, pointed.line) = (Some(line.1.clone()), None, on);
}

/// He takes hold of this point. `None` = it is not on a line that he can draw.
pub fn point(app: &App, sight: &Sight, to: Pos2, key: KeyId) -> Option<Grip> {
    let (clip, at, _) = sight.lines().find(|(_, at, strip)| strip.contains(to) && app.is_free_to_draw(at))?;
    let key = sight.keys(clip, at).iter().find(|k| k.id == key)?;
    Some(Grip { at: at.clone(), key: Some(key.id), was: key.value.number()? })
}

/// He takes hold of the line at this time, which may be between two frames.
pub fn line(app: &App, at: &Address, frame: f64) -> Option<Grip> {
    // What he has changed without a key goes away with the first pull.
    let mut keyed = app.store.project().prop(at)?.clone();
    keyed.let_go();
    let was = volume(&keyed, frame)?;
    Some(Grip { at: at.clone(), key: None, was })
}

/// How many dB louder it is when he has gone so far down from where he took hold. `steps` = to whole dB.
pub fn pulled(app: &App, sight: &Sight, grip: &Grip, down: f32, steps: bool) -> f64 {
    let strip = sight.lines().find(|(_, at, _)| **at == grip.at).map(|(.., strip)| strip);
    let (Some(strip), Some(spec)) = (strip, app.store.project().spec(&grip.at)) else { return 0.0 };
    if down == 0.0 {
        return 0.0;
    }
    let [top, bottom] = room(strip);
    let now = (bottom - height(strip, grip.was) - down) / (bottom - top);
    numbers::rounded(volume_at(f64::from(now)), &spec, steps) - grip.was
}

/// `−16`, and a sign for silence.
fn number(decibel: f64) -> String {
    if decibel <= RANGE[0] {
        return "\u{2212}\u{221e}".to_owned();
    }
    let words = numbers::shown(decibel.abs(), 1);
    match decibel {
        _ if words == "0" => words,
        d if d < 0.0 => format!("\u{2212}{words}"),
        _ => format!("+{words}"),
    }
}

/// The numbers of the scale, at the right end of the names, under the field.
pub fn numbers(ui: &Ui, desk: &Desk, clip: &Clip, at: &Address, rect: Rect) {
    if rect.height() < tokens::LEVEL_NUMBERS || !is_volume(desk.app.store.project(), at) {
        return;
    }
    let color = tokens::faded(tokens::TEXT_MUTED, if clip.layer.sound_off { tokens::DISABLED } else { 1.0 });
    let half = tokens::SUB_ROW / 2.0;
    let of_scale: &[f64] = if rect.height() < HIGH { &FEW } else { &MANY };
    let mut free = rect.top() + tokens::SUB_ROW;
    for decibel in of_scale {
        let y = height(rect, *decibel);
        if y - tokens::SPACE_2 / 2.0 < free {
            continue;
        }
        free = y + tokens::SPACE_2 / 2.0;
        let line = Rect::from_x_y_ranges(rect.x_range(), y - half..=y + half);
        let line = line.with_max_x(rect.right() - tokens::SPACE_2);
        text_in(ui.painter(), line, Align2::RIGHT_CENTER, &number(*decibel), Type::Ruler, color);
    }
}

/// The line with its points.
pub fn draw(ui: &Ui, desk: &Desk, sight: &Sight, line: Line<'_>, lit: &Lit) {
    let (clip, at, strip) = line;
    let Some(prop) = sight.prop(clip, at) else { return };
    let span = clip.layer.span;
    let along = strip.with_min_x(clip.rect.left()).with_max_x(clip.rect.right());
    let zero = height(strip, 0.0).round() + tokens::HAIRLINE / 2.0;
    let ends = [along.left(), along.right()].map(|x| pos2(x, zero));
    dashes(ui.painter(), ends[0], ends[1], hairline(tokens::BORDER_CONTROL));
    if desk.app.is_free_to_draw(at) {
        let points = points(sight, prop, along.intersect(ui.clip_rect()), strip);
        let is_lit = lit.line.as_ref().is_some_and(|(on, _)| on == at);
        let color = if prop.is_animated() { tokens::KEY } else { tokens::TEXT };
        let color = if clip.layer.sound_off { tokens::faded(color, tokens::DISABLED) } else { color };
        let wide = if is_lit { tokens::LEVEL_LINE_LIT } else { tokens::LEVEL_LINE };
        let painter = ui.painter().with_clip_rect(along.intersect(ui.clip_rect()));
        painter.add(Shape::line(points.clone(), Stroke::new(tokens::LEVEL_EDGE, tokens::surface())));
        painter.add(Shape::line(points, Stroke::new(wide, color)));
        if let Some((_, frame)) = lit.line.as_ref().filter(|_| is_lit) {
            let here = pos2(sight.at(*frame), height(strip, volume(prop, frame.0 as f64).unwrap_or(0.0)));
            // Where a click makes a point.
            diamond(ui.painter(), here, tokens::KEY_SIZE_ROW, tokens::surface(), hairline(color));
        }
    } else {
        curves::draw(ui, desk, sight, &clip.layer, at, (strip, Some(&|n| height(strip, n))));
    }
    for key in &prop.keys {
        let inside = key.frame >= span.start && key.frame <= span.end;
        draw_key(ui.painter(), desk, key, place(sight, key, strip), lit.key == Some(key.id), inside);
    }
}

/// The line where it is seen, with a corner at every point and a step where one is held.
fn points(sight: &Sight, prop: &Prop, seen: Rect, strip: Rect) -> Vec<Pos2> {
    let [first, last] = [seen.left(), seen.right()].map(|x| sight.frame(x));
    let at = |frame: f64| volume(prop, frame).map(|v| pos2(sight.x(frame), height(strip, v)));
    if !prop.is_animated() {
        return [first, last].into_iter().filter_map(at).collect();
    }
    /// So close before a point that nothing is between.
    const JUST_BEFORE: f64 = 1e-4;
    let corners = prop.keys.iter().map(|k| k.frame.0 as f64).filter(|f| *f > first && *f < last);
    let mut out = Vec::new();
    let mut from = first;
    let step = sight.frames(tokens::CURVE_STEP);
    for to in corners.chain([last]) {
        let count = ((to - from) / step).ceil().max(1.0) as usize;
        out.extend((0..count).map(|i| from + step * i as f64).filter_map(at));
        out.extend(at(to - JUST_BEFORE));
        from = to;
    }
    out.extend(at(last));
    out
}

/// The volume in numbers beside the pointer, while he drags and when he is on the line.
pub fn says(ui: &Ui, desk: &Desk, sight: &Sight, hand: &Hand, lit: &Lit) {
    let prop = |at: &Address| desk.app.store.project().prop(at);
    let of_key = |at: &Address, key: KeyId| prop(at)?.key(key)?.value.number();
    let now = match hand.doing() {
        Some(Doing::Points { grip, .. }) => grip.key.and_then(|k| of_key(&grip.at, k)),
        Some(Doing::Line { frame, grip }) => prop(&grip.at).and_then(|p| volume(p, *frame)),
        Some(_) => None,
        None => match (&lit.line, lit.key) {
            (Some((at, frame)), _) => prop(at).and_then(|p| volume(p, frame.0 as f64)),
            (None, Some(key)) => sight.lines().find_map(|(_, at, _)| of_key(at, key)),
            _ => None,
        },
    };
    if let Some(now) = now {
        beside_pointer(ui, &format!("{} {}", number(now), app_labels::text("unit.decibel")));
    }
}

/// What he drags, in numbers beside the pointer.
pub fn beside_pointer(ui: &Ui, words: &str) {
    let Some(pointer) = ui.ctx().pointer_latest_pos() else { return };
    let [right, down] = tokens::BESIDE_POINTER;
    let inside = ui.clip_rect().shrink2(vec2(right, tokens::TAG / 2.0));
    if !inside.is_positive() {
        return;
    }
    tag(ui.painter(), inside.clamp(pointer + vec2(right, down)), words);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_stands_in_the_middle_and_silence_at_the_bottom() {
        let spec = &app_project::schema::VOLUME[0];
        assert_eq!([spec.min, spec.max], RANGE.map(Some));
        assert_eq!([share(-60.0), share(12.0)], [0.0, 1.0]);
        assert!((share(0.0) - 0.49).abs() < 0.02, "{}", share(0.0));
        for decibel in [-60.0, -24.5, -6.0, 0.0, 3.2, 12.0] {
            assert!((volume_at(share(decibel)) - decibel).abs() < 1e-9);
        }
        assert!([volume_at(-1.0), volume_at(2.0)].iter().zip(RANGE).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    #[test]
    fn a_number_has_its_sign() {
        assert_eq!([-60.0, -16.0, -0.02, 0.0, 2.5].map(number), ["−∞", "−16", "0", "0", "+2.5"]);
    }
}
