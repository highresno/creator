use std::hash::{BuildHasher, RandomState};
use std::io;
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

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
