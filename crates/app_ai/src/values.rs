//! Values as an AI writes and reads them: plain JSON.

use crate::refs::{Names, written};
use crate::{Refusal, refs};
use app_color::{Picked, Written, hex};
use app_project::content::{Drawing, Font, Hints, StyledText};
use app_project::schema::{Choices, ParamSpec};
use app_project::{Project, Value, ValueKind};
use app_text::Fonts;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};
use std::sync::Arc;

/// So exact numbers are given back. More only fills the answer.
const DECIMALS: f64 = 1e4;

pub fn rounded(number: f64) -> Json {
    let near = (number * DECIMALS).round() / DECIMALS;
    if near.fract() == 0.0 && near.abs() < 1e15 { json!(near as i64) } else { json!(near) }
}

pub fn to_json(value: &Value) -> Json {
    match value {
        Value::Bool(on) => json!(on),
        Value::Number(n) => rounded(*n),
        Value::Pair(pair) => pair.map(rounded).into_iter().collect(),
        Value::Color(color) => color_to_json(*color),
        Value::Choice(words) | Value::Text(words) => json!(&**words),
        Value::Ref(to) => to.map_or(Json::Null, |t| json!(written(t))),
        Value::Path(path) => json!(&**path),
        Value::Gradient(gradient) => json!(&**gradient),
        Value::Curves(curves) => json!(&**curves),
        Value::StyledText(text) if text.runs.is_empty() => json!(text.text),
        Value::StyledText(text) => json!(&**text),
        Value::Font(font) => json!({ "family": font.family, "style": font.style }),
        Value::Tags(tags) => json!(&**tags),
        Value::Drawing(drawing) => json!(format!("a drawing with {} strokes", drawing.strokes.len())),
        Value::Hints(hints) => json!(format!("painted on with {} strokes", hints.strokes.len())),
        Value::Survey(survey) => json!(format!("a camera found in {} frames", survey.stands.len())),
        Value::Trace(trace) => json!(format!("a track with {} frames found", trace.found.len())),
    }
}

/// As `#RRGGBB`, unless that would lose light above white.
fn color_to_json(color: [f64; 4]) -> Json {
    if color.iter().all(|c| (0.0..=1.0).contains(c)) {
        json!(hex(Picked::of(color, None)))
    } else {
        color.map(rounded).into_iter().collect()
    }
}

/// What a value is read with.
pub struct Reader<'a> {
    pub project: &'a Project,
    pub names: &'a Names,
    pub fonts: &'a Fonts,
}

impl Reader<'_> {
    /// `now` = what the value is, for a change that keeps some of it.
    pub fn value(&self, given: &Json, spec: &ParamSpec, now: Option<&Value>) -> Result<Value, Refusal> {
        let wrong = |wanted: &str| format!("{} must be {wanted}, not {given}", spec.key);
        let value = match spec.kind() {
            ValueKind::Bool => Value::Bool(given.as_bool().ok_or_else(|| wrong("true or false"))?),
            ValueKind::Number => Value::Number(given.as_f64().ok_or_else(|| wrong("a number"))?),
            ValueKind::Pair => {
                let both = given.as_f64().map(|n| [n; 2]);
                let pair = both.or_else(|| read_as::<[f64; 2]>(given).ok());
                Value::Pair(pair.ok_or_else(|| wrong("two numbers such as [960, 540]"))?)
            }
            ValueKind::Color => Value::Color(color(given).ok_or_else(|| wrong("a colour such as \"#6A4FD8\""))?),
            ValueKind::Choice => choice(given, spec)?,
            ValueKind::Text => Value::Text(given.as_str().ok_or_else(|| wrong("text"))?.into()),
            ValueKind::Ref(_) => match given {
                Json::Null => Value::Ref(None),
                Json::String(typed) => Value::Ref(Some(self.names.thing(self.project, typed)?)),
                _ => return Err(wrong("a reference such as \"layer:12\", or null")),
            },
            ValueKind::StyledText => self.text(given, now).ok_or_else(|| wrong("text"))?,
            ValueKind::Font => self.font(given)?,
            ValueKind::Tags => Value::Tags(content(given, spec)?),
            ValueKind::Path => Value::Path(content(given, spec)?),
            ValueKind::Gradient => Value::Gradient(content(given, spec)?),
            ValueKind::Curves => Value::Curves(content(given, spec)?),
            ValueKind::Drawing => Value::Drawing(Arc::new(read_as::<Drawing>(given).map_err(|e| wrong(&e))?)),
            ValueKind::Hints => Value::Hints(Arc::new(read_as::<Hints>(given).map_err(|e| wrong(&e))?)),
            ValueKind::Survey => return Err(format!("{} is found by tracking, and can not be written", spec.key)),
            ValueKind::Trace => return Err(format!("{} is found by tracking, and can not be written", spec.key)),
        };
        let fits =
            |v: &Value| matches!((spec.kind(), v), (ValueKind::Ref(Some(k)), Value::Ref(Some(t))) if t.kind() != k);
        if fits(&value) {
            return Err(format!("{} can not point at {given}", spec.key));
        }
        Ok(value)
    }

    fn text(&self, given: &Json, now: Option<&Value>) -> Option<Value> {
        let text = match given {
            Json::String(words) => match now {
                Some(Value::StyledText(now)) => now.with_text(words),
                _ => StyledText::plain(words),
            },
            _ => read_as(given).ok()?,
        };
        Some(Value::StyledText(text.into()))
    }

    /// `"Inter"`, `"Inter Bold"` or `{ "family": "Inter", "style": "Bold" }`.
    fn font(&self, given: &Json) -> Result<Value, Refusal> {
        let field = |key: &str| given.get(key).and_then(Json::as_str);
        let (typed, style) = (given.as_str().or_else(|| field("family")).unwrap_or_default().trim(), field("style"));
        let families = self.fonts.families();
        let begins = |f: &&String| typed.to_lowercase().starts_with(&f.to_lowercase());
        let family = families.iter().filter(begins).max_by_key(|f| f.len());
        let missing = || format!("there is no font called \"{typed}\". Look for fonts with find");
        let family = family.ok_or_else(missing)?;
        let rest = typed.get(family.len()..).unwrap_or_default();
        if !rest.is_empty() && !rest.starts_with(' ') {
            return Err(missing());
        }
        let style = style.unwrap_or(rest).trim();
        let found = if style.is_empty() {
            self.fonts.plain_style(family)
        } else {
            self.fonts.styles(family).into_iter().find(|s| s.name.eq_ignore_ascii_case(style))
        };
        let names = || self.fonts.styles(family).into_iter().map(|s| s.name).collect::<Vec<_>>().join(", ");
        let found = found.ok_or_else(|| format!("{family} has no style \"{style}\". It has: {}", names()))?;
        Ok(Value::Font(Arc::new(Font { axes: found.font.axes.clone(), ..found.font })))
    }
}

fn read_as<T: DeserializeOwned>(given: &Json) -> Result<T, String> {
    T::deserialize(given).map_err(|e| e.to_string())
}

fn content<T: DeserializeOwned>(given: &Json, spec: &ParamSpec) -> Result<T, Refusal> {
    read_as(given).map_err(|why| {
        let like = to_json(&spec.default_value(app_project::schema::Sizes::none()));
        format!("{} could not be read: {why}. It looks like this: {like}", spec.key)
    })
}

fn color(given: &Json) -> Option<[f64; 4]> {
    if let Json::String(typed) = given {
        let read = typed.starts_with('#').then(|| Written::Hex.read(typed, Picked::of([0.0, 0.0, 0.0, 1.0], None)))?;
        return read.map(|p| p.color());
    }
    let opaque = || read_as::<[f64; 3]>(given).ok().map(|[r, g, b]| [r, g, b, 1.0]);
    read_as::<[f64; 4]>(given).ok().or_else(opaque)
}

fn choice(given: &Json, spec: &ParamSpec) -> Result<Value, Refusal> {
    let codes = spec.choices.codes();
    let typed = given.as_str().unwrap_or_default();
    let is_it = |code: &&&str| code.eq_ignore_ascii_case(typed) || choice_name(spec, code).eq_ignore_ascii_case(typed);
    let found = codes.iter().find(is_it).map(|code| Value::choice(code));
    found.ok_or_else(|| format!("{} must be one of {}, not {given}", spec.key, codes.join(", ")))
}

/// What a choice is called on screen.
pub fn choice_name(spec: &ParamSpec, code: &str) -> String {
    match &spec.choices {
        Choices::Fixed(_) => app_labels::text(&format!("enum.{}.{code}", spec.key)).to_owned(),
        Choices::Own(list) => {
            let own = list.iter().find(|(c, _)| c.as_str() == code);
            own.map(|(_, name)| app_labels::name(name, None)).unwrap_or_default()
        }
    }
}

/// A value was changed to the nearest it can be: the AI is told, so it does not think it got what it asked for.
pub fn nearest(at: &app_project::Address, asked: &Value, spec: &ParamSpec) -> Option<String> {
    let real = spec.accept(asked)?;
    (real != *asked)
        .then(|| format!("{} can not be {}: it is {}", refs::written_address(at), to_json(asked), to_json(&real)))
}
