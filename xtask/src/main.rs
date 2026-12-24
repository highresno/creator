//! `cargo xtask check` is the gate: nothing is pushed that does not pass it.
//! `cargo xtask rules` runs only our own rules (a second), `cargo xtask ledger` shows how much is left.
//! `cargo xtask libs` builds the video library if it is missing, `cargo xtask windows` builds everything for his PC,
//! `cargo xtask release` the program he opens.

mod ledger;
mod libs;
mod rules;
mod source;

use std::process::{Command, ExitCode};

const RELEASE: [&str; 5] = ["build", "--release", "--target", libs::WINDOWS, "--package"];

fn main() -> ExitCode {
    let task = std::env::args().nth(1).unwrap_or_default();
    let ok = match task.as_str() {
        "check" => check(),
        "rules" => own_rules(),
        "ledger" => ledger::summary(),
        "libs" => libs::ensure(libs::LINUX),
        "windows" => libs::ensure(libs::WINDOWS) && cargo(&["build", "--workspace", "--target", libs::WINDOWS], None),
        // The file he opens.
        "release" => libs::ensure(libs::WINDOWS) && release(),
        _ => {
            eprintln!("cargo xtask check | rules | ledger | libs | windows | release");
            false
        }
    };
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The program he opens is one file, with the bridge for an AI inside it.
fn release() -> bool {
    let folder = std::env::current_dir().unwrap_or_default().join("target").join(libs::WINDOWS).join("release");
    let bridge = folder.join("app_bridge.exe").display().to_string();
    let build = |package, env| cargo(&[&RELEASE[..], &[package]].concat(), env);
    build("app_bridge", None) && build("video_app", Some(("APP_BRIDGE", &bridge)))
}

fn check() -> bool {
    let renamed = Some(("CREATE_RENAME_TEST", "1"));
    own_rules()
        && libs::ensure(libs::LINUX)
        && cargo(&["fmt", "--all", "--check"], None)
        && cargo(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], None)
        && cargo(&["test", "--workspace", "--quiet"], None)
        // Every display name changed: nothing may depend on one.
        && cargo(&["test", "--workspace", "--quiet"], renamed)
}

fn cargo(args: &[&str], env: Option<(&str, &str)>) -> bool {
    println!("> cargo {} {}", args.join(" "), env.map_or(String::new(), |(k, v)| format!("({k}={v})")));
    let ok = Command::new("cargo").args(args).envs(env).status().is_ok_and(|s| s.success());
    if !ok {
        eprintln!("FAILED: cargo {}", args.join(" "));
    }
    ok
}

fn own_rules() -> bool {
    let files = match source::read_all() {
        Ok(files) => files,
        Err(e) => {
            eprintln!("can not read the source: {e}");
            return false;
        }
    };
    let problems = rules::all(&files);
    for p in &problems {
        eprintln!("{}:{}: {}\n    fix: {}", p.file, p.line, p.what, p.fix);
    }
    println!("rules: {} files, {} problems", files.len(), problems.len());
    problems.is_empty()
}
