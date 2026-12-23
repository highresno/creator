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

    /// Code that is in the app: not a test file, and only up to the test module at the end of the file.
    pub fn app_lines(&self) -> impl Iterator<Item = (usize, &str)> {
        let code = self.is_rust() && self.path.contains("/src/");
        let lines = self.text.lines().take_while(|l| !l.starts_with("#[cfg(test)]"));
        lines.enumerate().map(|(i, l)| (i + 1, l)).filter(move |(_, l)| code && !l.trim_start().starts_with("//"))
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
    let known = ["rs", "toml", "md", "txt", "tsv"];
    if at.extension().and_then(|e| e.to_str()).is_some_and(|e| known.contains(&e)) {
        let path = at.strip_prefix(root).unwrap_or(at).to_string_lossy().replace('\\', "/");
        files.push(File { path, text: fs::read_to_string(at)? });
    }
    Ok(())
}
