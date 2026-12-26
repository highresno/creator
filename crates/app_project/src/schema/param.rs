use super::Shown;
use super::text::AXIS;
use crate::content::{Curves, Drawing, Font, FontAxis, Gradient, Hints, Path, StyledText, Survey, Trace};
use crate::{Name, ParamKey, ThingKind, Value, ValueKind};
use app_geom::space::{USUAL_FOCAL, View};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[default]
    None,
    Pixels,
    Percent,
    Degrees,
    Decibel,
    Frames,
    PerSecond,
    Millimeters,
    Nanometers,
    /// Millions of bits each second.
    Megabits,
    /// Not a number: the text is a path to a folder.
    Folder,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DefaultValue {
    Bool(bool),
    Number(f64),
    Pair(f64, f64),
    Color([f64; 4]),
    Choice(&'static str),
    Text(&'static str),
    /// Points at nothing yet, and may only point at this kind of thing.
    Ref(ThingKind),
    NoPath,
    BlackToWhite,
    StraightCurves,
    /// One line, for a number.
    StraightCurve,
    NoStyledText,
    /// The font that is part of the app.
    BuiltInFont,
    NoTags,
    NoDrawing,
    NoHints,
    NoTrace,
    /// A place on a colour wheel: the middle, no colour. 100 from it is as much as there is.
    NoTint,
    NoSurvey,
    /// The middle of the comp.
    CompCenter,
    /// The size of the comp.
    CompSize,
    /// So many times as far away as things are seen in their own size.
    ViewDistance(f64),
    /// The middle of the layer's own picture.
    LayerCenter,
    /// These shares of the width and the height of the layer.
    OfLayer(f64, f64),
    /// Decided while the app runs: an input of a graph, an axis of a font.
    Own(Value),
}

/// The sizes a default may depend on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    pub comp: [f64; 2],
    pub layer: [f64; 2],
    /// Of the lens, when it is a camera.
    pub focal: f64,
}

impl Sizes {
    /// For what lies in a comp and has no size of its own.
    pub fn of_comp(comp: [f64; 2]) -> Self {
        Self { comp, layer: comp, focal: USUAL_FOCAL }
    }

    /// For what belongs to no comp: a graph.
    pub fn none() -> Self {
        Self::of_comp([0.0; 2])
    }
}

/// What the other number of a pair does when they are linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tie {
    /// Moves just as far: a place.
    SameStep,
    /// Grows just as much: a size.
    SameFactor,
}

/// The control a value gets. Never chosen per value: it follows from the kind and the range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Switch,
    Slider,
    NumberField,
    NumberPair,
    /// A colour and how much of it, as a place on a round field.
    Wheel,
    Color,
    Dropdown,
    Text,
    /// Chosen in the window for files.
    Folder,
    /// Pick a layer, a mask, a file ...
    Picker(ThingKind),
    Path,
    Gradient,
    Curves,
    /// One line, for a number.
    Curve,
    StyledText,
    Font,
    Tags,
    Drawing,
    Hints,
    Trace,
    Survey,
}

/// The list of a dropdown, by code name.
#[derive(Debug, Clone, PartialEq)]
pub enum Choices {
    /// Named in `app_labels` under `enum.<parameter>.<choice>`.
    Fixed(&'static [&'static str]),
    /// Written by him, each with its name.
    Own(Arc<[(ParamKey, Name)]>),
}

impl Choices {
    pub fn has(&self, code: &str) -> bool {
        match self {
            Self::Fixed(list) => list.contains(&code),
            Self::Own(list) => list.iter().any(|(c, _)| c.as_str() == code),
        }
    }

    /// The code names, in the order they are shown.
    pub fn codes(&self) -> Vec<&str> {
        match self {
            Self::Fixed(list) => list.to_vec(),
            Self::Own(list) => list.iter().map(|(c, _)| c.as_str()).collect(),
        }
    }
}

/// What one parameter is. Most are in the tables here; graph inputs and font axes make theirs while the app runs, so
/// always ask `Project::spec` and never a table.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    /// Code name: stable for ever, it is in the project files. What Magnus sees is in `app_labels`.
    pub key: Cow<'static, str>,
    /// Only for those made while the app runs. `None` = `param.<key>` in `app_labels`.
    pub name: Option<Name>,
    pub default: DefaultValue,
    pub unit: Unit,
    /// The true range: where the value stops having an effect. `None` = no end.
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The range is a whole circle: a number may go on past its ends and means the same as one turn before.
    pub around: bool,
    /// How much one pixel of dragging changes it.
    pub drag: f64,
    /// Ctrl while dragging goes in these steps.
    pub snap: f64,
    pub decimals: u8,
    /// It counts something: there is nothing between two whole numbers.
    pub counted: bool,
    pub choices: Choices,
    pub keyable: bool,
    /// Every pair has a link button between its two numbers. What it does, and the switch that says if it is on.
    pub linked_by: Option<(&'static str, Tie)>,
    /// Belongs to another value (such as the link switch), so it gets no row of its own.
    pub hidden: bool,
    /// The first of some that belong together: a little room over its row.
    pub apart: bool,
    /// When it means something. A value that is not shown is kept, so nothing is lost by switching back.
    pub shown: Shown,
    /// When it does something. If not its row is there, but grey.
    pub counts: Shown,
    /// May differ between letters of the same text (`StyledText::runs`).
    pub per_letter: bool,
    /// In a graph a picture on this value counts pixel by pixel. If not, the average of the picture counts for all of it:
    /// a rotation turns the picture as a whole.
    pub per_pixel: bool,
    /// Decides how something is made, not what is seen: no keyframes, and no wire goes into it.
    pub setting: bool,
    /// An effect with many values has them in sections: one of [`super::SECTIONS`].
    pub section: Option<&'static str>,
}

impl ParamSpec {
    pub const fn new(key: &'static str, default: DefaultValue) -> Self {
        Self::with(key, default, Choices::Fixed(&[]))
    }

    const fn with(key: &'static str, default: DefaultValue, choices: Choices) -> Self {
        Self {
            key: Cow::Borrowed(key),
            name: None,
            default,
            unit: Unit::None,
            min: None,
            max: None,
            around: false,
            drag: 1.0,
            snap: 10.0,
            decimals: 1,
            counted: false,
            choices,
            keyable: true,
            linked_by: None,
            hidden: false,
            apart: false,
            shown: Shown::Always,
            counts: Shown::Always,
            per_letter: false,
            per_pixel: false,
            setting: false,
            section: None,
        }
    }

    pub const fn number(key: &'static str, default: f64) -> Self {
        Self::new(key, DefaultValue::Number(default)).per_pixel()
    }

    pub const fn color(key: &'static str, default: [f64; 4]) -> Self {
        Self::new(key, DefaultValue::Color(default))
    }

    pub const fn switch(key: &'static str, default: bool) -> Self {
        Self::new(key, DefaultValue::Bool(default)).not_keyable()
    }

    pub const fn choice(key: &'static str, choices: &'static [&'static str], default: &'static str) -> Self {
        Self::with(key, DefaultValue::Choice(default), Choices::Fixed(choices)).not_keyable()
    }

    /// Points at something: the mask of an effect, a layer as input.
    pub const fn picker(key: &'static str, to: ThingKind) -> Self {
        Self::new(key, DefaultValue::Ref(to)).not_keyable()
    }

    pub const fn not_keyable(mut self) -> Self {
        self.keyable = false;
        self
    }

    /// Text can not go from one keyframe to the next, but code can work it out. What code can not make has keyframes only.
    pub fn can_have_code(&self) -> bool {
        match self.kind() {
            ValueKind::StyledText => true,
            ValueKind::Path
            | ValueKind::Drawing
            | ValueKind::Hints
            | ValueKind::Trace
            | ValueKind::Survey
            | ValueKind::Gradient
            | ValueKind::Curves
            | ValueKind::Font => false,
            _ => self.keyable,
        }
    }

    pub const fn unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    pub const fn range(mut self, min: f64, max: f64) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self
    }

    /// The whole circle.
    pub const fn around(mut self, min: f64, max: f64) -> Self {
        self.around = true;
        self.range(min, max)
    }

    pub const fn at_least(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    pub const fn feel(mut self, drag: f64, snap: f64, decimals: u8) -> Self {
        self.drag = drag;
        self.snap = snap;
        self.decimals = decimals;
        self
    }

    pub const fn counted(mut self) -> Self {
        self.counted = true;
        self
    }

    /// A pair that is a place. `key` = its switch, made with `link`.
    pub const fn moves_by(mut self, key: &'static str) -> Self {
        self.linked_by = Some((key, Tie::SameStep));
        self
    }

    /// A pair that is a size.
    pub const fn grows_by(mut self, key: &'static str) -> Self {
        self.linked_by = Some((key, Tie::SameFactor));
        self
    }

    /// The switch behind the link button of a pair.
    pub const fn link(key: &'static str, is_on: bool) -> Self {
        Self::switch(key, is_on).hidden()
    }

    pub const fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    pub const fn apart(mut self) -> Self {
        self.apart = true;
        self
    }

    /// Only has a row when this is so.
    pub const fn when(mut self, shown: Shown) -> Self {
        self.shown = shown;
        self
    }

    /// Its row is grey when this is not so.
    pub const fn counts_when(mut self, counts: Shown) -> Self {
        self.counts = counts;
        self
    }

    pub const fn per_letter(mut self) -> Self {
        self.per_letter = true;
        self
    }

    pub const fn per_pixel(mut self) -> Self {
        self.per_pixel = true;
        self
    }

    pub const fn setting(mut self) -> Self {
        self.setting = true;
        self.not_keyable()
    }

    pub const fn in_section(mut self, key: &'static str) -> Self {
        self.section = Some(key);
        self
    }

    /// One number for the whole picture, also when a picture is wired to it.
    pub const fn whole(mut self) -> Self {
        self.per_pixel = false;
        self
    }

    pub fn default_value(&self, sizes: Sizes) -> Value {
        let half = |[w, h]: [f64; 2]| Value::Pair([w / 2.0, h / 2.0]);
        match &self.default {
            DefaultValue::Bool(b) => Value::Bool(*b),
            DefaultValue::Number(n) => Value::Number(*n),
            DefaultValue::Pair(x, y) => Value::Pair([*x, *y]),
            DefaultValue::Color(c) => Value::Color(*c),
            DefaultValue::Choice(c) => Value::choice(c),
            DefaultValue::Text(t) => Value::Text((*t).into()),
            DefaultValue::Ref(_) => Value::Ref(None),
            DefaultValue::NoPath => Value::Path(Path::default().into()),
            DefaultValue::BlackToWhite => Value::Gradient(Gradient::black_to_white().into()),
            DefaultValue::StraightCurves | DefaultValue::StraightCurve => Value::Curves(Curves::straight().into()),
            DefaultValue::NoStyledText => Value::StyledText(StyledText::default().into()),
            DefaultValue::BuiltInFont => Value::Font(Font::built_in().into()),
            DefaultValue::NoTags => Value::Tags(Vec::new().into()),
            DefaultValue::NoDrawing => Value::Drawing(Drawing::default().into()),
            DefaultValue::NoHints => Value::Hints(Hints::default().into()),
            DefaultValue::NoTrace => Value::Trace(Trace::default().into()),
            DefaultValue::NoTint => Value::Pair([0.0; 2]),
            DefaultValue::NoSurvey => Value::Survey(Survey::default().into()),
            DefaultValue::CompCenter => half(sizes.comp),
            DefaultValue::CompSize => Value::Pair(sizes.comp),
            DefaultValue::ViewDistance(times) => {
                let [width, _] = sizes.comp;
                Value::Number(View::distance_for(sizes.focal, width) * times)
            }
            DefaultValue::LayerCenter => half(sizes.layer),
            DefaultValue::OfLayer(x, y) => {
                let [w, h] = sizes.layer;
                Value::Pair([(w * x).round(), (h * y).round()])
            }
            DefaultValue::Own(value) => value.clone(),
        }
    }

    pub fn kind(&self) -> ValueKind {
        match &self.default {
            DefaultValue::Ref(to) => ValueKind::Ref(Some(*to)),
            other => match other {
                DefaultValue::Own(value) => value.kind(),
                _ => self.default_value(Sizes::none()).kind(),
            },
        }
    }

    pub fn control(&self) -> Control {
        match self.kind() {
            ValueKind::Bool => Control::Switch,
            ValueKind::Color => Control::Color,
            ValueKind::Choice => Control::Dropdown,
            ValueKind::Text if self.unit == Unit::Folder => Control::Folder,
            ValueKind::Text => Control::Text,
            ValueKind::Pair if self.default == DefaultValue::NoTint => Control::Wheel,
            ValueKind::Pair => Control::NumberPair,
            ValueKind::Ref(to) => Control::Picker(to.unwrap_or(ThingKind::Layer)),
            ValueKind::Path => Control::Path,
            ValueKind::Gradient => Control::Gradient,
            ValueKind::Curves if self.default == DefaultValue::StraightCurve => Control::Curve,
            ValueKind::Curves => Control::Curves,
            ValueKind::StyledText => Control::StyledText,
            ValueKind::Font => Control::Font,
            ValueKind::Tags => Control::Tags,
            ValueKind::Drawing => Control::Drawing,
            ValueKind::Hints => Control::Hints,
            ValueKind::Trace => Control::Trace,
            ValueKind::Survey => Control::Survey,
            // What a font can be is known, also when it is wide.
            ValueKind::Number if self.key.starts_with(AXIS) => Control::Slider,
            ValueKind::Number => match (self.min, self.max) {
                (Some(min), Some(max)) if self.around || max - min <= 256.0 => Control::Slider,
                _ => Control::NumberField,
            },
        }
    }

    /// The nearest value this parameter can really have. `None` when it is of the wrong kind, not a real number,
    /// or a choice that does not exist.
    pub fn accept(&self, value: &Value) -> Option<Value> {
        let kind_fits = match (self.kind(), value.kind()) {
            (ValueKind::Ref(_), ValueKind::Ref(None)) => true,
            // They are kept as masks and as layers. Which kind of one it is only the project knows.
            (ValueKind::Ref(Some(ThingKind::Painting)), ValueKind::Ref(Some(ThingKind::Mask))) => true,
            (ValueKind::Ref(Some(ThingKind::Trace)), ValueKind::Ref(Some(ThingKind::Layer))) => true,
            (wanted, is) => wanted == is,
        };
        if !kind_fits || !value.is_finite() {
            return None;
        }
        if let Value::Choice(c) = value {
            return self.choices.has(c).then(|| value.clone());
        }
        Some(value.map(|_, n| self.held(if self.counted { n.round() } else { n })))
    }

    /// Where a number has to stop. `None` = it goes on.
    pub fn ends(&self) -> [Option<f64>; 2] {
        if self.around { [None; 2] } else { [self.min, self.max] }
    }

    /// The nearest number it can be.
    pub fn held(&self, number: f64) -> f64 {
        let [low, high] = self.ends();
        number.max(low.unwrap_or(f64::MIN)).min(high.unwrap_or(f64::MAX))
    }

    /// How far a number is from the lower end to the upper, 0..1. `None` = it has no two ends.
    pub fn share(&self, number: f64) -> Option<f64> {
        let (min, max) = self.min.zip(self.max)?;
        let share = (number - min) / (max - min);
        Some(if self.around && !(0.0..=1.0).contains(&share) { share.rem_euclid(1.0) } else { share })
    }
}

/// The value of a font's axis: its range is the font's own.
pub fn axis_spec(axis: &FontAxis) -> ParamSpec {
    let (length, known) = (axis.max - axis.min, KNOWN_AXES.contains(&axis.tag.as_str()));
    let name = if known { Name::Word(format!("axis.{}", axis.tag).into()) } else { Name::own(&axis.name) };
    ParamSpec {
        key: format!("{AXIS}{}", axis.tag).into(),
        name: Some(name),
        ..ParamSpec::new("", DefaultValue::Own(Value::Number(axis.default)))
            .range(axis.min, axis.max)
            .feel((length / 400.0).max(0.01), if length >= 100.0 { 50.0 } else { 1.0 }, u8::from(length < 20.0))
            .per_letter()
    }
}

/// These have a word in `app_labels`; others are called what the font calls them.
pub const KNOWN_AXES: &[&str] = &["wght", "wdth", "opsz", "slnt", "ital", "GRAD", "ROND"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_decides_the_control() {
        assert_eq!(ParamSpec::number("a", 0.0).range(0.0, 100.0).control(), Control::Slider);
        assert_eq!(ParamSpec::number("a", 0.0).range(-1e4, 1e4).control(), Control::NumberField);
        assert_eq!(ParamSpec::number("a", 0.0).at_least(0.0).control(), Control::NumberField);
    }

    #[test]
    fn values_are_kept_inside_the_range_and_of_the_right_kind() {
        let opacity = ParamSpec::number("opacity", 100.0).range(0.0, 100.0);
        assert_eq!(opacity.accept(&Value::Number(140.0)), Some(Value::Number(100.0)));
        assert_eq!(opacity.accept(&Value::Number(f64::NAN)), None);
        assert_eq!(opacity.accept(&Value::Bool(true)), None);
        let blend = ParamSpec::choice("blend", &["normal", "add"], "normal");
        assert_eq!(blend.accept(&Value::choice("nope")), None);
    }

    #[test]
    fn a_picker_takes_only_its_own_kind_of_thing() {
        use crate::{AnyId, LayerId, MaskId, Thing};
        let mask = ParamSpec::picker("mask", ThingKind::Mask);
        assert!(mask.accept(&Value::Ref(None)).is_some());
        assert!(mask.accept(&Value::Ref(Some(Thing::Mask(MaskId::from_number(1))))).is_some());
        assert!(mask.accept(&Value::Ref(Some(Thing::Layer(LayerId::from_number(1))))).is_none());
    }
}
