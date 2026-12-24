//! Tells a program where he talks to Claude how it reaches the app.

use super::pack::bundle;
use app_commands::{AiProgram, Notice};
use app_line::without_a_window;
use app_update::Channel;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Built first and put in here by `cargo xtask release`. Empty in all other builds, where it lies beside the app.
const BRIDGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bridge"));
const BRIDGE_FILE: &str = if cfg!(windows) { "app_bridge.exe" } else { "app_bridge" };

fn is_experimental() -> bool {
    app_update::own_build().is_some_and(|(channel, _)| channel == Channel::Experimental)
}

/// What the AI's programs file it under. Stable and Experimental can both be connected.
pub(super) fn name_in_lists() -> String {
    name_on_screen().to_lowercase().replace(' ', "-")
}

pub(super) fn name_on_screen() -> String {
    let name = app_labels::text("app.name");
    if is_experimental() { format!("{name} {}", app_labels::text("channel.experimental")) } else { name.to_owned() }
}

/// How it went, when there is something to tell.
pub(super) fn connect(program: AiProgram, folder: &Path) -> Option<Notice> {
    let name = app_labels::text(program.label());
    let done = bridge().and_then(|bridge| match program {
        AiProgram::ClaudeApp => install(&bridge, folder).map(|()| None),
        AiProgram::ClaudeCode => register(&bridge, folder).map(|()| Some("message.ai_connected")),
    });
    let label = match done {
        Ok(label) => label?,
        Err(why) => {
            log::error!("{program:?} was not connected: {why}");
            let is_missing = why.kind() == io::ErrorKind::NotFound;
            if is_missing { "message.ai_not_found" } else { "message.ai_not_connected" }
        }
    };
    Some(Notice::new(label, name))
}

fn bridge() -> io::Result<Vec<u8>> {
    if !BRIDGE.is_empty() {
        return Ok(BRIDGE.to_vec());
    }
    let own = std::env::current_exe()?.with_file_name(BRIDGE_FILE);
    std::fs::read(own).map_err(|why| io::Error::other(format!("no bridge: {why}")))
}

/// The Claude app opens the file and asks him itself.
fn install(bridge: &[u8], folder: &Path) -> io::Result<()> {
    let file = folder.join(format!("{}.mcpb", app_labels::text("app.name")));
    std::fs::create_dir_all(folder)?;
    app_format::write_whole(&file, bundle(bridge, folder)).map_err(io::Error::other)?;
    let opener = if cfg!(windows) { "explorer" } else { "xdg-open" };
    Command::new(opener).arg(file).spawn().map(drop)
}

/// For all his folders. What was there under this name is ours, from before.
fn register(bridge: &[u8], folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let file = put_in_place(bridge, folder)?;
    let claude = claude_code().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no program called claude"))?;
    let run = |args: &[&std::ffi::OsStr]| {
        let mut command = Command::new(&claude);
        command.args(["mcp"]).args(args).stdin(Stdio::null());
        without_a_window(&mut command);
        command.output()
    };
    let name = name_in_lists();
    let name = name.as_ref();
    let own = ["remove", "--scope", "user"].map(AsRef::as_ref);
    // It says no when there is none.
    run(&[&own[..], &[name]].concat())?;
    let add = ["add", "--scope", "user"].map(AsRef::as_ref);
    let done = run(&[&add[..], &[name, "--".as_ref(), file.as_ref(), folder.as_ref()]].concat())?;
    if done.status.success() {
        return Ok(());
    }
    Err(io::Error::other(String::from_utf8_lossy(&done.stderr).trim().to_owned()))
}

/// The bridge where Claude Code finds it.
fn put_in_place(bridge: &[u8], folder: &Path) -> io::Result<PathBuf> {
    let file = folder.join(BRIDGE_FILE);
    if std::fs::read(&file).is_ok_and(|old| old == bridge) {
        return Ok(file);
    }
    // One that runs can not be written over on Windows, but it can be moved.
    let old = file.with_extension("old");
    if file.exists() {
        if old.exists() {
            std::fs::remove_file(&old)?;
        }
        std::fs::rename(&file, &old)?;
    }
    app_format::write_whole(&file, bridge).map_err(io::Error::other)?;
    may_run(&file)?;
    Ok(file)
}

/// When the app is new, so is the bridge it once gave to Claude Code.
pub(super) fn freshen(folder: PathBuf) {
    if !folder.join(BRIDGE_FILE).exists() {
        return;
    }
    std::thread::spawn(move || {
        if let Err(why) = bridge().and_then(|bridge| put_in_place(&bridge, &folder)) {
            log::warn!("the bridge is still the old one: {why}");
        }
    });
}

/// Where its installers put it, also when the app was started before the search path knew of it.
fn claude_code() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    folders.extend(home.map(|h| h.join(".local").join("bin")));
    folders.extend(std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("npm")));
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    folders.iter().flat_map(|f| names.iter().map(|n| f.join(n))).find(|f| f.is_file())
}

#[cfg(unix)]
fn may_run(file: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn may_run(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_bridge_takes_the_place_of_the_old_one() {
        let folder = tempfile::tempdir().unwrap();
        for bridge in [&b"first"[..], b"second", b"second", b"third"] {
            let file = put_in_place(bridge, folder.path()).unwrap();
            assert_eq!(std::fs::read(file).unwrap(), bridge);
        }
    }
}
