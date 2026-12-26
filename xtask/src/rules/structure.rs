use super::Problem;
use crate::source::File;

/// From the bottom up. A crate may use only crates in rows above its own (docs/architecture.md).
pub const LAYERS: &[&[&str]] = &[
    &[
        "app_time",
        "app_geom",
        "app_color",
        "app_media_ffi",
        "app_line",
        "app_browse",
        "app_frames",
        "app_lens",
        "app_solve",
    ],
    &["app_project", "app_bridge"],
    &["app_format", "app_labels"],
    &["app_media", "app_text", "app_path", "app_paint", "app_expr", "app_update"],
    &["app_render", "app_audio"],
    &["app_export", "app_scenes", "app_cutout", "app_denoise", "app_trace"],
    &["app_survey"],
    &["app_commands"],
    &["app_ai"],
    &["app_ui_kit"],
    &["app_panels"],
    &["video_app"],
];

/// Only these may know about the window.
const WINDOW: &[&str] = &["app_ui_kit", "video_app"];

/// The one crate that may hold unsafe code: what FFmpeg offers and its safe bindings do not reach.
const UNSAFE: &str = "crates/app_media_ffi/src/";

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
            let line = line.strip_prefix("[dependencies.").map_or(line, |l| l.trim_end_matches(']'));
            let used = line.split(['.', ' ', '=']).next().unwrap_or_default();
            if layer_of(used).is_some_and(|l| l >= own) && used != krate {
                let fix = "move the shared part down a layer; never reach up or sideways";
                out.push(Problem::new(&file.path, i + 1, format!("{krate} may not use {used}"), fix));
            }
            if ["egui", "eframe", "egui_wgpu", "winit"].contains(&used) && !WINDOW.contains(&krate) {
                let fix = "panels use what app_ui_kit exports; others ask for it with a ViewRequest";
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
    let allow = lines(
        files,
        |f| f.is_rust(),
        |l| ["#[allow(", "#![allow(", "#[expect(", "#![expect("].iter().any(|w| l.contains(w)),
    );
    let allow = allow.filter(|(f, i)| {
        let line = f.text.lines().nth(i - 1).unwrap_or_default();
        !(f.path.starts_with(UNSAFE) && line == "#![allow(unsafe_code)]")
    });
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

/// The log can not write in the log that it failed.
const LOG: &str = "crates/video_app/src/log_file.rs";

/// Work that was not written must be noticed. Files that are only cleared away, and threads that end, may go in silence.
pub fn a_failed_save_is_told(files: &[File]) -> Vec<Problem> {
    let writes = ["fs::write(", "fs::rename(", "fs::copy(", "File::create(", "sync_all(", "write_whole(", "save("];
    let mut out = Vec::new();
    for file in files.iter().filter(|f| f.is_rust() && f.path != LOG) {
        for (i, line) in file.app_lines() {
            let silent = line.contains("let _ =") || line.trim_start().starts_with("_ =") || line.ends_with(".ok();");
            if silent && writes.iter().any(|w| line.contains(w)) {
                let fix = "give the error on with `?`, tell him with a message, or at least write it in the log";
                out.push(Problem::new(&file.path, i, "a file that is not written, and nobody is told", fix));
            }
        }
    }
    out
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

const FINGERPRINTS: &str = "crates/app_format/tests/files/fingerprints.tsv";

/// Project files of old versions are never changed: they stand for the files he has.
pub fn old_files_are_unchanged(files: &[File]) -> Vec<Problem> {
    let known = files.iter().find(|f| f.path == FINGERPRINTS).map_or("", |f| f.text.as_str());
    let old = files.iter().filter(|f| f.path.ends_with(".create"));
    let mut lines: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for file in old {
        let name = file.path.rsplit('/').next().unwrap_or_default();
        let line = format!("{name}\t{:016x}", fingerprint(&file.text));
        if !known.lines().any(|l| l == line) {
            let fix = "put the old file back with git; only a NEW file gets a new line in fingerprints.tsv";
            out.push(Problem::new(&file.path, 1, format!("not the file that was written then ({line})"), fix));
        }
        lines.push(name.to_owned());
    }
    for (i, line) in known.lines().enumerate() {
        if !lines.iter().any(|n| line.starts_with(n.as_str())) {
            out.push(Problem::new(FINGERPRINTS, i + 1, format!("{line} is gone"), "put the old file back with git"));
        }
    }
    out
}

/// FNV-1a: the same on every machine and in every version of Rust.
pub fn fingerprint(text: &str) -> u64 {
    let bytes = text.bytes().filter(|b| *b != b'\r');
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Text from him becomes a name in one place, so a word of the app never ends up in a project.
pub fn names_are_made_in_one_place(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    // Layouts are not in a project: their names are his alone.
    let elsewhere =
        |f: &&File| f.krate().is_some_and(|k| k != "app_project") && !f.path.ends_with("docking/layouts.rs");
    for file in files.iter().filter(elsewhere) {
        for (i, line) in file.app_lines() {
            if line.contains("Name::own(") || line.contains("Name::Own(") && !line.contains("=>") {
                let fix = "he typed it: Edit::rename. The app made it up: Name::next, Name::Word or Name::Source";
                out.push(Problem::new(&file.path, i, "a name made outside Edit::rename", fix));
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
            ("app_render", "[dependencies.app_panels]"),
            ("app_panels", "egui.workspace = true"),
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
    fn a_save_that_fails_in_silence_is_stopped() {
        let check = |line: &str| a_failed_save_is_told(&[File::new("crates/a/src/x.rs", line)]).len();
        assert_eq!(check("let _ = fs::write(&path, text);"), 1);
        assert_eq!(check("save(project, &path).ok();"), 1);
        assert_eq!(check("fs::write(&path, text)?;"), 0);
        assert_eq!(check("let _ = fs::remove_file(&half);"), 0);
    }

    #[test]
    fn switched_off_lints_and_tests_are_stopped() {
        assert_eq!(lints_are_on(&[File::new("crates/a/Cargo.toml", "[package]")]).len(), 1);
        assert!(lints_are_on(&[File::new("crates/a/Cargo.toml", LINTS)]).is_empty());
        assert_eq!(lints_are_on(&[File::new("crates/a/src/lib.rs", "#[allow(dead_code)]")]).len(), 1);
        assert_eq!(lints_are_on(&[File::new("crates/a/src/lib.rs", "#![expect(clippy::panic)]")]).len(), 1);
        let unsafe_code = "#![allow(unsafe_code)]";
        assert!(lints_are_on(&[File::new("crates/app_media_ffi/src/lib.rs", unsafe_code)]).is_empty());
        assert_eq!(lints_are_on(&[File::new("crates/a/src/lib.rs", unsafe_code)]).len(), 1);
        assert_eq!(no_switched_off_tests(&[File::new("crates/a/src/lib.rs", "    #[ignore = \"later\"]")]).len(), 1);
    }

    #[test]
    fn a_changed_or_missing_old_file_is_noticed() {
        let file = File::new("crates/app_format/tests/files/format-1.create", "a");
        let list = |hash: &str| File::new(FINGERPRINTS, &format!("format-1.create\t{hash}"));
        let good = list(&format!("{:016x}", fingerprint("a")));
        assert!(old_files_are_unchanged(&[file.clone(), good.clone()]).is_empty());
        assert_eq!(old_files_are_unchanged(&[file, list("0")]).len(), 1);
        assert_eq!(old_files_are_unchanged(&[good]).len(), 1);
    }

    #[test]
    fn a_word_of_the_app_can_not_become_a_name() {
        let line = "let n = Name::own(text(\"param.radius\"));";
        assert_eq!(names_are_made_in_one_place(&[File::new("crates/app_panels/src/x.rs", line)]).len(), 1);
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
