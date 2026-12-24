use std::env::var_os;
use std::path::PathBuf;

/// Where every program keeps what is its own for him: `AppData/Roaming` on Windows. The app has its folder there, and the
/// add-on in the 3D program looks there for running apps (`crates/app_scenes/addon/__init__.py`).
pub fn data_home() -> Option<PathBuf> {
    let home = var_os("APPDATA").or_else(|| var_os("XDG_DATA_HOME")).map(PathBuf::from);
    home.or_else(|| Some(PathBuf::from(var_os("HOME")?).join(".local/share")))
}
