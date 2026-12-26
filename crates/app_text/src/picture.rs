//! What a text layer looks like at a moment.

use crate::animate::{Look, animate, moves_letters, still_looks};
use crate::color_glyph::ColorPart;
use crate::face::Glyph;
use crate::fonts::Fonts;
use crate::layout::{Layout, layout};
use crate::style::text_values;
use app_geom::draw::{Cap, Drawn, Ink, Join, Mark, Pen, Side};
use app_project::{Address, Eval, Expression, Expressions, Fault, LayerId, Moment, Thing, Value};
use kurbo::{Affine, Rect, Shape};
use std::sync::Arc;

/// A corner longer than this many half widths is cut off, so an M does not grow spikes.
const MITER_LIMIT: f64 = 6.0;

#[derive(Debug, Clone)]
pub struct TextPicture {
    /// Where the letters stand, with room made by tracking and axes. For the caret and for what the pointer hits.
    pub layout: Layout,
    /// Bottom first.
    pub drawn: Vec<Drawn>,
}

/// Runs code that can ask how large a text is: what `app_expr` can not know, as it has no fonts.
pub struct Measuring {
    pub runner: Arc<dyn Expressions + Send + Sync>,
    pub fonts: Arc<Fonts>,
}

impl Expressions for Measuring {
    fn run(&self, eval: &Eval<'_>, at: &Address, code: &Expression, value: &Value, frame: f64) -> Result<Value, Fault> {
        self.runner.run(eval, at, code, value, frame)
    }

    /// Around the letters as he wrote them, before animators move them.
    fn text_box(&self, eval: &Eval<'_>, layer: LayerId, frame: f64) -> Option<[f64; 4]> {
        let comp = eval.project().comp_of(Thing::Layer(layer))?.id;
        let picture = text_picture(eval, &self.fonts, layer, Moment { comp, frame }, true)?;
        let bounds = picture.bounds();
        Some([bounds.x0, bounds.y0, bounds.x1, bounds.y1])
    }
}

/// `None` when it is no text layer. `is_still` = as he typed it, without animators: while he types.
pub fn text_picture(
    eval: &Eval<'_>,
    fonts: &Fonts,
    layer: LayerId,
    moment: Moment,
    is_still: bool,
) -> Option<TextPicture> {
    let values = text_values(eval, fonts, layer, moment)?;
    let mut layout = layout(&values, fonts, !is_still && moves_letters(eval, layer, moment));
    let looks = match is_still {
        true => still_looks(&layout),
        false => animate(eval, layer, moment, &values, &mut layout),
    };
    let (side, join) = (values.paragraph.stroke_side, values.paragraph.stroke_join);
    let mut drawn = Vec::new();
    let line = |look: &Look, width: f64, side: Side| {
        let pen = Pen { width, side, join, cap: Cap::Butt, miter_limit: MITER_LIMIT, dash: None, dash_shift: 0.0 };
        (look.stroke_width > 0.0).then_some((Mark::Stroke(pen), look.stroke_color))
    };
    if side == Side::Outside {
        // Behind every letter, so it never covers the one beside it.
        for (i, look) in looks.iter().enumerate() {
            put(&layout, i, look, line(look, look.stroke_width * 2.0, Side::Center), &mut drawn);
        }
    }
    for (i, look) in looks.iter().enumerate() {
        put(&layout, i, look, Some((Mark::Fill, look.color)), &mut drawn);
        if side != Side::Outside {
            put(&layout, i, look, line(look, look.stroke_width, side), &mut drawn);
        }
    }
    Some(TextPicture { layout, drawn })
}

fn put(layout: &Layout, letter: usize, look: &Look, mark: Option<(Mark, [f64; 4])>, out: &mut Vec<Drawn>) {
    let (Some((mark, color)), Some(letter)) = (mark, layout.letters.get(letter)) else { return };
    let Some(line) = layout.lines.get(letter.line) else { return };
    if letter.is_space || letter.is_break || look.opacity <= 0.0 || look.place.determinant() == 0.0 {
        return;
    }
    let scale = letter.pixels / letter.face.units;
    if scale <= 0.0 {
        return;
    }
    let mark = match mark {
        // The outline is in units of the font, so its pen is too.
        Mark::Stroke(pen) => Mark::Stroke(Pen { width: pen.width / scale, ..pen }),
        Mark::Fill => Mark::Fill,
    };
    for glyph in &look.glyphs {
        let Glyph { outline, colors, .. } = look.instance.glyph(glyph.id);
        let at = (letter.x + glyph.x * letter.pixels, line.y - letter.up - glyph.y * letter.pixels);
        let place = look.place * Affine::translate(at) * Affine::scale_non_uniform(scale, -scale);
        let one = |outline, ink, opacity: f64, place| {
            let opacity = opacity * look.opacity;
            Drawn { outline, mark, ink, opacity, place, blur: look.blur, clip: look.clip }
        };
        // One with its own colours has no line around it: that would go around every part of it.
        if !colors.is_empty() && mark == Mark::Fill {
            let ink = |p: &ColorPart| p.ink.clone().unwrap_or(Ink::Color(color));
            out.extend(colors.iter().map(|p| one(p.outline.clone(), ink(p), p.opacity, place * p.place)));
        } else if colors.is_empty() && !outline.is_empty() {
            out.push(one(outline, Ink::Color(color), 1.0, place));
        }
    }
}

impl TextPicture {
    /// The box of the text as it stands: what the handles in the viewer are around.
    pub fn bounds(&self) -> Rect {
        let Layout { left, size: [width, height], .. } = self.layout;
        Rect::new(left, 0.0, left + width, height)
    }

    /// Everything that is drawn, also what an animator moves out of the box. `None` when nothing is.
    pub fn ink_bounds(&self) -> Option<Rect> {
        let one = |d: &Drawn| {
            let pen = match d.mark {
                Mark::Stroke(pen) if pen.join == Join::Miter => pen.width / 2.0 * MITER_LIMIT,
                Mark::Stroke(pen) => pen.width / 2.0,
                Mark::Fill => 0.0,
            };
            let around = d.outline.bounding_box().inflate(pen, pen);
            let around = d.place.transform_rect_bbox(around).inflate(d.blur * 1.5, d.blur * 1.5);
            d.clip.map_or(around, |clip| around.intersect(clip))
        };
        self.drawn.iter().map(one).reduce(|a, b| a.union(b))
    }
}
