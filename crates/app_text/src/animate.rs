//! What the animators do to the letters, in the order they are in the list. A later one moves what the earlier ones made.

use crate::change::does_anything;
use crate::face::{Instance, Placed, Setting};
use crate::layout::{Layout, Letter};
use crate::lines::flow;
use crate::style::TextValues;
use crate::timing::{Channel, Clock, Timing};
use crate::units::{Unit, UnitBox, bounds, unit_boxes};
use app_project::schema::AXIS;
use app_project::{Eval, Family, Item, LayerId, Moment, Thing, Values};
use kurbo::{Affine, Rect, Vec2};
use std::sync::Arc;

/// Room around a unit that is clipped to its own box, in shares of the size: some letters lean out a little.
const CLIP_ROOM: f64 = 0.06;

/// How one letter looks now.
#[derive(Debug, Clone)]
pub(crate) struct Look {
    pub place: Affine,
    pub opacity: f64,
    pub blur: f64,
    pub color: [f64; 4],
    pub stroke_color: [f64; 4],
    pub stroke_width: f64,
    pub clip: Option<Rect>,
    pub instance: Arc<Instance>,
    pub glyphs: Vec<Placed>,
}

struct Running<'a> {
    values: Values<'a>,
    axes: Vec<(String, f64)>,
    units: Vec<UnitBox>,
    timing: Timing,
}

pub(crate) fn animators<'a>(eval: &Eval<'a>, layer: LayerId) -> impl Iterator<Item = &'a Item> {
    let items = eval.project().items(Thing::Layer(layer)).map_or(&[][..], |items| items.of(Family::Animator));
    items.iter().filter(|i| i.enabled && i.kind.as_str() == "letters")
}

/// Ligatures come apart when letters move one by one.
pub(crate) fn moves_letters(eval: &Eval<'_>, layer: LayerId, moment: Moment) -> bool {
    let unit = |item: &Item| Unit::from_code(&eval.values(Thing::Item(item.id), moment).choice("unit"));
    animators(eval, layer).any(|item| does_anything(item) && unit(item) == Unit::Letter)
}

pub(crate) fn still_looks(layout: &Layout) -> Vec<Look> {
    let look = |letter: &Letter| Look {
        place: Affine::IDENTITY,
        opacity: 1.0,
        blur: 0.0,
        color: letter.style.color,
        stroke_color: letter.style.stroke_color,
        stroke_width: letter.style.stroke_width,
        clip: None,
        instance: Arc::clone(&letter.instance),
        glyphs: letter.glyphs.clone(),
    };
    layout.letters.iter().map(look).collect()
}

/// Moves the letters of `layout` where the widths change, and gives how each one looks.
pub(crate) fn animate(
    eval: &Eval<'_>,
    layer: LayerId,
    moment: Moment,
    text: &TextValues,
    layout: &mut Layout,
) -> Vec<Look> {
    let mut looks = still_looks(layout);
    let Some(clock) = clock(eval, layer, moment) else { return looks };
    let running: Vec<Running<'_>> = animators(eval, layer)
        .map(|item| {
            let values = eval.values(Thing::Item(item.id), moment);
            let units = unit_boxes(layout, Unit::from_code(&values.choice("unit")));
            let axes = item.params.iter().filter_map(|(key, _)| {
                let tag = key.as_str().strip_prefix(AXIS)?;
                Some((tag.to_owned(), values.number(key.as_str())))
            });
            Running { axes: axes.collect(), timing: Timing::new(&values, units.len(), clock), units, values }
        })
        .collect();
    let mut settings: Vec<Setting> = layout.letters.iter().map(|l| l.setting.clone()).collect();
    for one in &running {
        one.move_apart(layout);
        one.move_axes(layout, &mut looks, &mut settings);
    }
    flow(text, layout);
    for one in &running {
        one.change(layout, &mut looks);
    }
    looks
}

fn clock(eval: &Eval<'_>, layer: LayerId, moment: Moment) -> Option<Clock> {
    let owner = Thing::Layer(layer);
    let span = eval.project().layer(layer)?.span;
    Some(Clock {
        frame: eval.own_frame(owner, moment)?,
        start: span.start.0 as f64,
        end: span.end.0 as f64,
        per_second: eval.project().fps_of(owner)?.per_second(),
    })
}

fn mixed(from: [f64; 4], to: [f64; 4], share: f64) -> [f64; 4] {
    let share = share.clamp(0.0, 1.0);
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
}

impl Running<'_> {
    /// With how much of the change every letter has.
    fn letters(&self, channel: Channel) -> impl Iterator<Item = (usize, f64)> {
        self.units.iter().enumerate().flat_map(move |(i, unit)| {
            let weight = self.timing.weight(i, channel);
            unit.letters.iter().map(move |letter| (*letter, weight))
        })
    }

    /// Tracking and line height. Lines end where they ended before.
    fn move_apart(&self, layout: &mut Layout) {
        if self.values.is_on("tracking_on") {
            let tracking = self.values.number("tracking") / 1000.0;
            for (i, weight) in self.letters(Channel::Tracking) {
                let Some(letter) = layout.letters.get_mut(i) else { continue };
                letter.advance += tracking * letter.size * weight;
            }
        }
        if !self.values.is_on("line_height_on") {
            return;
        }
        let height = self.values.share("line_height");
        // What the first unit on a line does counts for the whole line. The first line stays.
        let mut weights: Vec<Option<f64>> = vec![None; layout.lines.len()];
        for (i, weight) in self.letters(Channel::LineHeight) {
            let line = layout.letters.get(i).and_then(|l| weights.get_mut(l.line));
            line.into_iter().for_each(|w| _ = w.get_or_insert(weight));
        }
        let mut down = 0.0;
        for (line, weight) in layout.lines.iter_mut().zip(weights).skip(1) {
            down += height * line.size * weight.unwrap_or(0.0);
            line.y += down;
        }
    }

    fn move_axes(&self, layout: &mut Layout, looks: &mut [Look], settings: &mut [Setting]) {
        if self.axes.is_empty() {
            return;
        }
        let keeps_spacing = self.values.is_on("keep_spacing");
        for (i, weight) in self.letters(Channel::Axes) {
            let (Some(letter), Some(look), Some(setting)) =
                (layout.letters.get_mut(i), looks.get_mut(i), settings.get_mut(i))
            else {
                continue;
            };
            let face = &letter.face;
            let next = face.moved(setting, &self.axes, weight);
            if next == *setting {
                continue;
            }
            let (was, now) = (Arc::clone(&look.instance), face.at(&next));
            // Glyphs of one letter follow each other as they widen.
            let mut wider = 0.0;
            for glyph in &mut look.glyphs {
                glyph.x += wider;
                wider += now.glyph(glyph.id).advance - was.glyph(glyph.id).advance;
            }
            if keeps_spacing {
                look.glyphs.iter_mut().for_each(|g| g.x -= wider / 2.0);
            } else {
                letter.advance += wider * letter.pixels;
            }
            (look.instance, *setting) = (now, next);
        }
    }

    fn change(&self, layout: &Layout, looks: &mut [Look]) {
        for (i, unit) in self.units.iter().enumerate() {
            let weight = |channel| self.timing.weight(i, channel);
            let bounds = bounds(layout, &unit.letters);
            let (moved, clip) = (self.moved(bounds, &weight), self.clip(layout, unit, bounds));
            for letter in &unit.letters {
                let Some(look) = looks.get_mut(*letter) else { continue };
                look.place = moved * look.place;
                look.clip = clip.or(look.clip);
                self.recolor(look, &weight);
            }
        }
    }

    /// Bigger, slanted, turned, then moved, all around the unit's anchor.
    fn moved(&self, bounds: Rect, weight: &dyn Fn(Channel) -> f64) -> Affine {
        let v = &self.values;
        let mut out = Affine::IDENTITY;
        if v.is_on("scale_on") {
            let [x, y] = v.pair("scale").map(|s| s / 100.0 - 1.0);
            // The same change both ways stays the same both ways, also in a wiggle.
            let second = if x == y { Channel::ScaleX } else { Channel::ScaleY };
            out = Affine::scale_non_uniform(1.0 + x * weight(Channel::ScaleX), 1.0 + y * weight(second));
        }
        if v.is_on("skew_on") {
            let slant = (v.number("skew") * weight(Channel::Skew)).clamp(-89.0, 89.0).to_radians().tan();
            out = Affine::skew(-slant, 0.0) * out;
        }
        if v.is_on("rotation_on") {
            out = Affine::rotate((v.number("rotation") * weight(Channel::Rotation)).to_radians()) * out;
        }
        let [x, y] = v.pair("anchor").map(|a| a / 100.0);
        let anchor = Vec2::new(bounds.x0 + bounds.width() * x, bounds.y0 + bounds.height() * y);
        out = Affine::translate(anchor) * out * Affine::translate(-anchor);
        if v.is_on("position_on") {
            let [x, y] = v.pair("position");
            out = out.then_translate(Vec2::new(x * weight(Channel::PositionX), y * weight(Channel::PositionY)));
        }
        out
    }

    /// The box stands still while the unit moves in it.
    fn clip(&self, layout: &Layout, unit: &UnitBox, bounds: Rect) -> Option<Rect> {
        if !self.values.is_on("clip_to_box_on") || !self.values.is_on("clip_to_box") {
            return None;
        }
        let line = |i: Option<&usize>| layout.lines.get(layout.letters.get(*i?)?.line);
        let (first, last) = (line(unit.letters.first())?, line(unit.letters.last())?);
        let room = first.size * CLIP_ROOM;
        Some(Rect::new(bounds.x0 - room, first.y - first.ascent, bounds.x1 + room, last.y + last.descent))
    }

    fn recolor(&self, look: &mut Look, weight: &dyn Fn(Channel) -> f64) {
        let v = &self.values;
        if v.is_on("opacity_on") {
            look.opacity *= (1.0 + (v.share("opacity") - 1.0) * weight(Channel::Opacity)).clamp(0.0, 1.0);
        }
        if v.is_on("blur_on") {
            look.blur += (v.number("blur") * weight(Channel::Blur)).max(0.0);
        }
        if v.is_on("fill_color_on") {
            look.color = mixed(look.color, v.color("fill_color"), weight(Channel::Color));
        }
        if v.is_on("stroke_color_on") {
            look.stroke_color = mixed(look.stroke_color, v.color("stroke_color"), weight(Channel::Color));
        }
        if v.is_on("stroke_width_on") {
            let to = v.number("stroke_width");
            look.stroke_width = (look.stroke_width + (to - look.stroke_width) * weight(Channel::StrokeWidth)).max(0.0);
        }
    }
}
