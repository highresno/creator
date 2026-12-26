//! Gets things from the net with `curl`, which is part of Windows: it knows his proxy and certificates.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchFault {
    /// The net answered: it is not there.
    NotThere,
    Offline,
    /// What came could not be written.
    Disk,
    Canceled,
}

/// A program that never shows a window of its own.
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.stdin(Stdio::null());
    command
}

fn curl(url: &str) -> Command {
    let mut curl = quiet("curl");
    curl.args(["--fail", "--silent", "--show-error", "--location", "--connect-timeout", "15"]);
    // Stuck for half a minute is offline.
    curl.args(["--speed-limit", "100", "--speed-time", "30", "--url", url]);
    curl
}

pub(crate) fn text(url: &str) -> Result<String, FetchFault> {
    let answer = curl(url).stderr(Stdio::null()).output().map_err(|why| {
        log::warn!("curl can not be run: {why}");
        FetchFault::Offline
    })?;
    ended(answer.status.code())?;
    Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
}

/// 22 is the net saying no, 37 a file that is not there, 23 a disk that is full.
fn ended(code: Option<i32>) -> Result<(), FetchFault> {
    match code {
        Some(0) => Ok(()),
        Some(22 | 37) => Err(FetchFault::NotThere),
        Some(23) => Err(FetchFault::Disk),
        _ => Err(FetchFault::Offline),
    }
}

/// Tells how much has come, until it is all there. `go_on` says no when he has changed his mind.
pub fn file(url: &str, to: &Path, mut go_on: impl FnMut(u64) -> bool) -> Result<(), FetchFault> {
    let child = curl(url).arg("--output").arg(to).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let mut child = child.map_err(|_| FetchFault::Offline)?;
    loop {
        if let Some(status) = status(&mut child) {
            return ended(status);
        }
        if !go_on(std::fs::metadata(to).map_or(0, |m| m.len())) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(FetchFault::Canceled);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn status(child: &mut Child) -> Option<Option<i32>> {
    match child.try_wait() {
        Ok(None) => None,
        Ok(Some(status)) => Some(status.code()),
        Err(_) => Some(None),
    }
}

/// The SHA-256 of a file, in hexadecimal.
pub fn sha256(path: &Path) -> std::io::Result<String> {
    let (mut file, mut sum, mut piece) = (std::fs::File::open(path)?, Sha256::new(), vec![0; 1 << 20]);
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => sum.update(&piece[..n]),
        }
    }
}
