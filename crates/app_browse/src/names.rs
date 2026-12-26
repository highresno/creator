//! Names of files: what they may be, which are free, their versions, and which comes first.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// Room for a number, an ending and the folder in what Windows takes.
const LONGEST: usize = 100;

/// What Windows allows.
const MOST: usize = 255;

/// What Windows keeps for itself, whatever comes after the point.
const TAKEN: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Windows does not allow all letters in the name of a file, and no dot or space at its end.
pub fn as_file_name(name: &str) -> String {
    let allowed = |c: char| !c.is_control() && !r#"<>:"/\|?*"#.contains(c);
    let kept: String = name.trim_start().chars().take(LONGEST).map(|c| if allowed(c) { c } else { '_' }).collect();
    let kept = kept.trim_end_matches(['.', ' ']);
    let is_taken = TAKEN.contains(&kept.split('.').next().unwrap_or_default().to_lowercase().as_str());
    if kept.is_empty() || is_taken { format!("_{kept}") } else { kept.to_owned() }
}

/// This one, or with the lowest number that is free: `Intro.mov`, `Intro 2.mov`.
pub fn free(path: &Path) -> PathBuf {
    let words = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ending) = (words(path.file_stem()), words(path.extension()));
    let ending = if ending.is_empty() { ending } else { format!(".{ending}") };
    let numbered = (2..).map(|n| path.with_file_name(format!("{stem} {n}{ending}")));
    std::iter::once(path.to_path_buf()).chain(numbered).find(|p| !p.exists()).unwrap_or_default()
}

/// The name of a file without its folder, to show it.
pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// `clip 2` comes before `clip 10`, as in Explorer.
pub fn as_read(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (left, right) = (number_first(a), number_first(b));
        if let (Some((n, rest_a)), Some((m, rest_b))) = (left, right) {
            // Longer numbers are bigger when nothing but nulls in front makes them long.
            let order = (n.len(), n).cmp(&(m.len(), m));
            if order.is_ne() {
                return order;
            }
            (a, b) = (rest_a, rest_b);
            continue;
        }
        let (mut x, mut y) = (a.chars(), b.chars());
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (one, other) if one != other => return one.cmp(&other),
            _ => (a, b) = (x.as_str(), y.as_str()),
        }
    }
}

/// The digits a text begins with, without the nulls in front, and what comes after.
fn number_first(text: &str) -> Option<(&str, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let (digits, rest) = text.split_at_checked(end).filter(|(d, _)| !d.is_empty())?;
    Some((digits.trim_start_matches('0'), rest))
}

/// The next version of a name, or the one before (`up` = false): `Film` is followed by `Film v02`, `Film v02` by
/// `Film v03`. `None` = there is none before it.
pub fn version(name: &str, up: bool) -> Option<String> {
    let name = name.trim();
    let start = name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (before, digits) = name.split_at_checked(start)?;
    let Ok(number) = digits.parse::<u64>() else {
        return up.then(|| format!("{name} v02").trim_start().to_owned());
    };
    let next = if up { number.checked_add(1)? } else { number.checked_sub(1).filter(|n| *n > 0)? };
    Some(format!("{before}{next:0wide$}", wide = digits.len()))
}

/// Would Windows take this as the name of a file or a folder?
pub fn is_allowed(name: &str) -> bool {
    let begins: String = name.chars().take(LONGEST).collect();
    let is_short = name.chars().count() <= MOST;
    is_short && !name.ends_with(['.', ' ']) && as_file_name(&begins) == begins.trim_end_matches(['.', ' '])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_always_be_a_file() {
        assert_eq!(as_file_name(" Intro: 1/2? "), "Intro_ 1_2_");
        assert_eq!(as_file_name("..."), "_");
        assert_eq!(as_file_name("Aux"), "_Aux", "Windows has a device called that");
        assert_eq!(as_file_name("Auxiliary"), "Auxiliary");
        assert_eq!(as_file_name(&"x".repeat(500)).len(), LONGEST);
    }

    #[test]
    fn numbers_in_names_count_as_numbers() {
        let mut names = ["clip 10", "clip 2", "a", "clip 02b", "clip"];
        names.sort_by(|a, b| as_read(a, b));
        assert_eq!(names, ["a", "clip", "clip 2", "clip 02b", "clip 10"]);
    }

    #[test]
    fn versions_go_up_and_down() {
        let up = |name| version(name, true).unwrap();
        assert_eq!(
            [up("Film"), up("Film v02"), up("Film v09"), up("Film 7")],
            ["Film v02", "Film v03", "Film v10", "Film 8"]
        );
        assert_eq!(version("Film v02", false).as_deref(), Some("Film v01"));
        assert_eq!(version("Film v01", false), None);
        assert_eq!(version("Film", false), None);
        assert_eq!(up("Café"), "Café v02");
        assert_eq!(up("2024"), "2025");
    }

    #[test]
    fn a_name_windows_refuses_is_known() {
        assert!(is_allowed("Film v02.create") && is_allowed(".hidden") && is_allowed(&"x".repeat(200)));
        assert!(!["", "a/b", "a?", "con", "film.", "film ", " film"].iter().any(|n| is_allowed(n)));
    }

    #[test]
    fn the_lowest_free_number_is_taken() {
        let folder = std::env::temp_dir().join(format!("file_names_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let first = folder.join("Intro.create");
        assert_eq!(free(&first), first);
        std::fs::write(&first, "").unwrap();
        assert_eq!(free(&first), folder.join("Intro 2.create"));
        assert_eq!(free(&folder), folder.with_file_name(format!("{} 2", file_name(&folder))), "a folder has no ending");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
