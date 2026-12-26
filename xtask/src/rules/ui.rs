use super::Problem;
use crate::source::File;

/// Where raw values and egui's own controls are allowed: the building blocks themselves.
const TOKENS: &str = "crates/app_ui_kit/src/tokens";
const KEYS: &str = "crates/app_ui_kit/src/keys";
const KIT: &str = "app_ui_kit";
const UI: &[&str] = &[KIT, "app_panels", "video_app"];

pub fn only_tokens(files: &[File]) -> Vec<Problem> {
    let raw = [
        "Color32::from_rgb",
        "Color32::from_rgba",
        "Color32::from_gray",
        "Color32::from_hex",
        "Color32::WHITE",
        "Color32::BLACK",
        "Color32::RED",
        "hex_color!",
        "FontId::proportional(",
        "FontId::monospace(",
        "FontId::new(",
        "Rounding::same(",
        "CornerRadius::same(",
    ];
    find(
        files,
        |f| in_ui(f) && !f.path.starts_with(TOKENS),
        &raw,
        |hit| {
            (
                format!("a raw value: {hit}"),
                "use a token from app_ui_kit; a new one goes in its tokens file, named for what it is for",
            )
        },
    )
}

pub fn only_our_own_controls(files: &[File]) -> Vec<Problem> {
    let own = [
        "egui::Slider",
        "egui::DragValue",
        "egui::TextEdit",
        "egui::Button",
        "egui::ComboBox",
        "egui::Checkbox",
        "egui::CollapsingHeader",
        "egui::Window",
        "egui::SidePanel",
        "Slider::new(",
        "DragValue::new(",
        "TextEdit::",
        "ComboBox::",
        ".button(",
        ".small_button(",
        ".checkbox(",
        ".radio(",
        ".selectable_label(",
        ".collapsing(",
        ".menu_button(",
        ".context_menu(",
        ".on_hover_text(",
        ".text_edit_singleline(",
        ".color_edit_button",
    ];
    find(
        files,
        |f| in_ui(f) && f.krate() != Some(KIT),
        &own,
        |hit| {
            (
                format!("egui's own control: {hit}"),
                "use the building block in COMPONENTS.md; add what is missing to it, for everybody",
            )
        },
    )
}

/// A key read in a panel is a key he has not approved.
pub fn keys_go_through_the_list(files: &[File]) -> Vec<Problem> {
    let own = ["key_pressed(", "key_down(", "key_released(", "consume_key(", "consume_shortcut(", "Key::"];
    find(
        files,
        |f| in_ui(f) && !f.path.starts_with(KEYS),
        &own,
        |hit| {
            (
                format!("a key read here: {hit}"),
                "keys are only in app_commands/approved-keys.tsv; ui_kit's keys file sends them on",
            )
        },
    )
}

/// Whatever is written in a panel and is not a code name is something Magnus would see.
pub fn words_come_from_the_table(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in
        files.iter().filter(|f| in_ui(f) && !f.path.starts_with(KEYS) && !is_for_an_ai(f) && f.path != HOW_IT_WAS_BUILT)
    {
        let never_seen = |l: &str| ["log::", "include_", "env::var", "Program::new("].iter().any(|w| l.contains(w));
        for (i, line) in file.app_lines().filter(|(_, l)| !never_seen(l)) {
            for text in line.split('"').skip(1).step_by(2).filter(|t| !is_code(t)) {
                let fix = "put it in crates/app_labels/src/labels.txt and use app_labels::text(\"code.name\")";
                out.push(Problem::new(&file.path, i, format!("a word in the code: \"{text}\""), fix));
            }
        }
    }
    out
}

/// Names that come from outside: keys on a keyboard, fonts, formats of films, film files, JavaScript, Blender and Windows.
const FROM_OUTSIDE: [&str; 12] = [
    "crates/app_browse/src/drives.rs",
    "crates/app_commands/src/keys.rs",
    "crates/app_cutout/src/model/net.rs",
    "crates/app_expr/src/host.rs",
    "crates/app_expr/src/parse.rs",
    "crates/app_media/src/color_profile.rs",
    "crates/app_project/src/content/font.rs",
    "crates/app_project/src/graph/names.rs",
    "crates/app_scenes/src/program.rs",
    "crates/app_scenes/src/read.rs",
    "crates/app_text/src/face.rs",
    "crates/app_text/src/fonts.rs",
];

/// What is said to an AI and to other programs. He never sees it: what he sees is still in the table.
const FOR_AN_AI: [&str; 4] = ["crates/app_ai/", "crates/app_bridge/", "crates/app_line/", "crates/video_app/src/ai/"];

/// The names of what a build is told, in capitals as the system has them.
const HOW_IT_WAS_BUILT: &str = "crates/video_app/src/this_build.rs";

fn is_for_an_ai(file: &File) -> bool {
    FOR_AN_AI.iter().any(|folder| file.path.starts_with(folder))
}

/// Made anew for each picture on the screen, and gone after it.
const FOR_ONE_PICTURE: &str = "crates/app_panels/src/timeline/sight.rs";

/// A project a panel keeps is an old one after his next change. It may be kept only to see whether it is still the same.
pub fn no_old_project(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| in_ui(f) && f.path != FOR_ONE_PICTURE) {
        if file.text.contains("ptr_eq(") || file.text.contains(".same_content(") {
            continue;
        }
        for (i, line) in file.app_lines() {
            let kept = line.trim_start().split_once(": ").filter(|(name, _)| !name.contains(['(', '|', '=']));
            let kind = kept.and_then(|(_, kind)| kind.strip_suffix(',')).unwrap_or_default();
            if ["Project", "Store"].iter().any(|k| {
                let inside = kind.trim_start_matches("Option<").trim_start_matches("Arc<").trim_start_matches("Box<");
                inside.trim_end_matches('>') == *k
            }) {
                let fix = "ask `desk.app.store.project()` each time. If it is kept to save work: compare with \
                           `Arc::ptr_eq`, as `media/seen.rs` does";
                out.push(Problem::new(&file.path, i, "a copy of the project that grows old", fix));
            }
        }
    }
    out
}

/// Below the panels a text such as "Solid 1" is a display name that is made, compared or saved.
pub fn the_rest_has_no_words(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    let engine = |f: &&File| {
        let is_ours = f.krate().is_some_and(|k| k != "app_labels") && !in_ui(f) && !is_for_an_ai(f);
        is_ours && !FROM_OUTSIDE.contains(&f.path.as_str())
    };
    for file in files.iter().filter(engine) {
        for (i, line) in file.app_lines().filter(|(_, l)| !l.contains("log::")) {
            for text in line.split('"').skip(1).step_by(2).filter(|t| looks_shown(t)) {
                let fix = "keep, compare and send the code name; the words are in crates/app_labels/src/labels.txt. A \
                           name another program gives: add the file to FROM_OUTSIDE in xtask/src/rules/ui.rs";
                out.push(Problem::new(&file.path, i, format!("a display word: \"{text}\""), fix));
            }
        }
    }
    out
}

/// "Solid 1", "Gaussian Blur", "Comp {n}": begins with a capital and goes on in small letters, words only.
fn looks_shown(text: &str) -> bool {
    let mut first = text.chars();
    let begins = first.next().is_some_and(|c| c.is_ascii_uppercase()) && first.next().is_some_and(|c| c.is_lowercase());
    begins && text.chars().all(|c| c.is_alphanumeric() || " {}/&-,.!?".contains(c))
}

/// Code names, and text without letters such as "{} x {}" for numbers.
fn is_code(text: &str) -> bool {
    let mut depth = 0;
    // What stands between braces is put in when it runs, and `\u{d7}` is a sign.
    let written = text.replace("\\u{", "{");
    let written = written.chars().filter(|c| {
        depth += i32::from(*c == '{') - i32::from(*c == '}');
        depth == 0 && *c != '}'
    });
    let written: String = written.collect();
    let name = written.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_./:?".contains(c));
    name || !written.contains(char::is_alphabetic)
}

/// What was there before, this file, and the letters on the keys of his keyboard.
const MAY_HAVE_THEM: [&str; 3] = ["reference/", "xtask/src/rules/ui.rs", "crates/app_panels/src/settings/keyboard.txt"];

pub fn english_only(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| !MAY_HAVE_THEM.iter().any(|m| f.path.starts_with(m))) {
        for (i, line) in file.text.lines().enumerate() {
            if line.contains(['æ', 'ø', 'å', 'Æ', 'Ø', 'Å']) {
                let fix = "write it in English: code, comments, documents and everything on screen";
                out.push(Problem::new(&file.path, i + 1, "Norwegian text", fix));
            }
        }
    }
    out
}

fn in_ui(file: &File) -> bool {
    file.krate().is_some_and(|k| UI.contains(&k))
}

fn find(
    files: &[File],
    which: impl Fn(&File) -> bool,
    words: &[&str],
    say: impl Fn(&str) -> (String, &'static str),
) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| which(f)) {
        for (i, line) in file.app_lines() {
            // `ParamKey::` is not `Key::`.
            let whole = |w: &str| line.match_indices(w).any(|(at, _)| !line[..at].ends_with(char::is_alphanumeric));
            if let Some(hit) = words.iter().find(|w| whole(w)) {
                let (what, fix) = say(hit);
                out.push(Problem::new(&file.path, i, what, fix));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(line: &str) -> [File; 1] {
        [File::new("crates/app_panels/src/x.rs", line)]
    }

    #[test]
    fn raw_values_and_foreign_controls_are_stopped() {
        assert_eq!(only_tokens(&panel("let c = Color32::from_rgb(1, 2, 3);")).len(), 1);
        assert!(only_tokens(&[File::new("crates/app_ui_kit/src/tokens.rs", "Color32::from_rgb(1, 2, 3)")]).is_empty());
        assert_eq!(only_our_own_controls(&panel("ui.add(egui::Slider::new(&mut x, 0.0..=1.0));")).len(), 1);
        assert!(only_our_own_controls(&[File::new("crates/app_ui_kit/src/a.rs", "ui.button(x)")]).is_empty());
    }

    #[test]
    fn a_kept_project_is_stopped() {
        assert_eq!(no_old_project(&panel("    pub copy: Option<Arc<Project>>,")).len(), 1);
        assert_eq!(no_old_project(&panel("    before: Project,")).len(), 1);
        assert!(no_old_project(&panel("    project: &Project,")).is_empty());
        let compared = "    before: Arc<Project>,\nif Arc::ptr_eq(&self.before, now) {";
        assert!(no_old_project(&panel(compared)).is_empty());
    }

    #[test]
    fn a_display_name_below_the_panels_is_stopped() {
        let below = |line: &str| the_rest_has_no_words(&[File::new("crates/app_commands/src/x.rs", line)]).len();
        assert_eq!(below("if layer.name == \"Solid 1\" {"), 1);
        assert_eq!(below("format!(\"Comp {n}\")"), 1);
        assert_eq!(below("#[serde(skip_serializing_if = \"Option::is_none\")]"), 0);
        assert_eq!(below("EditError::Missing(\"the layer\")"), 0);
    }

    #[test]
    fn words_in_a_panel_are_stopped() {
        assert_eq!(words_come_from_the_table(&panel("kit.row(\"Blend mode\");")).len(), 1);
        assert_eq!(words_come_from_the_table(&panel("format!(\"Frame {n}\")")).len(), 1);
        assert_eq!(words_come_from_the_table(&panel("kit.row(\"none yet\");")).len(), 1);
        assert!(words_come_from_the_table(&panel("kit.row(text(\"param.blend\"));")).is_empty());
        assert!(words_come_from_the_table(&panel("format!(\"{w} \u{d7} {h}\")")).is_empty());
        assert!(words_come_from_the_table(&panel("format!(\"{w} \\u{d7} {h}\")")).is_empty());
        assert!(keys_go_through_the_list(&panel("ParamKey::new(x)")).is_empty());
        assert_eq!(keys_go_through_the_list(&panel("if ui.input(|i| i.key_pressed(k))")).len(), 1);
        assert_eq!(english_only(&panel("// l\u{e5}st")).len(), 1);
    }
}
