//! Builds the newest version here, on his PC, when `setup.ps1` has put the project beside the program. What is built and
//! how lies in the project itself (`xtask/local.ps1`). Why: `docs/decisions/0021-built-on-his-pc.md`.

use crate::builds::{Build, Note};
use crate::fetch::quiet;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Everything for building lies in this folder beside the program.
const FOLDER: &str = "build";
const BRANCH: &str = "experimental";
/// So many changes are looked through for what is new to him.
const NOTES: &str = "-60";
const LOOK: Duration = Duration::from_millis(100);

/// The project on his PC.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    folder: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuildFault {
    Canceled,
    /// It does not build. Why is in the log.
    Failed,
}

/// What cargo says about each part of the program.
#[derive(Deserialize)]
struct Said {
    reason: String,
    /// It was built before, and nothing in it has changed.
    #[serde(default)]
    fresh: bool,
}

impl Source {
    pub fn beside(program: &Path) -> Option<Self> {
        let folder = program.with_file_name(FOLDER);
        folder.join("src/.git").exists().then_some(Self { folder })
    }

    fn project(&self) -> PathBuf {
        self.folder.join("src")
    }

    /// Where the recipe puts what it has built. One name, so that nobody has to read a path in what is said.
    fn program(&self) -> PathBuf {
        self.folder.join("video_app.exe")
    }

    pub fn log(&self) -> PathBuf {
        self.folder.join("log.txt")
    }

    /// The words git answers with. It never asks for a name or a password, and gives up when the net stands still.
    fn git(&self, words: &[&str]) -> Option<String> {
        let mut git = quiet("git");
        git.arg("-C").arg(self.project()).args(["-c", "http.lowSpeedLimit=100", "-c", "http.lowSpeedTime=30"]);
        let answer = git.args(words).env("GIT_TERMINAL_PROMPT", "0").output();
        let answer = answer.inspect_err(|why| log::warn!("git can not be run: {why}")).ok()?;
        if !answer.status.success() {
            log::info!("git {}: {}", words.join(" "), String::from_utf8_lossy(&answer.stderr).trim());
            return None;
        }
        Some(String::from_utf8_lossy(&answer.stdout).into_owned())
    }

    /// The newest change that has been pushed. A question of a few bytes, so it can be asked often. `None` = offline.
    pub fn head(&self) -> Option<String> {
        let answer = self.git(&["ls-remote", "origin", &format!("refs/heads/{BRANCH}")])?;
        answer.split_whitespace().next().map(str::to_owned)
    }

    /// Fetches what is new, and tells what it is. `None` = offline.
    pub fn newest(&self) -> Option<Build> {
        let to = format!("+refs/heads/{BRANCH}:refs/remotes/origin/{BRANCH}");
        self.git(&["fetch", "--quiet", "--no-tags", "origin", &to])?;
        let head = self.git(&["rev-parse", &format!("origin/{BRANCH}")])?.trim().to_owned();
        let notes = self.git(&["log", "--no-merges", NOTES, "--format=%H%x09%ct%x09%s", &head])?;
        let notes = notes.lines().filter_map(note).collect();
        Some(Build { commit: head, file: String::new(), bytes: 0, sha256: String::new(), notes })
    }

    /// Builds this change. `tell` gets how many parts have been built so far, and says no when he has changed his mind.
    pub fn build(&self, commit: &str, tell: impl FnMut(u32) -> bool) -> Result<PathBuf, BuildFault> {
        // Left behind when the PC was shut down in the middle.
        let _ = fs::remove_file(self.project().join(".git/index.lock"));
        let log = File::create(self.log()).and_then(|log| Ok((log.try_clone()?, log)));
        let (log, errors) = log.map_err(|why| {
            log::error!("the log of the build could not be begun: {why}");
            BuildFault::Failed
        })?;
        if self.git(&["checkout", "--quiet", "--force", "--detach", commit]).is_none() {
            let _ = writeln!(&log, "git could not take out {commit}");
            return Err(BuildFault::Failed);
        }
        let _ = fs::remove_file(self.program());
        let mut recipe = recipe(&self.project());
        recipe.arg(&self.folder).env("APP_CHANNEL", BRANCH).env("APP_COMMIT", commit);
        let run = recipe.stdout(Stdio::piped()).stderr(errors).spawn();
        let mut run = run.map_err(|why| {
            let _ = writeln!(&log, "the build could not be started: {why}");
            BuildFault::Failed
        })?;
        let Some(said) = run.stdout.take() else { return Err(BuildFault::Failed) };
        let is_built = follow(&mut run, &listen(said), log, tell)?;
        Some(self.program()).filter(|program| is_built && program.is_file()).ok_or(BuildFault::Failed)
    }
}

fn recipe(project: &Path) -> Command {
    if cfg!(windows) {
        let mut run = quiet("powershell");
        run.args(["-NoProfile", "-ExecutionPolicy", "bypass", "-File"]);
        run.arg(project.join("xtask").join("local.ps1")).arg("-Folder");
        run
    } else {
        // Only the tests come here: his PC has Windows.
        let mut run = quiet("sh");
        run.arg(project.join("xtask/local.sh"));
        run
    }
}

fn listen(said: ChildStdout) -> Receiver<String> {
    let (send, lines) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(said).split(b'\n').map_while(Result::ok) {
            if send.send(String::from_utf8_lossy(&line).trim_end().to_owned()).is_err() {
                return;
            }
        }
    });
    lines
}

fn follow(
    run: &mut Child,
    lines: &Receiver<String>,
    mut log: File,
    mut tell: impl FnMut(u32) -> bool,
) -> Result<bool, BuildFault> {
    let mut parts = 0;
    let mut hear = |line: String| {
        if let Ok(said) = serde_json::from_str::<Said>(&line) {
            parts += u32::from(said.reason == "compiler-artifact" && !said.fresh);
        } else {
            let _ = writeln!(log, "{line}");
        }
        parts
    };
    let mut built = 0;
    let ended = loop {
        while let Ok(line) = lines.try_recv() {
            built = hear(line);
        }
        if !tell(built) {
            stop_all(run);
            return Err(BuildFault::Canceled);
        }
        match run.try_wait() {
            Ok(None) => std::thread::sleep(LOOK),
            Ok(Some(status)) => break status.success(),
            Err(_) => break false,
        }
    };
    // The last lines may still be on their way.
    let end = Instant::now() + Duration::from_secs(5);
    while let Ok(line) = lines.recv_timeout(end.saturating_duration_since(Instant::now())) {
        hear(line);
    }
    Ok(ended)
}

/// The compilers it has started as well.
fn stop_all(run: &mut Child) {
    #[cfg(windows)]
    {
        let _ = quiet("taskkill").args(["/T", "/F", "/PID", &run.id().to_string()]).output();
    }
    let _ = run.kill();
    let _ = run.wait();
}

/// One line of `git log`: the commit, when, and its first line.
fn note(line: &str) -> Option<Note> {
    let mut parts = line.splitn(3, '\t');
    let (commit, made, words) = (parts.next()?, parts.next()?, parts.next()?);
    Some(Note { commit: commit.to_owned(), made: made.parse().ok()?, words: plain(words) })
}

/// Without code names in front and tags for machines, as `.github/publish.sh` does it.
fn plain(words: &str) -> String {
    let is_code = |front: &str| {
        let name = front.split('(').next().unwrap_or_default();
        !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c))
    };
    let words = words.split_once(": ").filter(|(front, _)| is_code(front)).map_or(words, |(_, rest)| rest);
    words.replace("[skip ci]", "").replace("[ci skip]", "").trim().to_owned()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn git(folder: &Path, words: &[&str]) {
        let who = ["-c", "user.name=a", "-c", "user.email=a@b", "-c", "init.defaultBranch=experimental"];
        let done = Command::new("git").arg("-C").arg(folder).args(who).args(words).output().unwrap();
        assert!(done.status.success(), "{words:?}: {}", String::from_utf8_lossy(&done.stderr));
    }

    /// The project as others push to it, and the one beside the program. `does` = what building does, as a script.
    pub fn pushed(folder: &Path, words: &str, does: &str) -> String {
        let pushed = folder.join("pushed");
        if !pushed.exists() {
            fs::create_dir_all(pushed.join("xtask")).unwrap();
            git(&pushed, &["init", "--quiet"]);
        }
        fs::write(pushed.join("xtask/local.sh"), does).unwrap();
        git(&pushed, &["add", "."]);
        git(&pushed, &["commit", "--quiet", "--allow-empty", "-m", words]);
        let own = folder.join("own/build");
        if !own.exists() {
            fs::create_dir_all(&own).unwrap();
            git(&own, &["clone", "--quiet", &pushed.display().to_string(), "src"]);
        }
        let head = Command::new("git").arg("-C").arg(&pushed).args(["rev-parse", "HEAD"]).output().unwrap();
        String::from_utf8(head.stdout).unwrap().trim().to_owned()
    }

    /// Two parts are built, one was there.
    pub const GOOD: &str = r#"echo '{"reason":"compiler-artifact","fresh":true}'
echo '{"reason":"compiler-artifact","fresh":false}'; echo '{"reason":"compiler-artifact","fresh":false}'
echo "built $APP_COMMIT" > "$1/video_app.exe""#;

    #[test]
    #[cfg_attr(windows, ignore = "the recipe is a script for sh here")]
    fn what_is_pushed_is_found_and_built() {
        let folder = tempfile::tempdir().unwrap();
        let first = pushed(folder.path(), "app_panels: The first one [skip ci]", GOOD);
        let source = Source::beside(&folder.path().join("own/app.exe")).unwrap();
        assert_eq!(source.head().as_ref(), Some(&first));
        let second = pushed(folder.path(), "Films: they play with sound", GOOD);
        let newest = source.newest().unwrap();
        assert_eq!((&newest.commit, newest.since(&first).len()), (&second, 1));
        let words: Vec<_> = newest.notes.iter().map(|n| n.words.as_str()).collect();
        assert_eq!(words, ["Films: they play with sound", "The first one"]);
        let mut parts = 0;
        let built = source.build(&second, |n| {
            parts = n;
            true
        });
        assert_eq!(fs::read_to_string(built.unwrap()).unwrap(), format!("built {second}\n"));
        assert!(parts <= 2, "only those that were built are counted");
    }

    #[test]
    #[cfg_attr(windows, ignore = "the recipe is a script for sh here")]
    fn one_that_does_not_build_says_why_in_the_log() {
        let folder = tempfile::tempdir().unwrap();
        let commit = pushed(folder.path(), "Broken", "echo out; echo 'error: a word is missing' >&2; exit 1");
        let source = Source::beside(&folder.path().join("own/app.exe")).unwrap();
        assert_eq!(source.build(&commit, |_| true), Err(BuildFault::Failed));
        let log = fs::read_to_string(source.log()).unwrap();
        assert!(log.contains("a word is missing") && log.contains("out"), "{log}");
    }

    #[test]
    #[cfg_attr(windows, ignore = "the recipe is a script for sh here")]
    fn he_can_stop_it() {
        let folder = tempfile::tempdir().unwrap();
        let commit = pushed(folder.path(), "Slow", "exec sleep 60");
        let source = Source::beside(&folder.path().join("own/app.exe")).unwrap();
        let began = Instant::now();
        assert_eq!(source.build(&commit, |_| false), Err(BuildFault::Canceled));
        assert!(began.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn without_the_project_nothing_is_built_here() {
        assert!(Source::beside(&std::env::temp_dir().join("nowhere/app.exe")).is_none());
    }
}
