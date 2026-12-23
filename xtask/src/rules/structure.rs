use super::Problem;
use crate::source::File;

/// From the bottom up. A crate may use only crates in rows above its own (docs/architecture.md).
pub const LAYERS: &[&[&str]] = &[
    &["app_time", "app_geom", "app_color"],
    &["app_project"],
    &["app_format", "app_labels"],
    &["app_media", "app_text", "app_path", "app_paint", "app_expr"],
    &["app_render", "app_audio"],
    &["app_export"],
    &["app_commands"],
    &["app_ui_kit"],
    &["app_panels"],
    &["video_app"],
];

/// Only these may know about the window.
const WINDOW: &[&str] = &["app_ui_kit", "app_panels", "video_app"];

const MAX_LINES: usize = 800;

fn layer_of(krate: &str) -> Option<usize> {
    LAYERS.iter().position(|l| l.contains(&krate))
}

pub fn layers(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.path.ends_with("Cargo.toml")) {
        let Some(krate) = file.krate() else { continue };
        let Some(own) = layer_of(krate) else {
            let fix = "add it to LAYERS in xtask/src/rules/structure.rs and to docs/architecture.md";
            out.push(Problem::new(&file.path, 1, format!("{krate} has no layer"), fix));
            continue;
        };
        let deps = file.text.split("[dev-dependencies]").next().unwrap_or_default();
        for (i, line) in deps.lines().enumerate() {
            let used = line.split(['.', ' ', '=']).next().unwrap_or_default();
            if layer_of(used).is_some_and(|l| l >= own) && used != krate {
                let fix = "move the shared part down a layer; never reach up or sideways";
                out.push(Problem::new(&file.path, i + 1, format!("{krate} may not use {used}"), fix));
            }
            if ["egui", "eframe", "egui_wgpu", "winit"].contains(&used) && !WINDOW.contains(&krate) {
                let fix = "ask for it with a ViewRequest, or do it in app_ui_kit / app_panels";
                out.push(Problem::new(&file.path, i + 1, format!("{krate} may not know about the window"), fix));
            }
        }
    }
    out
}

pub fn lints_are_on(files: &[File]) -> Vec<Problem> {
    let manifests = files.iter().filter(|f| f.path.ends_with("Cargo.toml"));
    let off = manifests.filter(|f| !f.text.contains("[lints]\nworkspace = true"));
    let manifest =
        off.map(|f| Problem::new(&f.path, 1, "the shared lint rules are not on", "add [lints] workspace = true"));
    let allow = lines(files, |f| f.is_rust(), |l| l.contains("#[allow(") || l.contains("#![allow("));
    manifest
        .chain(allow.map(|(f, i)| {
            Problem::new(&f.path, i, "a lint is switched off", "fix what it says, or change the rule for all of us")
        }))
        .collect()
}

pub fn short_files(files: &[File]) -> Vec<Problem> {
    let long = files.iter().filter(|f| f.is_rust() && f.text.lines().count() > MAX_LINES);
    long.map(|f| {
        let what = format!("{} lines, the limit is {MAX_LINES}", f.text.lines().count());
        Problem::new(&f.path, MAX_LINES, what, "split it by what it does")
    })
    .collect()
}

pub fn no_switched_off_tests(files: &[File]) -> Vec<Problem> {
    let off = lines(files, |f| f.is_rust(), |l| l.trim_start().starts_with("#[ignore"));
    off.map(|(f, i)| {
        let fix = "make it pass, or remove it with the feature it tested; needs his PC: put it in tools/ instead";
        Problem::new(&f.path, i, "a test is switched off", fix)
    })
    .collect()
}

pub fn agents_is_short(files: &[File]) -> Vec<Problem> {
    let long = files.iter().filter(|f| f.path == "AGENTS.md" && f.text.lines().count() > 80);
    long.map(|f| {
        Problem::new(
            &f.path,
            80,
            "too long to be read with care",
            "move detail to docs/ and link it, or make a rule here",
        )
    })
    .collect()
}

/// A document that names a file of ours must name one that is there.
pub fn named_files_exist(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.path.ends_with(".md")) {
        for (i, line) in file.text.lines().enumerate() {
            for name in line.split('`').skip(1).step_by(2) {
                let ours = ["crates/", "xtask/", "docs/", "reference/"].iter().any(|p| name.starts_with(p));
                let path = name.trim_end_matches('/');
                if ours && !name.contains(['*', '<', ' ']) && !crate::source::root().join(path).exists() {
                    let fix = "correct the name, or remove the line";
                    out.push(Problem::new(&file.path, i + 1, format!("{name} does not exist"), fix));
                }
            }
        }
    }
    out
}

fn lines<'a>(
    files: &'a [File],
    which: impl Fn(&File) -> bool + 'a,
    bad: impl Fn(&str) -> bool + 'a,
) -> impl Iterator<Item = (&'a File, usize)> {
    // This folder writes about the very things it forbids.
    let files = files.iter().filter(move |f| which(f) && !f.path.starts_with("xtask/src/rules/"));
    let all = files.flat_map(|f| f.text.lines().enumerate().map(move |(i, l)| (f, i + 1, l)));
    all.filter(move |(_, _, l)| bad(l)).map(|(f, i, _)| (f, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINTS: &str = "[lints]\nworkspace = true\n";

    #[test]
    fn reaching_up_or_sideways_is_stopped() {
        let bad = [
            ("app_time", "app_project.workspace = true"),
            ("app_format", "app_labels = { path = \"../app_labels\" }"),
            ("app_render", "egui.workspace = true"),
            ("app_new", ""),
        ];
        for (krate, dep) in bad {
            let file = File::new(&format!("crates/{krate}/Cargo.toml"), &format!("[dependencies]\n{dep}\n"));
            assert_eq!(layers(&[file]).len(), 1, "{krate}: {dep}");
        }
        let good = File::new("crates/app_format/Cargo.toml", "[dependencies]\napp_project.workspace = true\n");
        assert!(layers(&[good]).is_empty());
    }

    #[test]
    fn switched_off_lints_and_tests_are_stopped() {
        assert_eq!(lints_are_on(&[File::new("crates/a/Cargo.toml", "[package]")]).len(), 1);
        assert!(lints_are_on(&[File::new("crates/a/Cargo.toml", LINTS)]).is_empty());
        assert_eq!(lints_are_on(&[File::new("crates/a/src/lib.rs", "#[allow(dead_code)]")]).len(), 1);
        assert_eq!(no_switched_off_tests(&[File::new("crates/a/src/lib.rs", "    #[ignore = \"later\"]")]).len(), 1);
    }

    #[test]
    fn long_files_are_stopped() {
        assert_eq!(short_files(&[File::new("crates/a/src/lib.rs", &"x\n".repeat(801))]).len(), 1);
        assert!(short_files(&[File::new("crates/a/src/lib.rs", &"x\n".repeat(800))]).is_empty());
        assert_eq!(agents_is_short(&[File::new("AGENTS.md", &"x\n".repeat(81))]).len(), 1);
    }

    #[test]
    fn a_document_can_not_name_a_file_that_is_gone() {
        assert_eq!(named_files_exist(&[File::new("AGENTS.md", "see `docs/no_such_file.md`")]).len(), 1);
        assert!(named_files_exist(&[File::new("AGENTS.md", "see `xtask/src/main.rs`")]).is_empty());
    }
}
