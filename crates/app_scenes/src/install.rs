//! Puts the add-on into the 3D program he works in. Only when he asks for it: it changes his program.

use crate::fault::SceneFault;
use crate::program::SceneProgram;
use std::path::{Path, PathBuf};

/// Where running apps leave a sign for the add-on. The same for every version of the app. `addon/__init__.py` knows it too.
pub fn signs_folder() -> Option<PathBuf> {
    let home = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).map(PathBuf::from);
    let home = home.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(home.join("scene_link"))
}

/// Packs the add-on and has the program install it and turn it on, with the program's own commands. Takes some seconds.
/// `folder` = `SceneSetup::folder`.
pub(crate) fn install_addon(program: &SceneProgram, folder: &Path) -> Result<(), SceneFault> {
    let failed = |e: std::io::Error| SceneFault::NotStarted(e.to_string());
    let script = crate::work::write_scripts(folder).map_err(failed)?;
    let from = script.parent().unwrap_or(folder).to_string_lossy().into_owned();
    let pack = folder.join("scene_link.zip");
    let pack = pack.to_string_lossy();
    program.command(&["extension", "build", "--source-dir", &from, "--output-filepath", &pack])?;
    program.command(&["extension", "install-file", "--repo", "user_default", "--enable", &pack])
}
