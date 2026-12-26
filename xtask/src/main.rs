//! `cargo xtask check` is the gate: nothing is pushed that does not pass it.
//! `cargo xtask rules` runs only our own rules (a second), `cargo xtask ledger` shows how much is left.
//! `cargo xtask libs` builds the video library if it is missing, `cargo xtask windows` builds everything for his PC,
//! `cargo xtask release` the program he opens, `cargo xtask quick <name>` one he can try minutes after a change
//! (`docs/decisions/0019-quick-builds.md`). `xtask/local.ps1` runs `cargo xtask local` on his own PC, and
//! `cargo xtask library` packs the video library for it (`docs/decisions/0021-built-on-his-pc.md`).

mod ledger;
mod libs;
mod rules;
mod source;

use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let task = std::env::args().nth(1).unwrap_or_default();
    let ok = match task.as_str() {
        "check" => check(),
        "rules" => own_rules(),
        "ledger" => ledger::summary(),
        "libs" => libs::ensure(libs::LINUX),
        "windows" => libs::ensure(libs::WINDOWS) && cargo(&["build", "--workspace", "--target", libs::WINDOWS], &[]),
        // The file he opens.
        "release" => libs::ensure(libs::WINDOWS) && release("release", None, &[]),
        "local" => local(),
        "library" => libs::ensure(libs::WINDOWS) && libs::pack(),
        "quick" => libs::ensure(libs::WINDOWS) && quick(std::env::args().nth(2)),
        _ => {
            eprintln!("cargo xtask check | rules | ledger | libs | windows | release | quick <name> | local | library");
            false
        }
    };
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The program he opens is one file, with the bridge for an AI inside it.
fn release(profile: &str, quick: Option<&str>, more: &[&str]) -> bool {
    let bridge = built(profile).join("app_bridge.exe").display().to_string();
    let build = |package, env: &[(&str, &str)]| {
        let args = ["build", "--target", libs::WINDOWS, "--profile", profile, "--package", package];
        cargo(&[&args, more].concat(), env)
    };
    let named = quick.map(|name| ("APP_QUICK", name));
    let env: Vec<_> = [("APP_BRIDGE", bridge.as_str())].into_iter().chain(named).collect();
    build("app_bridge", &[]) && build("video_app", &env)
}

fn built(profile: &str) -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    let target = target.unwrap_or_else(|| std::env::current_dir().unwrap_or_default().join("target"));
    target.join(libs::WINDOWS).join(profile)
}

/// On his PC, with the tools `xtask/local.ps1` has fetched. The app counts the parts it reads about in what cargo says.
fn local() -> bool {
    let done = release("quick", None, &["--message-format=json-render-diagnostics"]);
    if done {
        println!("ready: {}", built("quick").join("video_app.exe").display());
    }
    done
}

/// Built like the program he opens, but a change takes seconds. Each thread has its own name, so that none is in the way
/// of another. The number is new each time: Windows does not let a program that runs be written over.
fn quick(name: Option<String>) -> bool {
    let is_plain =
        |n: &String| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let Some(name) = name.filter(is_plain) else {
        eprintln!("cargo xtask quick <name>: a short name of what is new, only a-z, 0-9 and -");
        return false;
    };
    if !own_rules() || !release("quick", Some(&name), &[]) {
        return false;
    }
    let folder = built("quick");
    let place = |n: u32| folder.join(format!("{name}-{n}.exe"));
    let Some(number) = (1..).find(|n| !place(*n).exists()) else { return false };
    let ready = place(number);
    if let Err(why) = std::fs::copy(folder.join("video_app.exe"), &ready) {
        eprintln!("{}: {why}", ready.display());
        return false;
    }
    // What carries it to his PC takes 25 MB at most. The same name each time: nothing can be deleted there.
    let (packed, program) = (folder.join(format!("{name}.tar.xz")), format!("{name}-{number}.exe"));
    let tar = Command::new("tar")
        .env("XZ_OPT", "-T0 -3")
        .arg("-cJf")
        .arg(&packed)
        .arg("-C")
        .arg(&folder)
        .arg(program)
        .status();
    if !tar.is_ok_and(|s| s.success()) {
        eprintln!("{} could not be packed. It needs tar and xz", packed.display());
        return false;
    }
    println!("ready: {}\npacked: {}", ready.display(), packed.display());
    true
}

fn check() -> bool {
    let renamed = [("CREATE_RENAME_TEST", "1")];
    own_rules()
        && libs::ensure(libs::LINUX)
        && cargo(&["fmt", "--all", "--check"], &[])
        && cargo(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], &[])
        && cargo(&["test", "--workspace", "--quiet"], &[])
        // Every display name changed: nothing may depend on one.
        && cargo(&["test", "--workspace", "--quiet"], &renamed)
}

fn cargo(args: &[&str], env: &[(&str, &str)]) -> bool {
    println!("> cargo {} {}", args.join(" "), env.iter().map(|(k, v)| format!("({k}={v})")).collect::<String>());
    let ok = Command::new("cargo").args(args).envs(env.iter().copied()).status().is_ok_and(|s| s.success());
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
