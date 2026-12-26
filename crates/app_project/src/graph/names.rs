//! What a film is called, and which folders it goes into: the rules on Name nodes and on the Output folder, read from
//! the top. One place works them out, so what he sees on a node is what the file is called.

use super::sources::of_line;
use super::{Entry, FilmFacts, Flat, Flow, Spot, kind};
use crate::schema::{Choices, DefaultValue, ParamSpec};
use crate::{Item, Name, ParamKey, Value};

/// What a rule can be. The first is what a new Name begins with.
pub const RULES: &[&str] =
    &["original", "previous", "text", "version", "tag", "date", "replace", "remove", "delimiter", "case"];
pub const ORIGINAL: &str = "original";
pub const PREVIOUS: &str = "previous";
pub const TAGS: &[&str] = &["size", "resolution", "shape", "rate", "format", "workflow"];
pub const DATES: &[&str] = &["year_month_day", "short", "day_month_year", "year_month", "year", "month_day", "time"];
pub const REMOVES: &[&str] = &["first", "last", "these"];
pub const CASES: &[&str] = &["lower", "upper", "title"];

/// The values a rule has beside its kind: `rule.12.words`. The same list for all kinds, so a project file is easy to
/// follow.
const PARTS: &[(&str, &[Part])] = &[
    ("text", &[Part::Words("words", "")]),
    ("version", &[Part::Words("before", "v"), Part::Count("digits", 3.0, 1.0, 6.0)]),
    ("tag", &[Part::Choice("tag", TAGS)]),
    ("date", &[Part::Choice("date", DATES)]),
    ("replace", &[Part::Words("find", ""), Part::Words("with", "")]),
    ("remove", &[Part::Choice("remove", REMOVES), Part::Count("count", 1.0, 0.0, 100.0), Part::Words("these", "")]),
    ("delimiter", &[Part::Words("between", "_")]),
    ("case", &[Part::Choice("case", CASES)]),
];

#[derive(Clone, Copy)]
enum Part {
    Words(&'static str, &'static str),
    Count(&'static str, f64, f64, f64),
    Choice(&'static str, &'static [&'static str]),
}

/// Every word a rule can put in a project file, for the list of names that never change.
pub fn saved_words() -> impl Iterator<Item = String> {
    let kinds = RULES.iter().map(|r| format!("rule={r}"));
    let parts = PARTS.iter().flat_map(|(rule, parts)| parts.iter().map(move |p| (rule, p)));
    let parts = parts.flat_map(|(rule, part)| match part {
        Part::Words(key, _) | Part::Count(key, ..) => vec![format!("rule.{rule}.{key}")],
        Part::Choice(key, choices) => choices.iter().map(|c| format!("rule.{rule}.{key}={c}")).collect(),
    });
    kinds.chain(parts)
}

/// Where the word for each of them is, for who looks after the words.
pub fn labels() -> impl Iterator<Item = String> {
    let parts = PARTS.iter().flat_map(|(_, parts)| *parts).flat_map(|part| match part {
        Part::Words(key, _) | Part::Count(key, ..) => vec![format!("rule.{key}")],
        Part::Choice(key, list) => {
            list.iter().map(|c| format!("enum.rule_{key}.{c}")).chain([format!("rule.{key}")]).collect()
        }
    });
    RULES.iter().map(|r| format!("enum.rule.{r}")).chain(parts)
}

fn choices(of: &str, list: &[&str]) -> Choices {
    Choices::Own(list.iter().map(|c| (ParamKey::new(c), Name::Word(format!("enum.{of}.{c}").into()))).collect())
}

fn choice_spec(key: String, name: Name, of: &str, list: &[&'static str]) -> ParamSpec {
    let first = list.first().copied().unwrap_or_default();
    ParamSpec {
        key: key.into(),
        name: Some(name),
        choices: choices(of, list),
        ..ParamSpec::new("", DefaultValue::Own(Value::choice(first))).setting()
    }
}

fn kind_of<'a>(item: &'a Item, line: &ParamKey) -> &'a str {
    match item.params.get(line.as_str()).map(|p| &p.base) {
        Some(Value::Choice(code)) => code,
        _ => "text",
    }
}

fn parts_of(rule: &str) -> &'static [Part] {
    PARTS.iter().find(|(r, _)| *r == rule).map_or(&[], |(_, parts)| parts)
}

/// What a rule can be on this kind of node: a folder is not named after folders before it.
pub fn rules_for(node: &str) -> impl Iterator<Item = &'static str> {
    let in_folder = node == kind::FILE;
    RULES.iter().copied().filter(move |r| !in_folder || *r != PREVIOUS)
}

/// The values of one rule: its kind, and what that kind asks for.
pub(super) fn rule_specs(item: &Item, line: &Entry) -> Vec<ParamSpec> {
    let kinds: Vec<_> = rules_for(item.kind.as_str()).collect();
    // A new one is a text: that is what he adds most.
    let own = choice_spec(line.key.as_str().to_owned(), line.name.clone(), "rule", &kinds);
    let mut all = vec![ParamSpec { default: DefaultValue::Own(Value::choice("text")), ..own }];
    let rule = kind_of(item, &line.key);
    let removes_these = matches!(
        item.params.get(&of_line(&line.key, "remove")).map(|p| &p.base), Some(Value::Choice(c)) if &**c == "these"
    );
    for part in parts_of(rule) {
        let name = |key: &str| Name::Word(format!("rule.{key}").into());
        all.push(match part {
            Part::Words(key, start) => ParamSpec {
                key: of_line(&line.key, key).into(),
                name: Some(name(key)),
                hidden: *key == "these" && !removes_these,
                ..ParamSpec::new("", DefaultValue::Own(Value::Text((*start).into()))).setting()
            },
            Part::Count(key, start, min, max) => ParamSpec {
                key: of_line(&line.key, key).into(),
                name: Some(name(key)),
                hidden: *key == "count" && removes_these,
                ..ParamSpec::number("", *start).range(*min, *max).feel(0.05, 1.0, 0).counted().whole().setting()
            },
            Part::Choice(key, list) => choice_spec(of_line(&line.key, key), name(key), &format!("rule_{key}"), list),
        });
    }
    all
}

impl Entry {
    pub(crate) fn rule(key: ParamKey) -> Self {
        Self { key, name: Name::Word("port.rule".into()), flow: Flow::Other }
    }
}

/// The time on his clock, for a date in a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Clock {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Clock {
    fn written(self, how: &str) -> String {
        let Self { year, month, day, hour, minute } = self;
        match how {
            "short" => format!("{:02}{month:02}{day:02}", year.rem_euclid(100)),
            "day_month_year" => format!("{day:02}.{month:02}.{year:04}"),
            "year_month" => format!("{year:04}-{month:02}"),
            "year" => format!("{year:04}"),
            "month_day" => format!("{month:02}-{day:02}"),
            "time" => format!("{hour:02}{minute:02}"),
            _ => format!("{year:04}-{month:02}-{day:02}"),
        }
    }
}

/// What the rules can not find in the graph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NameFacts<'a> {
    pub film: &'a FilmFacts,
    /// What the comp or the file is called.
    pub original: &'a str,
    /// What the group is called that the film comes out of.
    pub workflow: &'a str,
    pub clock: Clock,
    pub version: u32,
}

/// What a tag says about a film.
fn tag(facts: &NameFacts<'_>, of: &str) -> String {
    let [w, h] = facts.film.size;
    match of {
        "size" => format!("{w}x{h}"),
        "resolution" => match w.min(h) {
            4320 => "8K".to_owned(),
            2160 => "4K".to_owned(),
            low => format!("{low}p"),
        },
        "shape" => shape(w, h),
        "rate" => format!("{}fps", facts.film.fps.written()),
        "format" => format_word(&facts.film.kind).to_owned(),
        "workflow" => facts.workflow.to_owned(),
        _ => String::new(),
    }
}

/// `9x16`. A size that is a few pixels off is still called what it is meant to be.
fn shape(w: u32, h: u32) -> String {
    const KNOWN: [[u32; 2]; 12] =
        [[16, 9], [9, 16], [1, 1], [4, 5], [5, 4], [4, 3], [3, 4], [3, 2], [2, 3], [21, 9], [2, 1], [1, 2]];
    let is = f64::from(w) / f64::from(h.max(1));
    let near = KNOWN.iter().find(|[a, b]| (is * f64::from(*b) / f64::from(*a) - 1.0).abs() < 0.01);
    let [a, b] = near.copied().unwrap_or_else(|| {
        let (mut a, mut b) = (w, h);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        [w / a.max(1), h / a.max(1)]
    });
    format!("{a}x{b}")
}

fn format_word(kind: &str) -> &str {
    match kind {
        "prores_422_proxy" => "ProRes422Proxy",
        "prores_422_lt" => "ProRes422LT",
        "prores_422" => "ProRes422",
        "prores_422_hq" => "ProRes422HQ",
        "prores_4444" => "ProRes4444",
        "prores_4444_xq" => "ProRes4444XQ",
        "h264" => "H264",
        "hevc" => "HEVC",
        "av1" => "AV1",
        other => other,
    }
}

fn title(text: &str) -> String {
    let mut begins = true;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if begins {
            out.extend(c.to_uppercase())
        } else {
            out.extend(c.to_lowercase())
        }
        begins = !c.is_alphanumeric();
    }
    out
}

/// What a rule does to the text there is.
type ToText = Box<dyn Fn(&str) -> String>;

impl Flat<'_> {
    fn words(&self, spot: &Spot, line: &ParamKey, of: &str) -> String {
        match self.setting(spot, &of_line(line, of)) {
            Some(Value::Text(words)) => words.to_string(),
            Some(Value::Choice(code)) => code.to_string(),
            _ => String::new(),
        }
    }

    fn count(&self, spot: &Spot, line: &ParamKey, of: &str) -> usize {
        let number = self.setting(spot, &of_line(line, of)).and_then(|v| v.number());
        number.unwrap_or_default().round().clamp(0.0, 100.0) as usize
    }

    /// The parts the rules of one node make. `is_one` = they are one text: what changes a text changes all of it.
    fn parts(&self, spot: &Spot, facts: &NameFacts<'_>, previous: &str, is_one: bool) -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        let lines = self.graph(spot).map_or(&[][..], |g| g.list(spot.node));
        for line in lines.iter().map(|l| &l.key) {
            let words = |of: &str| self.words(spot, line, of);
            let rule = match self.setting(spot, line.as_str()) {
                Some(Value::Choice(code)) => code,
                _ => continue,
            };
            let change: Option<ToText> = match &*rule {
                "replace" => {
                    let (find, with) = (words("find"), words("with"));
                    Some(Box::new(move |t| if find.is_empty() { t.to_owned() } else { t.replace(&find, &with) }))
                }
                "remove" => {
                    let (how, count, these) = (words("remove"), self.count(spot, line, "count"), words("these"));
                    Some(Box::new(move |t| match how.as_str() {
                        "first" => t.chars().skip(count).collect(),
                        "last" => t.chars().take(t.chars().count().saturating_sub(count)).collect(),
                        _ => t.chars().filter(|c| !these.contains(*c)).collect(),
                    }))
                }
                "case" => {
                    let how = words("case");
                    Some(Box::new(move |t| match how.as_str() {
                        "upper" => t.to_uppercase(),
                        "title" => title(t),
                        _ => t.to_lowercase(),
                    }))
                }
                _ => None,
            };
            if let Some(change) = change {
                if is_one {
                    parts = vec![parts.concat()];
                }
                parts.iter_mut().for_each(|p| *p = change(p));
                continue;
            }
            let new = match &*rule {
                ORIGINAL => facts.original.to_owned(),
                PREVIOUS => previous.to_owned(),
                "text" => words("words"),
                "version" => {
                    let digits = self.count(spot, line, "digits").max(1);
                    format!("{}{:0digits$}", words("before"), facts.version)
                }
                "tag" => tag(facts, &words("tag")),
                "date" => facts.clock.written(&words("date")),
                "delimiter" => {
                    parts.retain(|p| !p.is_empty());
                    let joined = parts.join(&words("between"));
                    parts.clear();
                    joined
                }
                _ => String::new(),
            };
            parts.push(new);
        }
        parts.retain(|p| !p.is_empty());
        parts
    }

    /// What the film is called when it has come through these nodes, the last one first, as `way_to` gives them.
    pub fn name_after(&self, way: &[Spot], facts: &NameFacts<'_>) -> String {
        let is_name = |s: &&Spot| self.item(s).is_some_and(|i| i.kind.as_str() == kind::NAME) && !self.is_off(s);
        way.iter()
            .rev()
            .filter(is_name)
            .fold(facts.original.to_owned(), |previous, node| self.parts(node, facts, &previous, true).concat())
    }

    /// The folders the Output puts it into, inside each other. `name` = what the film is called.
    pub fn folders_of(&self, output: &Spot, facts: &NameFacts<'_>, name: &str) -> Vec<String> {
        self.parts(output, facts, name, false)
    }

    /// Does a rule on the way count versions? Then the app adds no number of its own.
    pub fn counts_versions(&self, output: &Spot, way: &[Spot]) -> bool {
        let counts = |spot: &Spot| {
            let lines = self.graph(spot).map_or(&[][..], |g| g.list(spot.node));
            let is_name = self.item(spot).is_some_and(|i| matches!(i.kind.as_str(), kind::NAME | kind::FILE));
            is_name && lines.iter().any(|l| self.setting(spot, l.key.as_str()) == Some(Value::choice("version")))
        };
        std::iter::once(output).chain(way.iter().filter(|s| !self.is_off(s))).any(counts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_called_what_it_is_meant_to_be() {
        assert_eq!(shape(608, 1080), "9x16");
        assert_eq!(shape(1920, 1080), "16x9");
        assert_eq!(shape(1000, 300), "10x3");
    }

    #[test]
    fn a_date_is_written_as_he_wants_it() {
        let clock = Clock { year: 2026, month: 3, day: 7, hour: 9, minute: 5 };
        let all: Vec<_> = DATES.iter().map(|d| clock.written(d)).collect();
        assert_eq!(all, ["2026-03-07", "260307", "07.03.2026", "2026-03", "2026", "03-07", "0905"]);
        assert_eq!(title("INTRO part_2 été"), "Intro Part_2 Été");
    }
}
