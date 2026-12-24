//! Names of files the app makes itself.

use std::path::{Path, PathBuf};

/// Room for a number, an ending and the folder in what Windows takes.
const LONGEST: usize = 100;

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
    let numbered = (2..).map(|n| path.with_file_name(format!("{stem} {n}.{ending}")));
    std::iter::once(path.to_path_buf()).chain(numbered).find(|p| !p.exists()).unwrap_or_default()
}

/// The name of a file without its folder, to show it.
pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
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
    fn the_lowest_free_number_is_taken() {
        let folder = std::env::temp_dir().join(format!("file_names_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let first = folder.join("Intro.create");
        assert_eq!(free(&first), first);
        std::fs::write(&first, "").unwrap();
        assert_eq!(free(&first), folder.join("Intro 2.create"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
