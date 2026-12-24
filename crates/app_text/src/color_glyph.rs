//! Letters that bring their own colours: emoji and the like. They are outlines on top of each other (`COLR` in the
//! font file), each with a colour or a gradient, so they stay sharp at any size and move like any letter.

use app_geom::draw::{Ink, InkStop};
use kurbo::{Affine, BezPath, Rect, Shape};
use skrifa::GlyphId;
use skrifa::font::Font;
use skrifa::font::glyph::color::{Brush, Color, ColorStop, CompositeMode, PaintSink};
use std::sync::Arc;

/// The number a font writes for the colour the text has.
const COLOR_OF_TEXT: u16 = u16::MAX;

/// One outline of such a letter, bottom first.
#[derive(Debug, Clone)]
pub(crate) struct ColorPart {
    pub outline: Arc<BezPath>,
    /// From the outline to the units of the font.
    pub place: Affine,
    /// `None`: the colour the text has.
    pub ink: Option<Ink>,
    pub opacity: f64,
}

/// Empty when the letter has no colours of its own. `outline` gives that of another glyph in the same font.
pub(crate) fn color_parts(font: &Font, id: u32, outline: impl Fn(GlyphId) -> BezPath) -> Vec<ColorPart> {
    let Some(glyph) = font.color_glyphs().get(GlyphId::new(id)) else { return Vec::new() };
    let palette = font.palettes().get(0).map(|p| p.colors()).unwrap_or_default();
    let mut painter = Painter { outline, palette, places: Vec::new(), clips: Vec::new(), hidden: 0, parts: Vec::new() };
    // Half a letter is worse than one in a single colour.
    if glyph.paint(&mut painter).is_err() { Vec::new() } else { painter.parts }
}

struct Painter<'a, F> {
    outline: F,
    palette: &'a [Color],
    places: Vec<Affine>,
    /// Where paint may go, with the place that was in force. Only the innermost counts: a part is one outline.
    clips: Vec<(BezPath, Affine)>,
    /// How many layers deep in something that is not to be seen.
    hidden: usize,
    parts: Vec<ColorPart>,
}

impl<F> Painter<'_, F> {
    fn place(&self) -> Affine {
        self.places.last().copied().unwrap_or_default()
    }

    /// As shown on screen. `None`: the colour of the text.
    fn color(&self, index: u16, alpha: f32) -> Option<[f64; 4]> {
        let color = self.palette.get(usize::from(index)).filter(|_| index != COLOR_OF_TEXT)?;
        let part = |n: u8| f64::from(n) / 255.0;
        Some([part(color.red), part(color.green), part(color.blue), part(color.alpha) * f64::from(alpha)])
    }

    /// `at` moves a stop to where the gradient of the engine has it.
    fn stops(&self, stops: &[ColorStop], at: impl Fn(f64) -> f64) -> Arc<[InkStop]> {
        let color = |s: &ColorStop| self.color(s.palette_index, s.alpha).unwrap_or([0.0, 0.0, 0.0, f64::from(s.alpha)]);
        stops.iter().map(|s| InkStop { at: at(f64::from(s.offset)).clamp(0.0, 1.0), color: color(s) }).collect()
    }

    fn ink(&self, brush: &Brush<'_>) -> (Option<Ink>, f64) {
        let point = |p: skrifa::raw::types::Point<f32>| [f64::from(p.x), f64::from(p.y)];
        let ink = match brush {
            Brush::Solid { palette_index, alpha } => match self.color(*palette_index, *alpha) {
                Some(color) => Ink::Color(color),
                None => return (None, f64::from(*alpha)),
            },
            Brush::LinearGradient { p0, p1, color_stops, .. } => {
                Ink::Linear { from: point(*p0), to: point(*p1), stops: self.stops(color_stops, |at| at) }
            }
            Brush::RadialGradient { r0, c1, r1, color_stops, .. } => {
                let (inner, outer) = (f64::from(*r0), f64::from(*r1).max(1e-6));
                let stops = self.stops(color_stops, |at| (inner + (outer - inner) * at) / outer);
                Ink::Radial { center: point(*c1), radius: outer, stops }
            }
            // Around a point: the engine has none of these, and emoji hardly ever do. The middle of it is closest.
            Brush::SweepGradient { color_stops, .. } => {
                let middle = color_stops.get(color_stops.len() / 2);
                let color = middle.and_then(|s| self.color(s.palette_index, s.alpha));
                Ink::Color(color.unwrap_or([0.0, 0.0, 0.0, 1.0]))
            }
        };
        (Some(ink), 1.0)
    }

    /// The outline is written in the pixels of the paint, because a gradient is.
    fn put(&mut self, outline: BezPath, from: Affine, paint: Affine, brush: &Brush<'_>) {
        if self.hidden > 0 || outline.is_empty() || paint.determinant() == 0.0 {
            return;
        }
        let (ink, opacity) = self.ink(brush);
        let outline = Arc::new(paint.inverse() * from * outline);
        self.parts.push(ColorPart { outline, place: paint, ink, opacity });
    }
}

fn affine(m: &skrifa::raw::types::Matrix<f32>) -> Affine {
    Affine::new([m.xx, m.yx, m.xy, m.yy, m.dx, m.dy].map(f64::from))
}

impl<F: Fn(GlyphId) -> BezPath> PaintSink for Painter<'_, F> {
    fn push_transform(&mut self, transform: skrifa::raw::types::Matrix<f32>) {
        self.places.push(self.place() * affine(&transform));
    }

    fn pop_transform(&mut self) {
        self.places.pop();
    }

    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        self.clips.push(((self.outline)(glyph), self.place()));
    }

    fn push_clip_box(&mut self, clip: skrifa::raw::types::BoundingBox<f32>) {
        let [x0, y0, x1, y1] = [clip.x_min, clip.y_min, clip.x_max, clip.y_max].map(f64::from);
        self.clips.push((Rect::new(x0, y0, x1, y1).to_path(0.1), self.place()));
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        if let Some((outline, from)) = self.clips.last().cloned() {
            self.put(outline, from, self.place(), &brush);
        }
    }

    fn fill_glyph(&mut self, glyph: GlyphId, own: Option<skrifa::raw::types::Matrix<f32>>, brush: Brush<'_>) {
        let from = self.place();
        let paint = own.map_or(from, |own| from * affine(&own));
        self.put((self.outline)(glyph), from, paint, &brush);
    }

    fn push_layer(&mut self, mode: CompositeMode) {
        use CompositeMode::{Clear, Dest, DestIn, DestOut, HardLight, Overlay, SoftLight};
        // What only takes away, and what only shades the part below (the folds of a flag), is left out.
        let unseen = matches!(mode, Clear | Dest | DestIn | DestOut | HardLight | Overlay | SoftLight);
        if self.hidden > 0 || unseen {
            self.hidden += 1;
        }
    }

    fn pop_layer(&mut self) {
        self.hidden = self.hidden.saturating_sub(1);
    }
}

/// Is this usually a picture in colours, and not a letter?
pub(crate) fn is_emoji(letter: &str) -> bool {
    // The mark after a sign that asks for its coloured form.
    letter.contains('\u{fe0f}') || letter.chars().next().is_some_and(|c| in_color(c as u32))
}

/// `Emoji_Presentation` in the tables of Unicode. Above 1F000 also the few signs that are not: no font of letters has
/// those either.
fn in_color(c: u32) -> bool {
    const FEW: &[(u32, u32)] = &[
        (0x231A, 0x231B),
        (0x23E9, 0x23EC),
        (0x23F0, 0x23F0),
        (0x23F3, 0x23F3),
        (0x25FD, 0x25FE),
        (0x2614, 0x2615),
        (0x2648, 0x2653),
        (0x267F, 0x267F),
        (0x2693, 0x2693),
        (0x26A1, 0x26A1),
        (0x26AA, 0x26AB),
        (0x26BD, 0x26BE),
        (0x26C4, 0x26C5),
        (0x26CE, 0x26CE),
        (0x26D4, 0x26D4),
        (0x26EA, 0x26EA),
        (0x26F2, 0x26F3),
        (0x26F5, 0x26F5),
        (0x26FA, 0x26FA),
        (0x26FD, 0x26FD),
        (0x2705, 0x2705),
        (0x270A, 0x270B),
        (0x2728, 0x2728),
        (0x274C, 0x274C),
        (0x274E, 0x274E),
        (0x2753, 0x2755),
        (0x2757, 0x2757),
        (0x2795, 0x2797),
        (0x27B0, 0x27B0),
        (0x27BF, 0x27BF),
        (0x2B1B, 0x2B1C),
        (0x2B50, 0x2B50),
        (0x2B55, 0x2B55),
        (0x1F000, 0x1FAFF),
    ];
    FEW.iter().any(|(from, to)| (*from..=*to).contains(&c))
}
