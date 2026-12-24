//! Where the 3D program calls in. Only this computer can, and only with the word that was given out.

use crate::wire::{Role, Said, Tell, VERSION, receive, send};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// A program without a window that has called in.
pub(crate) struct MakerLine {
    pub to: TcpStream,
    pub said: Receiver<Said>,
}

/// What comes from the programs he works in. The number tells them apart; `None` = that one is closed.
pub(crate) type Hear = Box<dyn Fn(u64, Option<Said>) + Send + Sync>;

pub(crate) struct Hub {
    shared: Arc<Shared>,
    port: u16,
    /// Tells the add-on where we are.
    sign: Option<PathBuf>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    word: String,
    lines: Mutex<Lines>,
    hear: Hear,
}

#[derive(Default)]
struct Lines {
    open: HashMap<u64, TcpStream>,
    next: u64,
    maker: Option<Sender<MakerLine>>,
    copies: String,
    files: Vec<String>,
    is_closing: bool,
}

impl Shared {
    fn lines(&self) -> MutexGuard<'_, Lines> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Hub {
    /// `signs` = the folder where the add-on looks for running apps. `copies` = where it may put unsaved scenes.
    pub fn open(signs: Option<&Path>, copies: &Path, hear: Hear) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        // The keys of these come from the system's own source of chance.
        let word = format!("{:016x}{:016x}", RandomState::new().hash_one(1), RandomState::new().hash_one(2));
        let lines = Lines { copies: copies.to_string_lossy().into_owned(), ..Lines::default() };
        let shared = Arc::new(Shared { word, lines: Mutex::new(lines), hear });
        let sign = signs.map(|folder| {
            let sign = folder.join(format!("{}.json", std::process::id()));
            let text = serde_json::json!({ "port": port, "token": shared.word }).to_string();
            let written = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&sign, text));
            if let Err(why) = written {
                log::warn!("open 3D scenes can not find the app: {why}");
            }
            sign
        });
        let own = shared.clone();
        let thread = std::thread::Builder::new().name("scene calls".to_owned()).spawn(move || {
            for caller in listener.incoming() {
                if own.lines().is_closing {
                    return;
                }
                let Ok(caller) = caller else { continue };
                let own = own.clone();
                let answered = std::thread::Builder::new().name("scene call".to_owned()).spawn(move || {
                    if let Err(why) = answer(&own, caller) {
                        log::debug!("a call from a 3D program ended: {why}");
                    }
                });
                if let Err(why) = answered {
                    log::warn!("no thread for a 3D program: {why}");
                }
            }
        })?;
        Ok(Self { shared, port, sign, thread: Some(thread) })
    }

    /// What a program we start is given to call in with.
    pub fn way_in(&self) -> String {
        format!("{}:{}", self.port, self.shared.word)
    }

    /// The next one without a window that calls in comes here.
    pub fn expect_maker(&self) -> Receiver<MakerLine> {
        let (to, from) = channel();
        self.shared.lines().maker = Some(to);
        from
    }

    /// These files matter to us: tell when something in them has changed.
    pub fn watch(&self, files: Vec<String>) {
        let mut lines = self.shared.lines();
        if lines.files == files {
            return;
        }
        lines.files = files;
        let ids: Vec<u64> = lines.open.keys().copied().collect();
        ids.into_iter().for_each(|id| lines.tell(id));
    }
}

impl Lines {
    fn tell(&mut self, id: u64) {
        let message = Tell::Watch { copies: &self.copies, files: self.files.clone() };
        if let Some(to) = self.open.get_mut(&id)
            && send(to, &message).is_err()
        {
            self.open.remove(&id);
        }
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        if let Some(sign) = &self.sign {
            let _ = std::fs::remove_file(sign);
        }
        let mut lines = self.shared.lines();
        lines.is_closing = true;
        lines.open.values().for_each(|s| _ = s.shutdown(std::net::Shutdown::Both));
        drop(lines);
        // Wakes the thread that waits for calls.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn answer(shared: &Shared, mut caller: TcpStream) -> io::Result<()> {
    caller.set_nodelay(true)?;
    caller.set_read_timeout(Some(Duration::from_secs(5)))?;
    let Said::Hello { version, token, role, program, path } = receive(&mut caller)? else {
        return Err(io::Error::other("no hello"));
    };
    if token != shared.word {
        return Err(io::Error::other("a wrong word"));
    }
    if version != VERSION {
        log::warn!("the add-on in 3D program {program} is of another version than the app: install it anew");
        return Err(io::Error::other("another version"));
    }
    caller.set_read_timeout(None)?;
    caller.set_write_timeout(Some(Duration::from_secs(5)))?;
    match role {
        Role::Maker => {
            let Some(waiting) = shared.lines().maker.take() else { return Err(io::Error::other("not expected")) };
            let (to, said) = channel();
            let line = MakerLine { to: caller.try_clone()?, said };
            waiting.send(line).map_err(|_| io::Error::other("nobody waits any more"))?;
            // When this ends the other end of `to` is gone, and that is how the maker knows.
            while to.send(receive(&mut caller)?).is_ok() {}
        }
        Role::Open => {
            let mut lines = shared.lines();
            lines.next += 1;
            let id = lines.next;
            lines.open.insert(id, caller.try_clone()?);
            lines.tell(id);
            drop(lines);
            (shared.hear)(id, Some(Said::Hello { version, token: String::new(), role, program, path }));
            while let Ok(said) = receive(&mut caller) {
                (shared.hear)(id, Some(said));
            }
            shared.lines().open.remove(&id);
            (shared.hear)(id, None);
        }
    }
    Ok(())
}
