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
    fn a_copy_with_other_names_is_found() {
        let copy = CODE.replace("row", "line_box").replace("value", "amount").replace("number", "42");
        let files = [File::new("crates/a/src/one.rs", CODE), File::new("crates/b/src/two.rs", &copy)];
        assert_eq!(no_copied_code(&files).len(), 1);
        assert!(no_copied_code(&files[..1]).is_empty());
    }
}
