//! The small program an AI starts to reach the app. It gets the folder it shares with the app as its only argument.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("app_bridge <folder>: this is started by an AI that has been connected in the app's settings");
        return ExitCode::FAILURE;
    };
    app_bridge::serve(std::io::stdin().lock(), std::io::stdout(), &folder, &app_bridge::start);
    // Calls that still wait for an answer have nobody to give it to.
    ExitCode::SUCCESS
}
