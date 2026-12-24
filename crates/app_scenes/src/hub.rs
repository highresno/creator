//! Where the 3D program calls in. Only this computer can, and only with the word that was given out.

use crate::wire::{Role, Said, Tell, VERSION};
use app_line::{Door, receive, send};
use std::collections::HashMap;
use std::io;
use std::net::TcpStream;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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
    door: Door,
}

struct Shared {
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
        let lines = Lines { copies: copies.to_string_lossy().into_owned(), ..Lines::default() };
        let shared = Arc::new(Shared { lines: Mutex::new(lines), hear });
        let sign = signs.map(|folder| folder.join(format!("{}.json", std::process::id())));
        let own = shared.clone();
        let door = Door::open("a 3D program", sign, move |word, caller| answer(&own, word, caller))?;
        Ok(Self { shared, door })
    }

    /// What a program we start is given to call in with.
    pub fn way_in(&self) -> String {
        self.door.way_in()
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
        let mut lines = self.shared.lines();
        lines.is_closing = true;
        lines.open.values().for_each(|s| _ = s.shutdown(std::net::Shutdown::Both));
    }
}

fn answer(shared: &Shared, word: &str, mut caller: TcpStream) -> io::Result<()> {
    caller.set_nodelay(true)?;
    caller.set_read_timeout(Some(Duration::from_secs(5)))?;
    let Said::Hello { version, token, role, program, path } = receive(&mut caller)? else {
        return Err(io::Error::other("no hello"));
    };
    if token != word {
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
            if lines.is_closing {
                return Ok(());
            }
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
