use std::hash::{BuildHasher, RandomState};
use std::io;
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// On the same computer a door that is there opens at once.
const ANSWERS_WITHIN: Duration = Duration::from_millis(500);

/// Where other programs call in. When it is dropped it closes, and the sign goes away.
pub struct Door {
    word: Arc<str>,
    port: u16,
    sign: Option<PathBuf>,
    is_closing: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Door {
    /// `answer` runs on a thread of its own for each caller. It is given the word, and must hear it before it does
    /// anything else. `sign` = the file that tells programs we did not start where we are. `name` is for the log.
    pub fn open(
        name: &'static str,
        sign: Option<PathBuf>,
        answer: impl Fn(&str, TcpStream) -> io::Result<()> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        // The keys of these come from the system's own source of chance.
        let word = format!("{:016x}{:016x}", RandomState::new().hash_one(1), RandomState::new().hash_one(2));
        let word: Arc<str> = word.into();
        let is_closing = Arc::new(AtomicBool::new(false));
        let (closing, answer, own_word) = (is_closing.clone(), Arc::new(answer), word.clone());
        let thread = std::thread::Builder::new().name(format!("{name} calls")).spawn(move || {
            for caller in listener.incoming() {
                if closing.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(caller) = caller else { continue };
                let (answer, word) = (answer.clone(), own_word.clone());
                let answered = std::thread::Builder::new().name(format!("{name} call")).spawn(move || {
                    if let Err(why) = answer(&word, caller) {
                        log::debug!("a call from {name} ended: {why}");
                    }
                });
                if let Err(why) = answered {
                    log::warn!("no thread for {name}: {why}");
                }
            }
        })?;
        if let Some(sign) = &sign {
            let text = serde_json::json!({ "port": port, "token": &*word }).to_string();
            let folder = sign.parent().map_or(Ok(()), std::fs::create_dir_all);
            clean_up(name, sign);
            if let Err(why) = folder.and_then(|()| std::fs::write(sign, text)) {
                log::warn!("{name} can not find the app: {why}");
            }
        }
        Ok(Self { word, port, sign, is_closing, thread: Some(thread) })
    }

    /// What a program we start is given to call in with.
    pub fn way_in(&self) -> String {
        format!("{}:{}", self.port, self.word)
    }
}

/// Signs of apps that were shut down in the middle of something stand there for ever, and point at nobody.
fn clean_up(name: &'static str, own: &Path) {
    let Some(folder) = own.parent().map(Path::to_owned) else { return };
    let own = own.to_owned();
    // Asking a door that is gone can take a moment.
    let asked = std::thread::Builder::new().name(format!("{name} signs")).spawn(move || {
        let signs = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
        for sign in signs.filter(|s| s.extension() == own.extension() && *s != own) {
            let port = std::fs::read(&sign).ok().and_then(|text| {
                serde_json::from_slice::<serde_json::Value>(&text).ok()?.get("port")?.as_u64()?.try_into().ok()
            });
            let is_open =
                |port| TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), ANSWERS_WITHIN).is_ok();
            if port.is_some_and(|port: u16| !is_open(port)) {
                let _ = std::fs::remove_file(sign);
            }
        }
    });
    if let Err(why) = asked {
        log::warn!("no thread to clean up after {name}: {why}");
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        if let Some(sign) = &self.sign {
            let _ = std::fs::remove_file(sign);
        }
        self.is_closing.store(true, Ordering::Relaxed);
        // Wakes the thread that waits for calls.
        if let Ok(call) = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)) {
            let _ = call.shutdown(Shutdown::Both);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_of_apps_that_are_gone_are_taken_away() {
        let folder = tempfile::tempdir().unwrap();
        let sign = |name: &str| folder.path().join(name);
        let open = |name| Door::open("test", Some(sign(name)), |_, _| Ok(())).unwrap();
        let other = open("2.json");
        let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port();
        std::fs::write(sign("1.json"), format!(r#"{{"port": {gone}, "token": "x"}}"#)).unwrap();
        std::fs::write(sign("note.txt"), "his").unwrap();
        let _own = open("3.json");
        let started = std::time::Instant::now();
        while sign("1.json").exists() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(["1.json", "2.json", "3.json", "note.txt"].map(|n| sign(n).exists()), [false, true, true, true]);
        drop(other);
    }
}
