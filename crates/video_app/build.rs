//! Puts the app's sign in the Windows program, so the taskbar and the shortcuts have it, and the bridge for an AI in every
//! program that is given out as one file.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=icon/app.ico");
    println!("cargo::rerun-if-changed=build.rs");
    if let Some(out) = std::env::var_os("OUT_DIR") {
        put_the_bridge_in(Path::new(&out));
    }
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let Some(out) = std::env::var_os("OUT_DIR").filter(|_| windows) else { return };
    let (list, made) = (Path::new(&out).join("app.rc"), Path::new(&out).join("app.o"));
    let written = std::fs::write(&list, "1 ICON \"icon/app.ico\"\n");
    let tool = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let ran = Command::new(tool).arg(&list).arg(&made).status();
    if written.is_ok() && ran.is_ok_and(|s| s.success()) {
        println!("cargo::rustc-link-arg-bins={}", made.display());
    } else {
        println!("cargo::warning=the program gets no sign: {tool} could not run");
    }
}

/// `cargo xtask release` says where it is. All other builds have none in them.
fn put_the_bridge_in(out: &Path) {
    println!("cargo::rerun-if-env-changed=APP_BRIDGE");
    let bridge = match std::env::var_os("APP_BRIDGE") {
        Some(file) => {
            println!("cargo::rerun-if-changed={}", Path::new(&file).display());
            std::fs::read(file)
        }
        None => Ok(Vec::new()),
    };
    if let Err(why) = bridge.and_then(|bytes| std::fs::write(out.join("bridge"), bytes)) {
        println!("cargo::error=the bridge for an AI is not there: {why}");
    }
}
