//! What the prototype can do, and how far each thing has come in the app (docs/ledger.md).

use crate::rules::Problem;
use crate::source::{File, read_all};
use std::collections::{BTreeMap, BTreeSet};

const PATH: &str = "reference/ledger.tsv";

const STATUSES: &[&str] = &["open", "partial", "not_verified", "verified", "dropped"];

struct Row<'a> {
    line: usize,
    feature: &'a str,
    step: &'a str,
    status: &'a str,
    proof: &'a str,
}

fn rows(files: &[File]) -> Vec<Row<'_>> {
    let text = files.iter().find(|f| f.path == PATH).map_or("", |f| f.text.as_str());
    let lines = text.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
    lines
        .map(|(i, l)| {
            let mut parts = l.split('\t');
            let mut next = || parts.next().unwrap_or_default();
            Row { line: i + 1, feature: next(), step: next(), status: next(), proof: next() }
        })
        .collect()
}

pub fn is_in_order(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut seen = BTreeMap::new();
    for row in rows(files) {
        let mut say = |what: String, fix| out.push(Problem::new(PATH, row.line, what, fix));
        if let Some(first) = seen.insert(row.feature, row.line) {
            say(format!("{} is also on line {first}", row.feature), "keep one row");
        }
        if !STATUSES.contains(&row.status) {
            say(format!("unknown status {}", row.status), "open, partial, not_verified, verified or dropped");
        }
        let proven =
            row.status == "open" || row.status == "dropped" && !row.proof.is_empty() || has_test(files, row.proof);
        if !proven {
            let what = format!("{} is {} without proof", row.feature, row.status);
            say(what, "name a test that is there: <crate>/<path>.rs::<function>; dropped: who said so and when");
        }
    }
    out
}

const PROTOTYPE: &str = "reference/prototype.json";

/// Every command, effect and node of the prototype has a row, so nothing disappears in silence.
pub fn has_it_all(files: &[File]) -> Vec<Problem> {
    let Some(prototype) = files.iter().find(|f| f.path == PROTOTYPE) else { return Vec::new() };
    let there: BTreeSet<&str> = rows(files).iter().map(|r| r.feature).collect();
    let mut part = "";
    let mut out = Vec::new();
    for (i, line) in prototype.text.lines().enumerate() {
        let depth = line.len() - line.trim_start().len();
        let mut words = line.split('"').skip(1).step_by(2);
        let (key, value) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let feature = match (part, depth) {
            (_, 1) => {
                part = key;
                continue;
            }
            ("COMMANDS", 3) if key == "id" => format!("command.{value}"),
            ("EFFECTS", 2) if !key.is_empty() => format!("effect.{key}"),
            ("NODE_TYPES", 2) if !key.is_empty() => format!("node.{key}"),
            _ => continue,
        };
        if !there.contains(feature.as_str()) {
            let fix = "put its row back; what he does not want has the status dropped, with his words";
            out.push(Problem::new(PROTOTYPE, i + 1, format!("{feature} has no row in {PATH}"), fix));
        }
    }
    out
}

fn has_test(files: &[File], proof: &str) -> bool {
    let Some((path, function)) = proof.split_once("::") else { return false };
    let file = files.iter().find(|f| f.path == format!("crates/{path}"));
    file.is_some_and(|f| f.text.contains(&format!("fn {function}(")))
}

pub fn summary() -> bool {
    let Ok(files) = read_all() else { return false };
    let mut steps: BTreeMap<u32, BTreeMap<&str, usize>> = BTreeMap::new();
    for row in rows(&files) {
        *steps.entry(row.step.parse().unwrap_or(0)).or_default().entry(row.status).or_default() += 1;
    }
    for (step, counts) in steps {
        let text: Vec<String> = counts.iter().map(|(s, n)| format!("{n} {s}")).collect();
        println!("step {step}: {}", text.join(", "));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_built_without_a_test_that_exists() {
        let test = File::new("crates/a/tests/t.rs", "#[test]\nfn works() {}");
        let check = |row: &str| is_in_order(&[test.clone(), File::new(PATH, row)]).len();
        assert_eq!(check("command.x\t4\topen\t"), 0);
        assert_eq!(check("command.x\t4\tnot_verified\ta/tests/t.rs::works"), 0);
        assert_eq!(check("command.x\t4\tnot_verified\ta/tests/t.rs::gone"), 1);
        assert_eq!(check("command.x\t4\tverified\t"), 1);
        assert_eq!(check("command.x\t4\tdone\ta/tests/t.rs::works"), 1);
        assert_eq!(check("command.x\t4\topen\t\ncommand.x\t4\topen\t"), 1);
    }

    #[test]
    fn a_row_that_is_taken_away_is_missed() {
        let text = "{\n \"COMMANDS\": [\n  {\n   \"id\": \"view.fit\"\n  }\n ],\n \"EFFECTS\": {\n  \"glow\": {\n   \"version\": 1";
        let check = |rows: &str| has_it_all(&[File::new(PROTOTYPE, text), File::new(PATH, rows)]).len();
        assert_eq!(check("command.view.fit\t4\topen\t\neffect.glow\t5\topen\t"), 0);
        assert_eq!(check("command.view.fit\t4\topen\t"), 1);
    }
}
