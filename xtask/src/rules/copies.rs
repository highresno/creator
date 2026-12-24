use super::Problem;
use crate::source::File;
use std::collections::HashMap;

/// This many lines in a row that are the same, names aside, are one thing written twice.
const WINDOW: usize = 10;

/// Finds code that was copied and perhaps given other names.
pub fn no_copied_code(files: &[File]) -> Vec<Problem> {
    let mut seen: HashMap<String, (&str, usize)> = HashMap::new();
    let mut out: Vec<Problem> = Vec::new();
    for file in files.iter().filter(|f| f.is_rust()) {
        let lines: Vec<(usize, String)> = file
            .app_lines()
            .map(|(i, l)| (i, shape(l)))
            .filter(|(_, l)| {
                l.len() > 2 && !l.starts_with("use ") && !l.starts_with("mod ") && !l.starts_with("pub use")
            })
            .collect();
        let mut skip_to = 0;
        for window in lines.windows(WINDOW) {
            let Some((line, _)) = window.first() else { continue };
            let text: Vec<&str> = window.iter().map(|(_, l)| l.as_str()).collect();
            // Ten short lines (a list of names) say nothing; code does.
            if *line < skip_to || text.iter().map(|l| l.len()).sum::<usize>() < 220 {
                continue;
            }
            match seen.get(&text.join("\n")) {
                Some((other, at)) => {
                    let fix = "make one shared function or building block and use it in both places";
                    out.push(Problem::new(&file.path, *line, format!("the same code as {other}:{at}"), fix));
                    skip_to = line + WINDOW;
                }
                None => _ = seen.insert(text.join("\n"), (&file.path, *line)),
            }
        }
    }
    out
}

/// From here a function says enough that writing it again is no accident of being short.
const ENOUGH: usize = 60;

/// Finds small helpers that were written again word for word, which `no_copied_code` is too coarse for.
pub fn no_function_twice(files: &[File]) -> Vec<Problem> {
    let mut seen: HashMap<String, (&str, usize)> = HashMap::new();
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.is_rust()) {
        let lines: Vec<(usize, &str)> = file.app_lines().collect();
        for (n, (at, line)) in lines.iter().enumerate() {
            let words = line.trim_start();
            let indent = &line[..line.len() - words.len()];
            let is_function = words.split("fn ").next().is_some_and(|b| b.is_empty() || b.starts_with("pub"));
            // What owns a thread always lets go of it in the same few words.
            if !is_function || !words.contains("fn ") || !words.ends_with('{') || words.contains("fn drop(") {
                continue;
            }
            let end = format!("{indent}}}");
            let inside = lines[n + 1..].iter().map(|(_, l)| *l).take_while(|l| *l != end).map(str::trim);
            let inside: Vec<&str> = inside.filter(|l| !l.is_empty()).collect();
            let body = inside.join("\n");
            if inside.len() < 2 || body.len() < ENOUGH {
                continue;
            }
            match seen.get(&body) {
                Some((other, there)) => {
                    let fix = "keep one of them, where both can reach it, and add it to COMPONENTS.md";
                    out.push(Problem::new(&file.path, *at, format!("the same function as {other}:{there}"), fix));
                }
                None => _ = seen.insert(body, (&file.path, *at)),
            }
        }
    }
    out
}

/// What has been written in several places before, and the only files it may be in now.
const HAS_A_HOME: [(&str, &[&str]); 5] = [
    ("1.055", &["crates/app_color/src/curve.rs", "crates/app_render/src/shaders/light.wgsl"]),
    ("12.92", &["crates/app_color/src/curve.rs", "crates/app_render/src/shaders/light.wgsl"]),
    // `app_media` has it in the standards for films, beside those with other numbers.
    (
        "0.7152",
        &["crates/app_color/src/lib.rs", "crates/app_render/src/shaders/light.wgsl", "crates/app_media/src/picture.rs"],
    ),
    (".per_second() * ", &["crates/app_time/src/lib.rs"]),
    ("\"XDG_DATA_HOME\"", &["crates/app_format/src/home.rs"]),
];

pub fn formulas_have_a_home(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.is_code() && f.path.starts_with("crates/") && f.path.contains("/src/")) {
        for (i, line) in file.text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            // Turning a time into another rate: divided by one, times another.
            let is = |what: &str| {
                line.contains(what)
                    && (what != ".per_second() * " || line.matches("per_second()").count() > 1 && line.contains(" / "))
            };
            for (what, homes) in HAS_A_HOME.iter().filter(|(w, homes)| is(w) && !homes.contains(&file.path.as_str())) {
                let fix = "use what is there (COMPONENTS.md), so a correction lands everywhere";
                out.push(Problem::new(&file.path, i + 1, format!("{} belongs in {}", what.trim(), homes[0]), fix));
            }
        }
    }
    out
}

/// The line without what a copy usually changes: own names, numbers and texts. Calls and keywords stay.
fn shape(line: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in line.trim().chars().chain([' ']) {
        if c == '"' {
            quoted = !quoted;
        }
        if quoted {
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        let keep = c == '(' || c == ':' || c == '!' || KEYWORDS.contains(&word.as_str());
        if !word.is_empty() {
            out.push_str(if keep { &word } else { "_" });
            word.clear();
        }
        out.push(c);
    }
    out.trim_end().to_owned()
}

const KEYWORDS: &[&str] = &[
    "let", "if", "else", "for", "in", "match", "return", "fn", "pub", "use", "mod", "struct", "enum", "impl", "mut",
    "self",
];

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "fn draw(ui: &mut Ui) {
    let row = ui.allocate(width);
    if row.hovered() { ui.paint(row, hover); }
    let name = ui.text(row, label);
    let value = ui.field(row, number);
    if value.changed() { store.edit(address, value.get()); }
    if value.clicked() { session.pick(address); }
    ui.line(row, border);
    ui.icon(row, icon);
    ui.link(row, address);
    ui.finish(row, name);
}";

    #[test]
    fn a_small_helper_written_again_is_found() {
        let rate = "fn rate(fps: Fps) -> String {
    let text = format!(\"{:.3}\", fps.per_second());
    text.trim_end_matches('0').to_owned()
}";
        let again = rate.replace("fn rate", "    pub(crate) fn name_of_rate").replace("\n}", "\n    }");
        let files = [File::new("crates/a/src/one.rs", rate), File::new("crates/b/src/two.rs", &again)];
        assert_eq!(no_function_twice(&files).len(), 1);
    }

    #[test]
    fn a_formula_away_from_its_home_is_found() {
        let check = |path: &str, line: &str| formulas_have_a_home(&[File::new(path, line)]).len();
        let curve = "let c = 1.055 * pow(v, 0.4166) - 0.055;";
        assert_eq!(check("crates/app_render/src/shaders/new.wgsl", curve), 1);
        assert_eq!(check("crates/app_render/src/shaders/light.wgsl", curve), 0);
        assert_eq!(check("crates/a/src/x.rs", "let n = f / a.per_second() * b.per_second();"), 1);
        assert_eq!(check("crates/a/src/x.rs", "let n = f.per_second() * 2.0;"), 0);
    }

    #[test]
    fn a_copy_with_other_names_is_found() {
        let copy = CODE.replace("row", "line_box").replace("value", "amount").replace("number", "42");
        let files = [File::new("crates/a/src/one.rs", CODE), File::new("crates/b/src/two.rs", &copy)];
        assert_eq!(no_copied_code(&files).len(), 1);
        assert!(no_copied_code(&files[..1]).is_empty());
    }
}
