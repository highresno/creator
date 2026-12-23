use super::Problem;
use crate::source::File;

/// Where raw values and egui's own controls are allowed: the building blocks themselves.
const TOKENS: &str = "crates/app_ui_kit/src/tokens";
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

/// A sentence or a capitalised word in the code of a panel is something Magnus would see.
pub fn words_come_from_the_table(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| in_ui(f)) {
        for (i, line) in file.app_lines().filter(|(_, l)| !l.contains("panic!") && !l.contains("tracing::")) {
            for text in line.split('"').skip(1).step_by(2) {
                let mut letters = text.chars();
                let word =
                    letters.next().is_some_and(char::is_uppercase) && letters.next().is_some_and(char::is_lowercase);
                if word && text.chars().all(|c| c.is_alphabetic() || " .,…".contains(c)) {
                    let fix = "put it in crates/app_labels/src/labels.txt and use app_labels::text(\"code.name\")";
                    out.push(Problem::new(&file.path, i, format!("a word in the code: \"{text}\""), fix));
                }
            }
        }
    }
    out
}

pub fn english_only(files: &[File]) -> Vec<Problem> {
    let mut out = Vec::new();
    for file in files.iter().filter(|f| !f.path.starts_with("reference/") && !f.path.ends_with("rules/ui.rs")) {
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
            if let Some(hit) = words.iter().find(|w| line.contains(**w)) {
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
    fn words_in_a_panel_are_stopped() {
        assert_eq!(words_come_from_the_table(&panel("kit.row(\"Blend mode\");")).len(), 1);
        assert!(words_come_from_the_table(&panel("kit.row(text(\"param.blend\"));")).is_empty());
        assert_eq!(english_only(&panel("// l\u{e5}st")).len(), 1);
    }
}
