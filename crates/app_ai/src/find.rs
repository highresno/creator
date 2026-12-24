//! Looking for what the app can do: effects, shapes, nodes, values, commands and fonts, by the words he uses.

use crate::Refusal;
use crate::run::why_not_for_an_ai;
use app_commands::{App, Registry};
use app_labels::find::{fits, score};
use app_project::schema::{self, ItemSpec};
use app_project::{Family, LayerKind};
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

const MOST: usize = 25;

#[derive(Deserialize)]
struct Args {
    #[serde(default)]
    words: String,
    /// One of the lists. None = all.
    #[serde(rename = "in")]
    list: Option<String>,
}

pub const LISTS: [&str; 7] = ["effects", "shapes", "nodes", "text_animation", "layer_kinds", "commands", "fonts"];

pub fn find(app: &App, commands: &Registry, args: &Json) -> Result<Json, Refusal> {
    let asked = Args::deserialize(args).map_err(|why| why.to_string())?;
    if let Some(list) = asked.list.as_deref().filter(|l| !LISTS.contains(l)) {
        return Err(format!("there is no list {list}. There is {}", LISTS.join(", ")));
    }
    let words = asked.words.trim();
    if words.is_empty() && asked.list.is_none() {
        return Err("say what to look for in words, or which list in".to_owned());
    }
    // One list by itself is given whole: it was asked for.
    let most = if asked.list.is_some() { usize::MAX } else { MOST };
    let mut out = Map::new();
    for list in LISTS.into_iter().filter(|l| asked.list.as_deref().is_none_or(|a| a == *l)) {
        let mut found: Vec<(u32, Json)> = match list {
            "effects" => kinds(Family::Effect, schema::items(Family::Effect).iter(), words),
            "shapes" => shapes(words),
            "nodes" => {
                let own = schema::items(Family::Node).iter();
                kinds(Family::Node, own.chain(schema::effect_nodes()), words)
            }
            "text_animation" => labelled(app_text::changes().map(|c| (c, format!("param.{c}"))), words),
            "layer_kinds" => {
                let all = LayerKind::plain();
                labelled(all.iter().map(|k| (k.code(), format!("name.{}", k.code()))), words)
            }
            "commands" => of_commands(app, commands, words),
            _ => fonts(app, words),
        };
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let left = found.len().saturating_sub(most);
        let found: Vec<Json> = found.into_iter().take(most).map(|(_, one)| one).collect();
        if !found.is_empty() {
            out.insert(list.to_owned(), Json::Array(found));
        }
        if left > 0 {
            out.insert(format!("more_{list}"), json!(left));
        }
    }
    if out.is_empty() {
        return Err(format!("nothing is called \"{words}\". Try other words, or give a whole list with in"));
    }
    Ok(Json::Object(out))
}

/// Everything fits when there are no words.
fn how_well(key: &str, words: &str) -> Option<u32> {
    if words.is_empty() { Some(0) } else { score(key, words).or_else(|| fits(key, words)) }
}

fn labelled<'a>(all: impl Iterator<Item = (&'a str, String)>, words: &str) -> Vec<(u32, Json)> {
    let one = |(code, key): (&str, String)| {
        let found = how_well(&key, words).or_else(|| fits(code, words))?;
        Some((found, json!({ "kind": code, "name": app_labels::text(&key) })))
    };
    all.filter_map(one).collect()
}

fn shapes(words: &str) -> Vec<(u32, Json)> {
    let forms = ["rectangle", "ellipse", "polygon", "star", "path"];
    labelled(forms.into_iter().map(|f| (f, format!("name.{f}"))), words)
}

fn kinds<'a>(family: Family, all: impl Iterator<Item = &'a ItemSpec>, words: &str) -> Vec<(u32, Json)> {
    let one = |spec: &ItemSpec| {
        let key = schema::label_key(family, spec.key);
        let found = how_well(&key, words)?;
        let values: Vec<&str> = spec.params.iter().filter(|p| !p.hidden).map(|p| &*p.key).collect();
        Some((found, json!({ "kind": spec.key, "name": app_labels::text(&key), "values": values })))
    };
    all.filter_map(one).collect()
}

fn of_commands(app: &App, commands: &Registry, words: &str) -> Vec<(u32, Json)> {
    let for_ai = commands.iter().filter(|c| why_not_for_an_ai(&c.id).is_none());
    let one = |command: &app_commands::Command| {
        let key = command.label_key();
        let found = how_well(&key, words)?;
        let why = commands.why_not(&command.id, app);
        let why = why.map(|r| app_labels::of("reason", r.0));
        let mut line = json!({ "command": command.id, "name": app_labels::text(&key) });
        if let Some(why) = why {
            line["not_now"] = json!(why);
        }
        Some((found, line))
    };
    // Effects have a list of their own.
    for_ai.filter(|c| !c.id.starts_with("effect.")).filter_map(one).collect()
}

fn fonts(app: &App, words: &str) -> Vec<(u32, Json)> {
    let families = app.fonts.families().into_iter();
    let one = |family: String| {
        let found = if words.is_empty() { 0 } else { fits(&family, words)? };
        // The styles of hundreds of fonts are too much, and slow to find.
        let styles = (!words.is_empty()).then(|| app.fonts.styles(&family).into_iter().map(|s| s.name).collect());
        let styles: Vec<String> = styles.unwrap_or_default();
        Some((found, json!({ "family": family, "styles": styles })))
    };
    families.filter_map(one).collect()
}
