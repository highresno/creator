//! Finding the 3D program, and starting it without a window.

use crate::fault::SceneFault;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// How the 3D program is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneProgram {
    path: PathBuf,
    /// It is only its library, run by Python: the way it can be had where there is no window.
    is_library: bool,
}

impl SceneProgram {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into(), is_library: false }
    }

    /// Python with the program as a library.
    pub fn library(python: impl Into<PathBuf>) -> Self {
        Self { path: python.into(), is_library: true }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The newest one on this computer, where its installer, Steam or the PATH has it.
    pub fn find() -> Option<Self> {
        let file = if cfg!(windows) { "blender.exe" } else { "blender" };
        let mut found: Vec<PathBuf> = Vec::new();
        for home in ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"].iter().filter_map(std::env::var_os) {
            let versions = std::fs::read_dir(Path::new(&home).join("Blender Foundation"));
            found.extend(versions.into_iter().flatten().flatten().map(|e| e.path().join(file)));
        }
        found.retain(|p| p.is_file());
        found.sort_by_key(|p| version_in(p));
        if let Some(newest) = found.pop() {
            return Some(Self::at(newest));
        }
        let steam = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
        let steam = steam.map(|p| p.join("Steam/steamapps/common/Blender").join(file));
        let on_path = std::env::var_os("PATH").map(|all| std::env::split_paths(&all).collect::<Vec<_>>());
        let on_path = on_path.unwrap_or_default().into_iter().map(|p| p.join(file));
        steam.into_iter().chain(on_path).find(|p| p.is_file()).map(Self::at)
    }

    /// One of the program's own commands, to its end.
    pub(crate) fn command(&self, words: &[&str]) -> Result<(), SceneFault> {
        let mut command = Command::new(&self.path);
        command.arg("--command").args(words).stdin(Stdio::null());
        without_a_window(&mut command);
        let ended = command.output().map_err(|e| SceneFault::NotStarted(e.to_string()))?;
        if ended.status.success() {
            return Ok(());
        }
        Err(SceneFault::Failed(String::from_utf8_lossy(&ended.stderr).trim().to_owned()))
    }

    /// `word` lets it in, and only it is told. What it says goes to `log`.
    pub(crate) fn start(&self, script: &Path, word: &str, log: &Path) -> std::io::Result<Child> {
        let mut command = Command::new(&self.path);
        if !self.is_library {
            command.args(["--background", "--python-exit-code", "3", "--python"]);
        }
        let said = std::fs::File::create(log)?;
        command.arg(script).env("SCENE_LINK", word).stdin(Stdio::null());
        command.stderr(said.try_clone()?).stdout(said);
        without_a_window(&mut command);
        command.spawn()
    }
}

#[cfg(windows)]
fn without_a_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn without_a_window(_: &mut Command) {}

/// `Blender 5.10` is newer than `Blender 5.3`.
fn version_in(path: &Path) -> Vec<u32> {
    let folder = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
    folder.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_wins() {
        let mut all = ["Blender 5.3/b", "Blender 5.10/b", "Blender 4.5/b"].map(PathBuf::from);
        all.sort_by_key(|p| version_in(p));
        assert_eq!(all.last().unwrap(), Path::new("Blender 5.10/b"));
    }
}
