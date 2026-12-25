//! The lists that stand beside the code: they must say what is true, and some of them are not ours to change.

use super::Problem;
use super::structure::fingerprint;
use crate::source::File;
use std::collections::BTreeSet;

const KEYS: &str = "crates/app_commands/approved-keys.tsv";
/// Of the list as he approved it last.
const KEYS_ARE: u64 = 0x115c_d23e_0e90_ce5e;

/// A line in the list of keys is something Magnus has said, not something the code needs.
pub fn approved_keys_are_his(files: &[File]) -> Vec<Problem> {
    let list = files.iter().find(|f| f.path == KEYS).filter(|f| fingerprint(&f.text) != KEYS_ARE);
    let fix = "put the list back. Only when he has asked for the key in his own words: change it, write his words in the \
               commit, and set KEYS_ARE in xtask/src/rules/lists.rs";
    let problem = |f: &File| {
        let what = format!("not the keys he approved (this one is {:#018x})", fingerprint(&f.text));
        Problem::new(KEYS, 1, what, fix)
    };
    list.map(problem).into_iter().collect()
}

const LABELS: &str = "crates/app_labels/src/labels.txt";

/// A code name that is asked for by hand and has no words shows itself on the screen.
pub fn labels_are_there(files: &[File]) -> Vec<Problem> {
    let Some(labels) = files.iter().find(|f| f.path == LABELS) else { return Vec::new() };
    let known: BTreeSet<&str> = labels.text.lines().filter_map(|l| Some(l.split_once(" = ")?.0)).collect();
    let mut out = Vec::new();
    for file in files {
        for (i, line) in file.app_lines() {
            // The name of a step is seen when he takes it back.
            for ask in ["edit(\"", "edit_joined(\"", "begin_drag(\"", "edit_paths(\""] {
                let names = line.match_indices(ask).filter_map(|(at, _)| line[at + ask.len()..].split('"').next());
                let has =
                    |n: &str| ["", "command.", "step."].iter().any(|g| known.contains(format!("{g}{n}").as_str()));
                for name in names.filter(|n| !n.is_empty() && !has(n)) {
                    let fix = "add it to crates/app_labels/src/labels.txt as step.<name>";
                    out.push(Problem::new(&file.path, i, format!("the step {name} has no words"), fix));
                }
            }
            for ask in ["text(\"", "say(\"", "refuse(\"", "label: \"", "news.push(\""] {
                let names = line.match_indices(ask).filter_map(|(at, _)| line[at + ask.len()..].split('"').next());
                for name in names.filter(|n| n.contains('.') && !n.contains(['{', ' ']) && !known.contains(n)) {
                    let fix = "add it to crates/app_labels/src/labels.txt, or correct the name";
                    out.push(Problem::new(&file.path, i, format!("{name} has no words"), fix));
                }
            }
        }
    }
    out
}

const COMPONENTS: &str = "COMPONENTS.md";

/// What the list of building blocks names must be where it says, or the next one builds it again.
pub fn components_are_there(files: &[File]) -> Vec<Problem> {
    let Some(list) = files.iter().find(|f| f.path == COMPONENTS) else { return Vec::new() };
    let known: BTreeSet<&str> = files.iter().filter(|f| f.is_code()).flat_map(|f| defined(&f.text)).collect();
    let fix = "correct the row: it is how the next one finds what is there";
    let (mut out, mut before) = (Vec::new(), Vec::new());
    for (i, line) in list
        .text
        .lines()
        .enumerate()
        .filter(|(_, l)| l.starts_with("| ") && !l.starts_with("| For |") && !l.starts_with("| ---"))
    {
        let cells: Vec<&str> = line.split(" | ").collect();
        let [_, uses, places] = cells[..] else { continue };
        let named: Vec<&str> = places.split('`').skip(1).step_by(2).collect();
        let kit =
            |p: &&str| if p.starts_with("crates/") { (*p).to_owned() } else { format!("crates/app_ui_kit/src/{p}") };
        let paths: Vec<String> =
            if places.trim_start().starts_with("same") { before.clone() } else { named.iter().map(kit).collect() };
        let there: Vec<&File> = files
            .iter()
            .filter(|f| paths.iter().any(|p| f.path == *p || p.ends_with('/') && f.path.starts_with(p)))
            .collect();
        if there.is_empty() {
            out.push(Problem::new(COMPONENTS, i + 1, format!("{places} is not there"), fix));
        }
        let gone = names(uses).into_iter().filter(|n| !known.contains(n));
        out.extend(gone.map(|n| Problem::new(COMPONENTS, i + 1, format!("nothing is called {n}"), fix)));
        before = paths;
    }
    out
}

/// `App::eval` and `waveform::{bars, whole}` as `eval`, `bars`, `whole`.
fn names(uses: &str) -> Vec<&str> {
    let codes = uses.split('`').skip(1).step_by(2);
    let ends = codes.flat_map(|c| c.rsplit("::").next().unwrap_or_default().split([',', '{', '}', ' ']));
    ends.filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect()
}

/// What a file makes: functions, types, and the fields and choices that begin a line.
fn defined(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty());
        let Some(first) = words.next() else { continue };
        out.extend(line.starts_with("    ").then_some(first));
        let mut before = first;
        for word in words {
            if ["fn", "struct", "enum", "mod", "type", "const", "static", "pub", "trait"].contains(&before) {
                out.push(word);
            }
            before = word;
        }
    }
    out
}

const LICENCES: &str = "docs/licences.md";

/// So common in Rust, and so free, that nobody needs to look: all MIT or Apache-2.0.
const PLAIN: [&str; 6] = ["serde", "serde_json", "log", "tempfile", "pollster", "image"];

/// A library with the wrong licence could force his whole app open.
pub fn libraries_have_a_licence(files: &[File]) -> Vec<Problem> {
    let Some(list) = files.iter().find(|f| f.path == LICENCES) else { return Vec::new() };
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.path.starts_with("crates/") && f.path.ends_with("Cargo.toml")) {
        let mut in_list = false;
        for (i, line) in file.text.lines().enumerate() {
            if line.starts_with('[') {
                in_list = line.contains("dependencies");
            }
            let name = line.split(['.', ' ', '=']).next().unwrap_or_default();
            let library =
                in_list && !line.starts_with(['[', '#', ' ']) && !name.is_empty() && !name.starts_with("app_");
            // `oxc` stands for `oxc_parser` and the others of that family.
            let family = name.split(['_', '-']).next().unwrap_or_default();
            let known = |n: &str| PLAIN.contains(&n) || list.text.contains(&format!("`{n}`"));
            if library && !known(name) && !known(family) {
                let fix =
                    "look up its licence and add a row. MIT, Apache, BSD, Zlib: fine. GPL: never. Others: ask first";
                out.push(Problem::new(&file.path, i + 1, format!("{name} is not in {LICENCES}"), fix));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_line_in_the_list_of_keys_is_stopped() {
        assert_eq!(approved_keys_are_his(&[File::new(KEYS, "*\tCtrl+J\tSomething an agent wanted\n")]).len(), 1);
    }

    #[test]
    fn a_code_name_without_words_is_stopped() {
        let labels = File::new(LABELS, "message.failed = That did not work\n");
        let ask = |line| labels_are_there(&[labels.clone(), File::new("crates/app_panels/src/x.rs", line)]).len();
        assert_eq!(ask("desk.say(\"message.failed\");"), 0);
        assert_eq!(ask("desk.say(\"message.fialed\");"), 1);
        assert_eq!(ask("app.store.edit(\"layer.gone\", place, |e| Ok(()))"), 1);
        assert_eq!(ask("Notice { label: \"message.gone\", about }"), 1);
    }

    #[test]
    fn a_building_block_that_is_gone_is_noticed() {
        let code = File::new("crates/app_ui_kit/src/menu.rs", "pub fn open(x: i32) {}\npub struct Row {\n");
        let row = |r: &str| components_are_there(&[File::new(COMPONENTS, r), code.clone()]).len();
        assert_eq!(row("| Menus | `menu::open`, `Row` | `menu.rs` |"), 0);
        assert_eq!(row("| Menus | `menu::opened` | `menu.rs` |"), 1);
        assert_eq!(row("| Menus | `menu::open` | `menus.rs` |"), 1);
    }

    #[test]
    fn a_library_nobody_has_looked_at_is_stopped() {
        let list = File::new(LICENCES, "| `kurbo` | Curves | MIT |");
        let uses = |dep: &str| {
            let file =
                File::new("crates/app_path/Cargo.toml", &format!("[package]\nname = \"x\"\n[dependencies]\n{dep}\n"));
            libraries_have_a_licence(&[list.clone(), file]).len()
        };
        assert_eq!((uses("kurbo.workspace = true"), uses("app_geom.workspace = true")), (0, 0));
        assert_eq!(uses("x264 = \"1\""), 1);
    }
}
