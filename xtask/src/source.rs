use std::path::{Path, PathBuf};
use std::{fs, io};

/// A file of the repo. `path` is from the root, with `/`.
#[derive(Debug, Clone)]
pub struct File {
    pub path: String,
    pub text: String,
}

impl File {
    #[cfg(test)]
    pub fn new(path: &str, text: &str) -> Self {
        Self { path: path.to_owned(), text: text.to_owned() }
    }

    /// `app_time` for `crates/app_time/src/lib.rs`.
    pub fn krate(&self) -> Option<&str> {
        self.path.strip_prefix("crates/")?.split('/').next()
    }

    pub fn is_rust(&self) -> bool {
        self.path.ends_with(".rs")
    }

    pub fn is_code(&self) -> bool {
        self.is_rust() || self.path.ends_with(".wgsl")
    }

    /// Code that is in the app: not a test file, not the test module, not comments.
    pub fn app_lines(&self) -> impl Iterator<Item = (usize, &str)> {
        // `tests.rs` is the test module when it has a file of its own.
        let code = self.is_rust() && self.path.contains("/src/") && !self.path.ends_with("/tests.rs");
        let (mut after_mark, mut in_tests) = (false, false);
        let lines = self.text.lines().enumerate().filter(move |(_, l)| {
            if l.starts_with("#[cfg(test)]") {
                after_mark = true;
                return false;
            }
            // `mod tests {` goes on to a `}` at the start of a line; `mod tests;` is only this line.
            let test = after_mark || in_tests;
            in_tests = (after_mark && l.ends_with('{')) || (in_tests && !l.starts_with('}'));
            after_mark = false;
            !test
        });
        lines.map(|(i, l)| (i + 1, l)).filter(move |(_, l)| code && !l.trim_start().starts_with("//"))
    }
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

pub fn read_all() -> io::Result<Vec<File>> {
    let mut files = Vec::new();
    for part in ["crates", "xtask", "docs", "reference", "AGENTS.md", "GLOSSARY.md", "COMPONENTS.md", "FEEL.md"] {
        read(&root(), &root().join(part), &mut files)?;
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn read(root: &Path, at: &Path, files: &mut Vec<File>) -> io::Result<()> {
    if at.is_dir() {
        for entry in fs::read_dir(at)? {
            read(root, &entry?.path(), files)?;
        }
        return Ok(());
    }
    let known = ["rs", "toml", "md", "txt", "tsv", "create", "wgsl", "json"];
    if at.extension().and_then(|e| e.to_str()).is_some_and(|e| known.contains(&e)) {
        let path = at.strip_prefix(root).unwrap_or(at).to_string_lossy().replace('\\', "/");
        files.push(File { path, text: fs::read_to_string(at)? });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::File;

    #[test]
    fn only_the_test_module_is_left_out() {
        let lines = |text| File::new("crates/a/src/x.rs", text).app_lines().map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!(lines("#[cfg(test)]\nmod tests;\nfn a() {}"), [3]);
        assert_eq!(lines("fn a() {}\n#[cfg(test)]\nmod tests {\n    x\n}\nfn b() {}"), [1, 6]);
        assert_eq!(File::new("crates/a/src/x/tests.rs", "fn a() {}").app_lines().count(), 0);
    }
}
