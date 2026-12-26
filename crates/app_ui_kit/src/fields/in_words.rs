use super::choice::choices;
use crate::numbers;
use app_project::schema::ParamSpec;
use app_project::{Project, Value};

/// A value in a few words, for menus and tooltips.
pub fn in_words(project: &Project, spec: Option<&ParamSpec>, value: &Value) -> String {
    let decimals = spec.map_or(1, |s| s.decimals);
    let words = |on: bool| app_labels::text(if on { "value.on" } else { "value.off" }).to_owned();
    match value {
        Value::Bool(on) => words(*on),
        Value::Number(_) | Value::Pair(_) => {
            let numbers: Vec<_> = value.numbers().iter().map(|n| numbers::shown(*n, decimals)).collect();
            numbers.join(", ")
        }
        Value::Color(color) => app_color::hex(app_color::Picked::of(*color, None)),
        Value::Choice(code) => {
            let named = spec.and_then(|s| choices(s).into_iter().find(|(c, _)| **c == **code));
            named.map_or_else(|| code.to_string(), |(_, name)| name)
        }
        Value::Text(text) => text.to_string(),
        Value::StyledText(text) => text.text.clone(),
        Value::Ref(to) => {
            to.map_or_else(|| app_labels::text("value.none").to_owned(), |t| app_labels::thing(project, t))
        }
        Value::Font(font) => format!("{} {}", font.family, font.style),
        Value::Path(_)
        | Value::Gradient(_)
        | Value::Curves(_)
        | Value::Tags(_)
        | Value::Drawing(_)
        | Value::Hints(_)
        | Value::Trace(_)
        | Value::Survey(_) => String::new(),
    }
}
