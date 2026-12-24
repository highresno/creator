//! How the letters look, read from the layer's values and from what parts of the text have of their own.

use crate::face::{Face, Instance, Setting};
use crate::fonts::Fonts;
use app_geom::draw::{Join, Side};
use app_project::content::{Font, StyledText, Tags};
use app_project::schema::AXIS;
use app_project::{Eval, LayerId, Moment, Thing, Value};
use std::ops::Range;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetterCase {
    AsTyped,
    Upper,
    Lower,
    Small,
}

/// Raised or lowered small letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Normal,
    Super,
    Sub,
}

/// The style of a run of letters.
#[derive(Debug, Clone)]
pub struct LetterStyle {
    pub face: Arc<Face>,
    pub setting: Setting,
    pub(crate) instance: Arc<Instance>,
    pub size: f64,
    pub color: [f64; 4],
    pub stroke_width: f64,
    pub stroke_color: [f64; 4],
    /// Thousandths of the size.
    pub tracking: f64,
    /// Up, in pixels.
    pub baseline: f64,
    pub letter_case: LetterCase,
    pub script: Script,
    pub kerning: bool,
    pub ligatures: bool,
    pub features: Tags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

/// Where the lines end and how high the text may be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextBox {
    /// No box: lines end where he ends them.
    Point,
    /// As wide as this, as high as it gets.
    Auto { width: f64 },
    /// `lift` = what share of the room left goes above the text.
    Fixed { width: f64, height: f64, lift: f64 },
    /// The letters get smaller until they fit.
    Shrink { width: f64, height: f64, lift: f64 },
}

/// What counts for the text as a whole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paragraph {
    pub align: Align,
    /// From one line to the next, in shares of the size.
    pub line_height: f64,
    pub word_spacing: f64,
    pub paragraph_spacing: f64,
    pub indent: f64,
    pub text_box: TextBox,
    pub stroke_side: Side,
    pub stroke_join: Join,
}

/// A text layer at a moment, before its letters have a place.
#[derive(Debug, Clone)]
pub struct TextValues {
    pub text: Arc<StyledText>,
    /// One after the other, over the whole text. At least one, also when the text is empty.
    pub runs: Vec<(Range<usize>, Arc<LetterStyle>)>,
    pub paragraph: Paragraph,
}

impl TextBox {
    pub fn width(self) -> Option<f64> {
        match self {
            Self::Point => None,
            Self::Auto { width } | Self::Fixed { width, .. } | Self::Shrink { width, .. } => Some(width.max(1.0)),
        }
    }
}

/// `None` when it is no text layer.
pub fn text_values(eval: &Eval<'_>, fonts: &Fonts, layer: LayerId, moment: Moment) -> Option<TextValues> {
    let values = eval.values(Thing::Layer(layer), moment);
    let Some(Value::StyledText(text)) = values.get("text") else { return None };
    let of_layer = |key: &str| values.get(key);
    let mut runs = Vec::new();
    let mut start = 0;
    for run in &text.runs {
        let end = start + run.length;
        let own = |key: &str| run.style.get(key).cloned().or_else(|| of_layer(key));
        runs.push((start..end, Arc::new(letter_style(fonts, &own)?)));
        start = end;
    }
    if runs.is_empty() {
        runs.push((0..text.text.len(), Arc::new(letter_style(fonts, &of_layer)?)));
    }
    let (width, height) = (values.number("box_width"), values.number("box_height"));
    let lift = match &*values.choice("box_align") {
        "middle" => 0.5,
        "bottom" => 1.0,
        _ => 0.0,
    };
    let paragraph = Paragraph {
        align: match &*values.choice("align") {
            "center" => Align::Center,
            "right" => Align::Right,
            "justify" => Align::Justify,
            _ => Align::Left,
        },
        line_height: values.share("line_height"),
        word_spacing: values.share("word_spacing"),
        paragraph_spacing: values.number("paragraph_spacing"),
        indent: values.number("indent"),
        text_box: match &*values.choice("box") {
            "auto" => TextBox::Auto { width },
            "fixed" => TextBox::Fixed { width, height, lift },
            "shrink" => TextBox::Shrink { width, height, lift },
            _ => TextBox::Point,
        },
        stroke_side: Side::from_code(&values.choice("stroke_side")),
        stroke_join: Join::from_code(&values.choice("stroke_join")),
    };
    Some(TextValues { text, runs, paragraph })
}

fn letter_style(fonts: &Fonts, get: &dyn Fn(&str) -> Option<Value>) -> Option<LetterStyle> {
    let number = |key: &str| get(key).and_then(|v| v.number()).unwrap_or(0.0);
    let is_on = |key: &str| matches!(get(key), Some(Value::Bool(true)));
    let color = |key: &str| if let Some(Value::Color(c)) = get(key) { c } else { [0.0; 4] };
    let choice = |key: &str| if let Some(Value::Choice(c)) = get(key) { c } else { "".into() };
    let font = if let Some(Value::Font(font)) = get("font") { font } else { Arc::new(Font::built_in()) };
    let face = fonts.face(&font)?;
    let setting = face.setting(|axis| get(&format!("{AXIS}{}", axis.tag)).and_then(|v| v.number()));
    Some(LetterStyle {
        instance: face.at(&setting),
        setting,
        face,
        size: number("font_size"),
        color: color("text_color"),
        stroke_width: number("stroke_width"),
        stroke_color: color("text_stroke"),
        tracking: number("tracking"),
        baseline: number("baseline"),
        letter_case: match &*choice("letter_case") {
            "upper" => LetterCase::Upper,
            "lower" => LetterCase::Lower,
            "small" => LetterCase::Small,
            _ => LetterCase::AsTyped,
        },
        script: match &*choice("script") {
            "super" => Script::Super,
            "sub" => Script::Sub,
            _ => Script::Normal,
        },
        kerning: is_on("kerning"),
        ligatures: is_on("ligatures"),
        features: if let Some(Value::Tags(tags)) = get("features") { tags } else { Tags::default() },
    })
}
